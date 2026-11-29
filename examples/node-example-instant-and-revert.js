// Node.js example: instant affirmations and reverts, against a local development chain.
// Run with: node examples/node-example-instant-and-revert.js
//
// Three single-leg settlements from an issuer to an investor:
// 1. The issuer affirms, then the investor affirms with an instant receiver affirmation, the
//    last pending affirmation, which executes the settlement and credits the investor at once.
//    The issuer then updates its counter.
// 2. The investor affirms, then reverts its affirmation, which rejects the settlement.
// 3. The investor affirms, then the issuer affirms with an instant sender affirmation, which
//    executes the settlement. The investor then claims.
// 4. The investor tries an instant affirmation before the issuer affirms: the chain refuses it
//    (`TransactionRefused`), so the investor's pending update is discarded.

// The client connects over WebSocket, with the `ws` package (a devDependency).
Object.assign(global, { WebSocket: require('ws') });

// The Node.js build with PolymeshClient and the dev-chain helpers: `npm run build:node:client`.
const {
    MasterSeed,
    PolymeshClient,
    SettlementBuilder,
    LegBuilder,
} = require('../pkg-node-client/polymesh_dart_wasm.js');

// Deterministic test keys, so re-runs reuse the accounts already registered on the dev chain.
// This is the well-known BIP-39 test mnemonic: never use it for real funds.
const TEST_MNEMONIC = 'abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about';
// Account index of each test role.
const ISSUER = 0, INVESTOR = 2;

/** @typedef {import('../pkg-node-client/polymesh_dart_wasm.js').AccountAssetState} AccountAssetState */
/** @typedef {import('../pkg-node-client/polymesh_dart_wasm.js').AccountStateResult} AccountStateResult */

/**
 * Returns `value`, or throws if it is `null`: for a value the chain must have by this point,
 * such as a signer's identity right after onboarding.
 * @template T
 * @param {T | null} value
 * @param {string} what
 * @returns {T}
 */
function required(value, what) {
    if (value === null) throw new Error(`${what} is missing`);
    return value;
}

/**
 * The leaf index of a registered account state, set by `setLeafIndex` or `commitPendingState`.
 * @param {AccountAssetState} state
 */
function leafIndexOf(state) {
    const leaf = state.leafIndex();
    if (leaf === undefined) throw new Error('The account state has no leaf index yet');
    return leaf;
}

/**
 * Submits the transaction of a proof just built from `state`, then commits the state's pending
 * update at the leaf the transaction inserted, or discards it if the transaction fails.
 * @param {AccountAssetState} state
 * @param {() => Promise<AccountStateResult>} submit
 */
async function submitAndCommit(state, submit) {
    let results;
    try {
        results = await submit();
    } catch (e) {
        // A transaction the chain refused (`TransactionRefused`, the dispatch error in
        // `e.dispatchError`) changed nothing on chain: drop the pending update. A `Chain` error
        // is an unknown outcome (the transaction may have landed): keep the pending update, look
        // up the proof's `nullifier()` on chain, and resync the state with
        // `applyObservedTransition` if it landed, or call `discardPendingState()` once you know
        // it didn't. This example only reports it.
        if (e instanceof Error && 'code' in e && e.code === 'TransactionRefused') {
            state.discardPendingState();
        }
        throw e;
    }
    state.commitPendingState(results.leafIndex());
    // The leaf the chain inserted must be the committed state's commitment.
    if (results.commitment() !== state.commitment()) {
        throw new Error('The committed state does not match the leaf the chain inserted');
    }
    return results;
}

console.log('=== Polymesh DART WASM instant affirmation and revert example ===\n');

async function main() {
    const client = await PolymeshClient.connect('ws://localhost:9944');
    client.finalize = false; // faster on a dev chain

    const testSeed = MasterSeed.fromMnemonic(TEST_MNEMONIC);
    const issuerKeys = testSeed.deriveAccountKeys(ISSUER);
    const investorKeys = testSeed.deriveAccountKeys(INVESTOR);
    testSeed.clear();
    const issuerPublicKeys = issuerKeys.publicKeys();
    const investorPublicKeys = investorKeys.publicKeys();

    // Onboard both identities and register their account keys, if a previous run hasn't.
    const issuer = client.newSigner('//TestIssuer');
    const investor = client.newSigner('//TestInvestor');
    for (const [signer, keys] of /** @type {const} */ ([[issuer, issuerKeys], [investor, investorKeys]])) {
        if ((await signer.identity()) === null) await client.onboardSigner(signer);
        const did = required(await signer.identity(), 'The signer identity');
        if ((await client.getAccountIdentity(keys.publicKeys().accountPublicKey())) === null) {
            await signer.registerAccount(keys.accountRegistrationProof(did));
        }
    }
    const issuerDid = required(await issuer.identity(), 'The issuer identity');
    const investorDid = required(await investor.identity(), 'The investor identity');
    // The issuer creates the asset and is its auditor (role claims from Alice, the dev chain's
    // trusted issuer).
    await client.onboardConfidentialRoles(issuer, ['AssetCreator', 'Auditor']);

    // A new asset with no mediators, so the sender and the receiver are the only parties that
    // affirm its legs.
    const auditors = [issuerPublicKeys.encryptionPublicKey()];
    const created = await issuer.createAsset('Instant example', 'INST', 0, [], auditors, 'Instant and revert example');
    const assetId = created.assetId();
    console.log('Created asset', assetId);

    // Register both accounts for the asset. A registration has no pending state: set the leaf
    // index from the result.
    const issuerRegistration = issuerKeys.accountAssetRegistration(assetId, issuerDid);
    const issuerState = issuerRegistration.accountAssetState();
    issuerState.setLeafIndex((await issuer.registerAccountAsset(issuerRegistration.proof())).leafIndex());
    const investorRegistration = investorKeys.accountAssetRegistration(assetId, investorDid);
    const investorState = investorRegistration.accountAssetState();
    investorState.setLeafIndex((await investor.registerAccountAsset(investorRegistration.proof())).leafIndex());

    const accountCurveTree = await client.getAccountCurveTree();
    /** The path from an account state's leaf to the latest account tree root. @param {AccountAssetState} state */
    const pathOf = (state) => accountCurveTree.getLeafPathAndRoot(leafIndexOf(state));

    // Mint the issuer's supply.
    const supply = 1000n;
    const mint = issuerState.assetMintingProof(issuerKeys, await pathOf(issuerState), issuerDid, supply);
    await submitAndCommit(issuerState, () => issuer.mintAsset(mint));
    console.log('Minted', supply, '- issuer balance', issuerState.balance());

    /**
     * Creates a one-leg settlement of `amount` from the issuer to the investor.
     * @param {string} memo
     * @param {bigint} amount
     */
    async function createSettlement(memo, amount) {
        const assetCurveTree = await client.getAssetCurveTree();
        const assetState = await client.getAssetState(assetId);
        const assetPath = await assetCurveTree.getLeafPathAndRoot(assetState.leafIndex());
        const builder = new SettlementBuilder(memo, assetPath.rootBlock(), assetPath.root());
        builder.addAssetPath(assetId, assetPath.path());
        builder.addLeg(new LegBuilder(issuerPublicKeys, investorPublicKeys, assetState, amount));
        const settlementRef = (await issuer.createSettlement(builder.build())).settlementRef();
        const leg = (await client.getSettlementLegs(settlementRef)).getLeg(0);
        if (leg === undefined) throw new Error('The settlement has no leg 0');
        return { settlementRef, leg };
    }

    // 1. The issuer affirms the ordinary way, then the investor's instant affirmation is the
    // last pending one: it executes the settlement and credits the investor, with no claim.
    // Before building it, a Polkadot.js host checks that
    // `confidentialAssets.settlementPendingAffirmations(settlementRef)` is 1; otherwise the chain
    // refuses it with `NotLastPendingAffirmation` (and the fee is still paid).
    {
        const { settlementRef, leg } = await createSettlement('Instant receiver', 300n);
        const affirm = issuerState.senderAffirmationProof(issuerKeys, await pathOf(issuerState), { settlementRef, legId: 0 }, leg, { assetId });
        await submitAndCommit(issuerState, () => issuer.senderAffirmation(affirm));
        const instant = investorState.instantReceiverAffirmationProof(investorKeys, await pathOf(investorState), { settlementRef, legId: 0 }, leg, { assetId });
        await submitAndCommit(investorState, () => investor.instantReceiverAffirmation(instant));
        // The issuer affirmed the ordinary way, so it still updates its counter.
        // A proof's legRef() is the leg it is for, in the form the builders take.
        const update = issuerState.senderCounterUpdateProof(issuerKeys, await pathOf(issuerState), affirm.legRef(), leg, { assetId });
        await submitAndCommit(issuerState, () => issuer.senderCounterUpdate(update));
        console.log('1. Instant receiver affirmation - investor balance', investorState.balance(), 'counter', investorState.counter());
    }

    // 2. The investor affirms, then reverts its affirmation. On a pending settlement a revert
    // rejects the whole settlement: it is not a harmless undo. The issuer never affirmed, so
    // nothing else is owed.
    {
        const { settlementRef, leg } = await createSettlement('Receiver revert', 100n);
        const affirm = investorState.receiverAffirmationProof(investorKeys, await pathOf(investorState), { settlementRef, legId: 0 }, leg, { assetId });
        await submitAndCommit(investorState, () => investor.receiverAffirmation(affirm));
        const revert = investorState.receiverRevertAffirmationProof(investorKeys, await pathOf(investorState), affirm.legRef(), leg, { assetId });
        await submitAndCommit(investorState, () => investor.receiverRevert(revert));
        console.log('2. Receiver revert - investor counter back to', investorState.counter());
    }

    // 3. The investor affirms the ordinary way, then the issuer's instant affirmation executes
    // the settlement and debits the issuer, with no counter update. The investor then claims.
    {
        const { settlementRef, leg } = await createSettlement('Instant sender', 200n);
        const affirm = investorState.receiverAffirmationProof(investorKeys, await pathOf(investorState), { settlementRef, legId: 0 }, leg, { assetId });
        await submitAndCommit(investorState, () => investor.receiverAffirmation(affirm));
        const instant = issuerState.instantSenderAffirmationProof(issuerKeys, await pathOf(issuerState), { settlementRef, legId: 0 }, leg, { assetId });
        await submitAndCommit(issuerState, () => issuer.instantSenderAffirmation(instant));
        const claim = investorState.receiverClaimProof(investorKeys, await pathOf(investorState), affirm.legRef(), leg, { assetId });
        await submitAndCommit(investorState, () => investor.receiverClaim(claim));
        console.log('3. Instant sender affirmation - issuer balance', issuerState.balance(), 'investor balance', investorState.balance());
    }

    // 4. An instant affirmation that isn't the last pending one: the chain refuses it with
    // `NotLastPendingAffirmation`. A refusal is `TransactionRefused`, never `Chain`, so
    // submitAndCommit discards the pending update and the state is as it was.
    {
        const { settlementRef, leg } = await createSettlement('Refused instant', 50n);
        const balance = investorState.balance();
        const instant = investorState.instantReceiverAffirmationProof(investorKeys, await pathOf(investorState), { settlementRef, legId: 0 }, leg, { assetId });
        /** @type {any} */
        let refusal;
        try {
            await submitAndCommit(investorState, () => investor.instantReceiverAffirmation(instant));
        } catch (e) {
            refusal = e;
        }
        if (refusal?.code !== 'TransactionRefused' || refusal.dispatchError !== 'ConfidentialAssets.NotLastPendingAffirmation') {
            throw new Error(`Expected a NotLastPendingAffirmation refusal, got ${refusal}`);
        }
        if (investorState.hasPendingState() || investorState.balance() !== balance) {
            throw new Error('The refused update was not discarded');
        }
        console.log('4. Refused instant affirmation -', refusal.dispatchError, '- pending update discarded');
    }

    // Persist the states with toBytes() (AccountAssetState.fromBytes restores them).
    console.log('Issuer state:', issuerState.toJson());
    console.log('Investor state:', investorState.toJson());
    console.log('=== Example Complete ===');
    process.exit(0);
}

main().catch((e) => {
    console.error('   ✗ Error:', e);
    process.exit(1);
});
