// Node.js example: instant settlements, against a local development chain.
// Run with: node examples/node-example-instant-settlement.js
//
// An instant settlement is created and settled in one transaction
// (`confidentialAssets.executeInstantSettlement`): the settlement proof is bundled with every
// leg's instant sender and receiver affirmations and every mediator's acceptance. Each proof is
// built for the account that signs that transaction, its `submitter`.
//
// The submitter checks each bundle with `verifyInstantSettlement` before it submits it.
//
// 1. The issuer settles 250 to the investor, and submits the bundle itself.
// 2. The investor settles 100 back, spending the leaves the first result committed. The issuer
//    submits this bundle too, so every proof is built for the issuer's account.
// 3. A bundle built for the investor's account, checked by the issuer before it submits it: the
//    check fails (`ProofFailed`), as the chain would refuse it (`InvalidProof`), nothing is
//    submitted, and both parties discard their pending updates.

// The client connects over WebSocket, with the `ws` package (a devDependency).
Object.assign(global, { WebSocket: require('ws') });

// The Node.js build with PolymeshClient and the dev-chain helpers: `npm run build:node:client`.
const {
    InstantSettlementProofBuilder,
    LegBuilder,
    MasterSeed,
    PolymeshClient,
    SettlementBuilder,
} = require('../pkg-node-client/polymesh_dart_wasm.js');

// Deterministic test keys, so re-runs reuse the accounts already registered on the dev chain.
// This is the well-known BIP-39 test mnemonic: never use it for real funds.
const TEST_MNEMONIC = 'abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about';
// Account index of each test role.
const ISSUER = 0, MEDIATOR = 1, INVESTOR = 2;

/** @typedef {import('../pkg-node-client/polymesh_dart_wasm.js').AccountAssetState} AccountAssetState */
/** @typedef {import('../pkg-node-client/polymesh_dart_wasm.js').AccountKeys} AccountKeys */
/** @typedef {import('../pkg-node-client/polymesh_dart_wasm.js').PolymeshSigner} PolymeshSigner */
/** @typedef {{ name: string, keys: AccountKeys, state: AccountAssetState }} Party */

/**
 * Returns `value`, or throws if it is `null` or `undefined`: for a value that must exist by this
 * point, such as a signer's identity right after onboarding.
 * @template T
 * @param {T | null | undefined} value
 * @param {string} what
 * @returns {T}
 */
function required(value, what) {
    if (value === null || value === undefined) throw new Error(`${what} is missing`);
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

console.log('=== Polymesh DART WASM instant settlement example ===\n');

async function main() {
    const client = await PolymeshClient.connect('ws://localhost:9944');
    client.finalize = false; // faster on a dev chain

    const testSeed = MasterSeed.fromMnemonic(TEST_MNEMONIC);
    const issuerKeys = testSeed.deriveAccountKeys(ISSUER);
    const mediatorKeys = testSeed.deriveAccountKeys(MEDIATOR);
    const investorKeys = testSeed.deriveAccountKeys(INVESTOR);
    testSeed.clear();

    // Onboard the identities and register their account keys, if a previous run hasn't.
    const issuer = client.newSigner('//TestIssuer');
    const mediator = client.newSigner('//TestMediator');
    const investor = client.newSigner('//TestInvestor');
    for (const [signer, keys] of /** @type {const} */ ([[issuer, issuerKeys], [mediator, mediatorKeys], [investor, investorKeys]])) {
        if ((await signer.identity()) === null) await client.onboardSigner(signer);
        const did = required(await signer.identity(), 'The signer identity');
        if ((await client.getAccountIdentity(keys.publicKeys().accountPublicKey())) === null) {
            await signer.registerAccount(keys.accountRegistrationProof(did));
        }
    }
    const issuerDid = required(await issuer.identity(), 'The issuer identity');
    const investorDid = required(await investor.identity(), 'The investor identity');
    // Role claims from Alice, the dev chain's trusted issuer.
    await client.onboardConfidentialRoles(issuer, ['AssetCreator']);
    await client.onboardConfidentialRoles(mediator, ['Auditor', 'Mediator']);

    // A new asset whose legs the mediator must accept.
    const created = await issuer.createAsset('Instant settlement example', 'INSE', 0, [mediatorKeys.publicKeys()], [], 'Instant settlement example');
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
    const minted = await issuer.mintAsset(issuerState.assetMintingProof(issuerKeys, await pathOf(issuerState), issuerDid, supply));
    issuerState.commitPendingState(minted.leafIndex(), minted.commitment());
    console.log('Minted', supply, '- issuer balance', issuerState.balance());

    /** @type {Party} */
    const iss = { name: 'issuer', keys: issuerKeys, state: issuerState };
    /** @type {Party} */
    const inv = { name: 'investor', keys: investorKeys, state: investorState };

    /**
     * Builds a one-leg instant settlement of `amount` from `from` to `to`, every proof built for
     * `builtFor`'s account, and submits it with `submitWith`. The sender's and the receiver's
     * pending updates are committed with the result, or discarded unless the outcome is unknown.
     * @param {Party} from
     * @param {Party} to
     * @param {bigint} amount
     * @param {PolymeshSigner} builtFor
     * @param {PolymeshSigner} submitWith
     */
    async function instantSettle(from, to, amount, builtFor, submitWith) {
        // The settlement, against the latest asset tree root.
        const assetCurveTree = await client.getAssetCurveTree();
        const assetState = await client.getAssetState(assetId);
        const assetPath = await assetCurveTree.getLeafPathAndRoot(assetState.leafIndex());
        const settlementBuilder = new SettlementBuilder(`Instant ${from.name} to ${to.name}`, assetPath.rootBlock(), assetPath.root());
        settlementBuilder.addAssetPath(assetId, assetPath.path());
        settlementBuilder.addLeg(new LegBuilder(from.keys.publicKeys(), to.keys.publicKeys(), assetState, amount));
        const submitter = builtFor.accountId();
        const settlement = settlementBuilder.build(submitter);

        // The settlement isn't on chain yet: its reference and legs come from the proof.
        const legRef = { settlementRef: settlement.settlementRef(), legId: 0 };
        const leg = required(settlement.encryptedLegs().getLeg(0), 'The settlement leg');
        const check = {
            assetId,
            amount,
            sender: from.keys.publicKeys().encryptionPublicKey(),
            receiver: to.keys.publicKeys().encryptionPublicKey(),
        };

        // Each party builds its own affirmation, for the same submitter, and hands it to the
        // submitter, which bundles them in any order.
        const builder = new InstantSettlementProofBuilder(settlement);
        builder.addSenderAffirmation(from.state.instantSenderAffirmationProof(from.keys, await pathOf(from.state), legRef, leg, check, submitter));
        builder.addReceiverAffirmation(to.state.instantReceiverAffirmationProof(to.keys, await pathOf(to.state), legRef, leg, check, submitter));
        builder.addMediatorAffirmation(mediatorKeys.mediatorAffirmationProof(legRef, leg, true, check, submitter));
        const proof = builder.build();

        let result;
        try {
            // The bundle verifies only for the signer its proofs were built for.
            await submitWith.verifyInstantSettlement(proof);
            result = await submitWith.executeInstantSettlement(proof);
        } catch (e) {
            // Any code but `Chain` means nothing changed on chain (README "Pending state").
            if (!(e instanceof Error && 'code' in e && e.code === 'Chain')) {
                from.state.discardPendingState();
                to.state.discardPendingState();
            }
            throw e;
        }
        // Each party commits only if the leaf the chain inserted is its pending state's commitment.
        const sent = result.senderResult(0);
        from.state.commitPendingState(sent.leafIndex(), sent.commitment());
        const received = result.receiverResult(0);
        to.state.commitPendingState(received.leafIndex(), received.commitment());
        return leg;
    }

    // 1. The issuer settles to the investor and submits.
    const leg = await instantSettle(iss, inv, 250n, issuer, issuer);
    console.log('1. Issuer to investor, 250 - issuer balance', issuerState.balance(), 'investor balance', investorState.balance());
    if (issuerState.balance() !== 750n || investorState.balance() !== 250n) throw new Error('Unexpected balances');
    // The mediator decrypts the executed leg with its keys.
    const mediated = required(leg.tryDecryptAsMediatorOrAuditor(mediatorKeys.encryptionKeyPair(), {
        affirmationKey: mediatorKeys.publicKeys().accountPublicKey(),
        maxAmount: supply,
    }), 'The mediated leg');
    console.log('   The mediator sees', mediated.role, mediated.roleIndex, 'amount', mediated.amount);

    // 2. The investor settles back. The issuer submits again, so the proofs are built for the
    // issuer's account, whoever the leg's sender is. The proofs spend the leaves the first
    // result committed.
    await instantSettle(inv, iss, 100n, issuer, issuer);
    console.log('2. Investor to issuer, 100 - issuer balance', issuerState.balance(), 'investor balance', investorState.balance());
    if (issuerState.balance() !== 850n || investorState.balance() !== 150n) throw new Error('Unexpected balances');

    // 3. Proofs built for the investor's account, checked by the issuer: they don't verify for
    // the issuer's account, so nothing is submitted, and both parties discard their pending
    // updates.
    /** @type {any} */
    let refusal;
    try {
        await instantSettle(iss, inv, 50n, investor, issuer);
    } catch (e) {
        refusal = e;
    }
    if (refusal?.code !== 'ProofFailed') {
        throw new Error(`Expected a ProofFailed check, got ${refusal}`);
    }
    if (issuerState.hasPendingState() || investorState.hasPendingState()) throw new Error('The refused updates were not discarded');
    console.log('3. Bundle built for another submitter - refused before submitting:', refusal.code, '- pending updates discarded');

    console.log('=== Example Complete ===');
    process.exit(0);
}

main().catch((e) => {
    console.error('   ✗ Error:', e);
    process.exit(1);
});
