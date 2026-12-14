// Node.js example: paying a relayer from a fee account, against a local development chain.
// Run with: node examples/node-example-fee-relayer.js
//
// The issuer registers a fee account and tops it up, then has a relayer submit its sender
// affirmation in a batch paid from that fee account:
//
// 1. The affirmation proof is built with the fee state's `relayerContext()` as its
//    `submitter`, so the chain verifies it under the payment's context.
// 2. The relayer prices the batch with `estimateRelayerFee`, and submits the fee payment
//    with `relayerSubmitBatchedProofs`, which verifies the payment for the relayer before
//    submitting anything.
// 3. The batch lands, the relayer is paid from the fee account, and both states commit.
// 4. The investor then claims through its own signer-submitted batch
//    (`submitBatchedProofs`).
// 5. The issuer's fee state is recovered from the observed updates alone:
//    `deriveFeeAccountState` replayed with `applyObservedTransition`.
//
// Like the other examples it assumes a development chain where the issuer's fee account is
// not registered yet.

// The client connects over WebSocket, with the `ws` package (a devDependency).
Object.assign(global, { WebSocket: require('ws') });

// The Node.js build with PolymeshClient and the dev-chain helpers: `npm run build:node:client`.
const {
    BatchedProofsBuilder,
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
/** @typedef {import('../pkg-node-client/polymesh_dart_wasm.js').FeeAccountState} FeeAccountState */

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

console.log('=== Polymesh DART WASM fee relayer example ===\n');

async function main() {
    const client = await PolymeshClient.connect('ws://localhost:9944');
    client.finalize = false; // faster on a dev chain

    const testSeed = MasterSeed.fromMnemonic(TEST_MNEMONIC);
    const issuerKeys = testSeed.deriveAccountKeys(ISSUER);
    const mediatorKeys = testSeed.deriveAccountKeys(MEDIATOR);
    const investorKeys = testSeed.deriveAccountKeys(INVESTOR);
    testSeed.clear();

    // Onboard the identities and register their account keys, if a previous run hasn't. The
    // relayer needs an identity and POLYX only for its own transaction fees.
    const issuer = client.newSigner('//TestIssuer');
    const mediator = client.newSigner('//TestMediator');
    const investor = client.newSigner('//TestInvestor');
    const relayer = client.newSigner('//TestRelayer');
    for (const [signer, keys] of /** @type {const} */ ([[issuer, issuerKeys], [mediator, mediatorKeys], [investor, investorKeys]])) {
        if ((await signer.identity()) === null) await client.onboardSigner(signer);
        const did = required(await signer.identity(), 'The signer identity');
        if ((await client.getAccountIdentity(keys.publicKeys().accountPublicKey())) === null) {
            await signer.registerAccount(keys.accountRegistrationProof(did));
        }
    }
    if ((await relayer.identity()) === null) await client.onboardSigner(relayer);
    const issuerDid = required(await issuer.identity(), 'The issuer identity');
    await client.onboardConfidentialRoles(issuer, ['AssetCreator']);
    await client.onboardConfidentialRoles(mediator, ['Auditor', 'Mediator']);

    // A confidential asset whose legs its mediator must accept.
    const created = await issuer.createAsset('Fee relayer example', 'FEEEX', 0, [mediatorKeys.publicKeys()], [], 'Fee relayer example');
    const assetId = created.assetId();

    // Register both accounts for the asset.
    const issuerRegistration = issuerKeys.accountAssetRegistration(assetId, issuerDid);
    const issuerState = issuerRegistration.accountAssetState();
    issuerState.setLeafIndex((await issuer.registerAccountAsset(issuerRegistration.proof())).leafIndex());
    const investorDid = required(await investor.identity(), 'The investor identity');
    const investorRegistration = investorKeys.accountAssetRegistration(assetId, investorDid);
    const investorState = investorRegistration.accountAssetState();
    investorState.setLeafIndex((await investor.registerAccountAsset(investorRegistration.proof())).leafIndex());

    const accountCurveTree = await client.getAccountCurveTree();
    /** @param {AccountAssetState} state */
    const pathOf = (state) => accountCurveTree.getLeafPathAndRoot(leafIndexOf(state));

    // Mint the issuer's supply.
    const minted = await issuer.mintAsset(issuerState.assetMintingProof(issuerKeys, await pathOf(issuerState), issuerDid, 1000n));
    issuerState.commitPendingState(minted.leafIndex(), minted.commitment());

    // Register the issuer's fee account and top it up.
    const registrationAmount = 1_000_000_000n;
    const topupAmount = 250_000_000n;
    const feeRegistration = issuerKeys.feeAccountRegistration(registrationAmount, issuerDid);
    const feeState = feeRegistration.feeAccountState();
    const registrationResults = await issuer.registerFeeAccounts(feeRegistration.batchedProof());
    const registrationLeaf = registrationResults[0].leafIndex();
    feeState.setLeafIndex(registrationLeaf);
    console.log('Fee account registered, balance', feeState.balance());

    const feeCurveTree = await client.getFeeAccountCurveTree();
    const topupPath = await feeCurveTree.getLeafPathAndRoot(required(feeState.leafIndex(), 'The fee leaf index'));
    const topupResults = await issuer.topupFeeAccounts(feeState.topupProof(issuerKeys, topupPath, topupAmount, issuerDid));
    feeState.commitPendingState(topupResults[0].leafIndex(), topupResults[0].commitment());
    console.log('Fee account topped up, balance', feeState.balance());

    // Create the settlement on chain.
    const assetCurveTree = await client.getAssetCurveTree();
    const assetState = await client.getAssetState(assetId);
    const assetPath = await assetCurveTree.getLeafPathAndRoot(assetState.leafIndex());
    const settlementBuilder = new SettlementBuilder('Fee relayer example', assetPath.rootBlock(), assetPath.root());
    settlementBuilder.addAssetPath(assetId, assetPath.path());
    settlementBuilder.addLeg(new LegBuilder(issuerKeys.publicKeys(), investorKeys.publicKeys(), assetState, 400n));
    const settlementRef = (await issuer.createSettlement(settlementBuilder.build())).settlementRef();
    const leg = required((await client.getSettlementLegs(settlementRef)).getLeg(0), 'The settlement leg');
    const legRef = { settlementRef, legId: 0 };
    const check = { assetId };

    // The sender affirmation, built for the fee state's relayer context and batched.
    const context = feeState.relayerContext();
    const affirmation = issuerState.senderAffirmationProof(issuerKeys, await pathOf(issuerState), legRef, leg, check, context);
    const batchBuilder = new BatchedProofsBuilder();
    batchBuilder.addSenderAffirmation(affirmation);
    const batch = batchBuilder.build();

    // The relayer prices the batch at the fee path's block, and is paid the estimate plus a
    // margin.
    const feePath = await feeCurveTree.getLeafPathAndRoot(required(feeState.leafIndex(), 'The fee leaf index'));
    const estimate = await client.estimateRelayerFee(batch, feePath.rootBlock());
    console.log('Relayer fee estimate: refTime', estimate.refTime, 'proofSize', estimate.proofSize, 'fee', estimate.fee);
    const paymentAmount = estimate.fee + estimate.fee / 10n + 1n;
    const payment = feeState.feePaymentProof(issuerKeys, feePath, batch, paymentAmount, relayer.accountId(), context);

    // The relayer submits. The fee state commits either way; the sender's pending state
    // commits only if the batch landed.
    const relayed = await relayer.relayerSubmitBatchedProofs(payment);
    feeState.commitPendingState(relayed.feeAccountState().leafIndex(), relayed.feeAccountState().commitment());
    if (!relayed.batchSucceeded()) {
        issuerState.discardPendingState();
        throw new Error(`The relayer batch failed: ${relayed.batchError()}`);
    }
    const sent = required(relayed.accountStates()[0], 'The sender affirmation result');
    issuerState.commitPendingState(sent.leafIndex(), sent.commitment());
    console.log('Relayer batch landed. Issuer balance', issuerState.balance(), '- fee balance', feeState.balance());
    if (issuerState.balance() !== 600n) throw new Error('Unexpected issuer balance after affirming');

    // The receiver affirms on its own, and the mediator accepts the leg: the settlement
    // executes.
    const receiverAffirmation = investorState.receiverAffirmationProof(investorKeys, await pathOf(investorState), legRef, leg, check);
    const affirmed = await investor.receiverAffirmation(receiverAffirmation);
    investorState.commitPendingState(affirmed.leafIndex(), affirmed.commitment());
    await mediator.mediatorAffirmation(mediatorKeys.mediatorAffirmationProof(legRef, leg, true, check));

    // The receiver claims through a batch its own signer submits.
    const claimProof = investorState.receiverClaimProof(investorKeys, await pathOf(investorState), legRef, leg, check, investor.accountId());
    const claimBuilder = new BatchedProofsBuilder();
    claimBuilder.addReceiverClaim(claimProof);
    const claimed = await investor.submitBatchedProofs(claimBuilder.build());
    investorState.commitPendingState(claimed[0].leafIndex(), claimed[0].commitment());
    console.log('Investor claimed through a submitted batch, balance', investorState.balance());
    if (investorState.balance() !== 400n) throw new Error('Unexpected investor balance after claiming');

    // Recover the issuer's fee state from the observed updates: derive the registration
    // state, check the payment's nullifier is upcoming, then replay the top-up and payment.
    const recovered = issuerKeys.deriveFeeAccountState(registrationAmount, issuerDid);
    recovered.setLeafIndex(registrationLeaf);
    recovered.applyObservedTransition({
        kind: 'FeeAccountTopup',
        amount: topupAmount,
        newCommitment: topupResults[0].commitment(),
        leafIndex: topupResults[0].leafIndex(),
    });
    if (!recovered.upcomingNullifiers(2).includes(payment.nullifier())) {
        throw new Error('The payment nullifier is not upcoming after the top-up');
    }
    recovered.applyObservedTransition({
        kind: 'FeePayment',
        amount: paymentAmount,
        newCommitment: relayed.feeAccountState().commitment(),
        leafIndex: relayed.feeAccountState().leafIndex(),
    });
    if (recovered.commitment() !== feeState.commitment() || recovered.balance() !== feeState.balance()) {
        throw new Error('The recovered fee state does not match the issuer fee state');
    }
    console.log('Recovered fee state matches, balance', recovered.balance());

    console.log('=== Example Complete ===');
    process.exit(0);
}

main().catch((e) => {
    console.error('   ✗ Error:', e);
    process.exit(1);
});
