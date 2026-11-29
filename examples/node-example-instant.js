// Instant settlement: the settlement and every leg's sender, receiver and mediator affirmations
// in one transaction. Needs a local dev chain.
// Run with: node examples/node-example-instant.js

Object.assign(global, { WebSocket: require('ws') });
// The Node.js build with PolymeshClient: `npm run build:node:client`.
const w = require('../pkg-node-client/polymesh_dart_wasm.js');
const assert = (c, m) => { if (!c) { throw new Error('ASSERT: ' + m); } console.log('   ok:', m); };
const expectThrow = (f, re, m) => {
    try { f(); } catch (e) { assert(re.test(String(e)), `${m} (${e})`); return; }
    throw new Error('ASSERT: expected throw: ' + m);
};
// A DartWasmError with this code.
const expectCode = (f, code, m) => {
    try { f(); } catch (e) { assert(/** @type {any} */ (e).code === code, `${m} (${e})`); return; }
    throw new Error('ASSERT: expected throw: ' + m);
};
const expectReject = async (f, re, m) => {
    try { await f(); } catch (e) { assert(re.test(String(e)), `${m} (${e})`); return; }
    throw new Error('ASSERT: expected throw: ' + m);
};

async function signerWithDid(client, uri, roles) {
    const s = client.newSigner(uri);
    if ((await s.identity()) === null) { await client.onboardSigner(s); }
    if (roles) { await client.onboardConfidentialRoles(s, roles); }
    return [s, await s.identity()];
}

async function registerKeys(client, signer, did, keys) {
    if ((await client.getAccountIdentity(keys.publicKeys().accountPublicKey())) === null) {
        await signer.registerAccount(keys.registerAccountProof(did));
    }
}

async function registerAsset(signer, did, keys, assetId) {
    const reg = keys.registerAccountAssetProof(assetId, did);
    const state = reg.getAccountAssetState();
    const res = await signer.registerAccountAsset(reg.getProof());
    // A registration has no pending state: set the new leaf's index.
    state.setLeafIndex(res.leafIndex());
    return state;
}

async function instantSettle(client, ctx, from, to, amount) {
    const assetTree = await client.getAssetCurveTree();
    const block = await assetTree.getLastBlockNumber();
    const root = await assetTree.getRoot(block);
    const assetState = await client.getAssetState(ctx.assetId);
    const assetPath = await assetTree.getLeafPath(assetState.leafIndex());

    const sb = new w.SettlementBuilder(`instant ${Date.now()}`, block, root);
    sb.addAssetPath(ctx.assetId, assetPath);
    sb.addLeg(new w.LegBuilder(from.keys.publicKeys(), to.keys.publicKeys(), assetState, amount));
    const submitter = from.signer.accountIdBytes();
    const settlement = sb.build(submitter);
    const sref = settlement.settlementRef();
    const leg = settlement.getEncryptedLegs().getLeg(0);
    if (leg === undefined) { throw new Error('the settlement has no leg 0'); }

    const accountTree = await client.getAccountCurveTree();
    const fromPath = await accountTree.getLeafPathAndRoot(from.state.leafIndex());
    const toPath = await accountTree.getLeafPathAndRoot(to.state.leafIndex());
    const sender = from.state.instantSenderAffirmProof(from.keys, fromPath, sref, 0, leg, ctx.assetId, amount, submitter);
    const receiver = to.state.instantReceiverAffirmProof(to.keys, toPath, '0X' + sref.slice(2).toUpperCase(), 0, leg, ctx.assetId, amount, submitter);
    const mediator = ctx.mediatorKeys.mediatorAffirmationProof(sref, 0, leg, true, ctx.assetId, amount, submitter);

    const builder = new w.InstantSettlementProofBuilder(settlement);
    expectThrow(() => builder.addMediatorAffirmation(0, mediator), /not added yet/, 'mediator before leg rejected');
    builder.addLeg(sender, receiver);
    expectThrow(() => builder.addLeg(sender, receiver), /1 legs but 2/, 'extra leg rejected');
    expectThrow(() => builder.build(), /1 mediators but 0/, 'missing mediator rejected');
    const rejecting = ctx.mediatorKeys.mediatorAffirmationProof(sref, 0, leg, false, ctx.assetId, amount, submitter);
    expectThrow(() => builder.addMediatorAffirmation(0, rejecting), /rejects leg 0/, 'rejecting mediator refused');
    builder.addMediatorAffirmation(0, mediator);
    expectThrow(() => builder.addMediatorAffirmation(0, mediator), /already has an affirmation/, 'duplicate mediator refused');
    const proof = w.InstantSettlementProof.fromHex(builder.build().toHex());
    assert(proof.settlementRef() === sref && proof.legCount() === 1, 'proof hex round trip');
    await client.verifyInstantSettlement(proof, submitter);
    assert(true, 'proof verifies for submitter');
    await expectReject(() => client.verifyInstantSettlement(proof, to.signer.accountIdBytes()),
        /Invalid instant settlement proof/, 'proof rejected for another submitter');

    const t = Date.now();
    const res = await from.signer.executeInstantSettlement(proof);
    console.log(`   executeInstantSettlement took ${Date.now() - t} ms, leaves ${res.leafIndices()}`);
    assert(res.settlementRef() === sref, 'result settlement ref matches');
    assert(res.leafIndices().length === 2, 'two account leaves inserted');
    from.state.commitPendingState(res.senderLeafIndex(0));
    to.state.commitPendingState(res.receiverLeafIndex(0));
    expectThrow(() => res.senderLeafIndex(1), /only 2 account leaves/, 'missing leg leaf index errors');
    return leg;
}

async function main() {
    const client = await w.PolymeshClient.connect('ws://localhost:9944');
    client.finalize = false;

    const [issuer, issuerDid] = await signerWithDid(client, '//TestIssuer', ['AssetCreator']);
    const [investor, investorDid] = await signerWithDid(client, '//TestInvestor');
    const [medSigner, medDid] = await signerWithDid(client, '//TestMediator', ['Auditor', 'Mediator']);

    // Fresh keys each run, from a new mnemonic: accounts 0 to 4.
    const seed = w.MasterSeed.fromMnemonic(w.generateMnemonic());
    const [issuerKeys, investorKeys, mediatorKeys, auditorKeys, outsiderKeys] =
        [0, 1, 2, 3, 4].map((account) => seed.deriveAccountKeys(account));
    for (const keys of [issuerKeys, investorKeys, mediatorKeys, auditorKeys, outsiderKeys]) {
        keys.checkConsistency();
    }
    console.log('   ok: account keys are consistent');
    await registerKeys(client, issuer, issuerDid, issuerKeys);
    await registerKeys(client, investor, investorDid, investorKeys);
    await registerKeys(client, medSigner, medDid, mediatorKeys);
    await registerKeys(client, medSigner, medDid, auditorKeys);

    const created = await issuer.createAsset('Instant', 'INS', 2,
        [mediatorKeys.publicKeys()], [auditorKeys.publicKeys().encryptionPublicKey()], 'instant e2e');
    const assetId = created.assetState().assetId();
    console.log('asset', assetId);

    const issuerState = await registerAsset(issuer, issuerDid, issuerKeys, assetId);
    const mintTree = await client.getAccountCurveTree();
    const mintPath = await mintTree.getLeafPathAndRoot(issuerState.leafIndex());
    const minted = await issuer.mintAsset(issuerState.assetMintingProof(issuerKeys, mintPath, issuerDid, 1000n));
    issuerState.commitPendingState(minted.leafIndex());
    const investorState = await registerAsset(investor, investorDid, investorKeys, assetId);

    const ctx = { assetId, mediatorKeys };
    const iss = { signer: issuer, keys: issuerKeys, state: issuerState };
    const inv = { signer: investor, keys: investorKeys, state: investorState };

    console.log('instant settlement 1: issuer -> investor 250');
    const leg = await instantSettle(client, ctx, iss, inv, 250n);
    assert(BigInt(iss.state.balance()) === 750n, 'issuer balance 750');
    assert(BigInt(inv.state.balance()) === 250n, 'investor balance 250');

    console.log('decrypting the executed leg');
    const aud = leg.tryDecryptAsMediatorOrAuditor(auditorKeys.encryptionKeyPair(), { maxAmount: 1000n });
    assert(aud && aud.role === 'Auditor' && BigInt(aud.amount) === 250n, 'auditor decrypts');
    const med = leg.tryDecryptAsMediatorOrAuditor(mediatorKeys.encryptionKeyPair(),
        { affirmationKey: mediatorKeys.publicKeys().accountPublicKey(), maxAmount: 1000n });
    assert(med && med.role === 'Mediator' && med.roleIndex === 0, 'mediator decrypts with mediator role');
    assert(leg.tryDecryptAsMediatorOrAuditor(outsiderKeys.encryptionKeyPair(), { maxAmount: 1000n }) === undefined, 'outsider gets undefined');
    expectCode(() => leg.tryDecryptAsMediatorOrAuditor(auditorKeys.encryptionKeyPair(), { maxAmount: 249n }), 'AmountMismatch', 'auditor over bound throws');

    // Spends the leaves committed from the first result, so a wrong sender/receiver mapping fails here.
    console.log('instant settlement 2: investor -> issuer 100');
    await instantSettle(client, ctx, inv, iss, 100n);
    assert(BigInt(iss.state.balance()) === 850n, 'issuer balance 850');
    assert(BigInt(inv.state.balance()) === 150n, 'investor balance 150');
    console.log('ALL PASSED');
    process.exit(0);
}

main().catch(e => { console.error('FAILED', e); process.exit(1); });
