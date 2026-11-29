// Node.js example for using Polymesh DART WASM
// Run with: node examples/node-example.js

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
const testSeed = MasterSeed.fromMnemonic(TEST_MNEMONIC);
// Account index of each test role.
const ISSUER = 0, MEDIATOR = 1, INVESTOR = 2;

/** @typedef {import('../pkg-node-client/polymesh_dart_wasm.js').AccountAssetState} AccountAssetState */
/** @typedef {import('../pkg-node-client/polymesh_dart_wasm.js').AccountStateResult} AccountStateResult */

/**
 * Prints a decrypted settlement leg, or that the keys can't decrypt it.
 * @param {import('../pkg-node-client/polymesh_dart_wasm.js').SettlementLeg | undefined} leg
 */
function printLeg(leg) {
    if (leg === undefined) {
        console.log('   ✗ Could not decrypt leg');
    } else {
        console.log('   ✓ Decrypted leg:');
        console.log('     Role:', leg.role, leg.roleIndex === undefined ? '' : `(index ${leg.roleIndex})`);
        console.log('     Sender encryption key:', leg.sender?.toHex() ?? '(hidden)');
        console.log('     Receiver encryption key:', leg.receiver?.toHex() ?? '(hidden)');
        console.log('     Asset ID:', leg.assetId);
        console.log('     Amount:', leg.amount.toString());
    }
    console.log('');
}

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

console.log('=== Polymesh DART WASM Node.js Example ===\n');

async function main() {
    const client = await PolymeshClient.connect("ws://localhost:9944");
    console.log('   ✓ Connected to Polymesh node');
    console.log('   Client:', client);
    console.log('');

    // Set whether to finalize transactions or not (for faster testing).
    client.finalize = false;
    console.log('   ✓ Set client finalize to false for faster testing');
    console.log('');

    // Create some test users and onboard them if needed.
    console.log('Creating and onboarding test issuer...');
    const issuer = client.newSigner("//TestIssuer");
    // Check if the signer has an identity
    var issuer_did = await issuer.identity();
    if (issuer_did === null) {
        console.log('   No identity found for signer, onboarding account...');
        await client.onboardSigner(issuer);

        issuer_did = required(await issuer.identity(), 'The issuer identity');
        console.log('   ✓ Account onboarded DID:', issuer_did);
    } else {
        console.log('   Signer identity DID:', issuer_did);
    }
    console.log('');

    // Create and onboard an investor.
    console.log('Creating and onboarding test investor...');
    const investor = client.newSigner("//TestInvestor");
    var investor_did = await investor.identity();
    if (investor_did === null) {
        console.log('   No identity found for signer, onboarding account...');
        await client.onboardSigner(investor);

        investor_did = required(await investor.identity(), 'The investor identity');
        console.log('   ✓ Account onboarded DID:', investor_did);
    } else {
        console.log('   Signer identity DID:', investor_did);
    }
    console.log('');

    // Create and onboard an mediator (sometimes used as an auditor).
    console.log('Creating and onboarding test mediator...');
    const mediator = client.newSigner("//TestMediator");
    var mediator_did = await mediator.identity();
    if (mediator_did === null) {
        console.log('   No identity found for signer, onboarding account...');
        await client.onboardSigner(mediator);

        mediator_did = required(await mediator.identity(), 'The mediator identity');
        console.log('   ✓ Account onboarded DID:', mediator_did);
    } else {
        console.log('   Signer identity DID:', mediator_did);
    }
    console.log('');

    // Confidential-asset roles need a KYC claim from a trusted issuer (Alice on a dev chain).
    console.log('Granting confidential asset role claims...');
    await client.onboardConfidentialRoles(issuer, ["AssetCreator"]);
    await client.onboardConfidentialRoles(mediator, ["Auditor", "Mediator"]);
    console.log('   ✓ Role claims granted');
    console.log('');

    // Derive account keys from the test mnemonic
    console.log('Creating account keys for test issuer...');
    const issuerKeys = testSeed.deriveAccountKeys(ISSUER);
    const issuerPublicKeys = issuerKeys.publicKeys();
    console.log('   Public keys JSON:');
    console.log('  ', issuerPublicKeys.toJson());
    console.log('');

    // Register the issuer's account keys if not already registered
    const issuerAccountDid = await client.getAccountIdentity(issuerPublicKeys.accountPublicKey());
    if (issuerAccountDid === null) {
        console.log('   No account identity found for issuer keys, registering account keys...');
        const timed_registration_proof = Date.now();
        const issuerRegistrationProof = issuerKeys.accountRegistrationProof(issuer_did);
        console.log('   Registration proof generation took', Date.now() - timed_registration_proof, 'ms');
        console.log('   Registration proof bytes length:', issuerRegistrationProof.toBytes().length);
        const txHash = await issuer.registerAccount(issuerRegistrationProof);
        console.log('   ✓ Account keys registered with tx hash:', txHash);
    } else {
        console.log('   Account identity DID for issuer keys:', issuerAccountDid);
    }

    // Create account keys for test investor
    console.log('Creating account keys for test investor...');
    const investorKeys = testSeed.deriveAccountKeys(INVESTOR);
    const investorPublicKeys = investorKeys.publicKeys();
    console.log('   Public keys JSON:');
    console.log('  ', investorPublicKeys.toJson());
    console.log('');

    // Register the investor's account keys if not already registered
    const investorAccountDid = await client.getAccountIdentity(investorPublicKeys.accountPublicKey());
    if (investorAccountDid === null) {
        console.log('   No account identity found for investor keys, registering account keys...');
        const timed_registration_proof = Date.now();
        const investorRegistrationProof = investorKeys.accountRegistrationProof(investor_did);
        console.log('   Registration proof generation took', Date.now() - timed_registration_proof, 'ms');
        console.log('   Registration proof bytes length:', investorRegistrationProof.toBytes().length);
        const txHash = await investor.registerAccount(investorRegistrationProof);
        console.log('   ✓ Account keys registered with tx hash:', txHash);
    } else {
        console.log('   Account identity DID for investor keys:', investorAccountDid);
    }
    console.log('');

    // Create account keys for test mediator
    console.log('Creating account keys for test mediator...');
    const mediatorKeys = testSeed.deriveAccountKeys(MEDIATOR);
    const mediatorEncryptionKey = mediatorKeys.encryptionKeyPair();
    const mediatorPublicKeys = mediatorKeys.publicKeys();
    const mediatorEncryptionPublicKey = mediatorPublicKeys.encryptionPublicKey();
    console.log('   Public keys JSON:');
    console.log('  ', mediatorPublicKeys.toJson());
    console.log('');

    // Register the mediator's account keys if not already registered
    const mediatorAccountDid = await client.getAccountIdentity(mediatorPublicKeys.accountPublicKey());
    if (mediatorAccountDid === null) {
        console.log('   No account identity found for mediator keys, registering account keys...');
        const timed_registration_proof = Date.now();
        const mediatorRegistrationProof = mediatorKeys.accountRegistrationProof(mediator_did);
        console.log('   Registration proof generation took', Date.now() - timed_registration_proof, 'ms');
        console.log('   Registration proof bytes length:', mediatorRegistrationProof.toBytes().length);
        const txHash = await mediator.registerAccount(mediatorRegistrationProof);
        console.log('   ✓ Account keys registered with tx hash:', txHash);
    } else {
        console.log('   Account identity DID for mediator keys:', mediatorAccountDid);
    }
    console.log('');

    // Create the asset on-chain using the issuer signer.
    console.log('Creating confidential asset on-chain...');
    /** @type {number} */
    let assetId;
    try {
        const mediators = [];
        const auditors = [mediatorEncryptionPublicKey]; // Just use mediator as auditor for this example.
        const results = await issuer.createAsset("Test name", "TST", 2, mediators, auditors, "Test Confidential Asset metadata");
        const assetState = results.assetState();
        assetId = assetState.assetId();
        console.log('   ✓ Confidential asset created with Asset ID:', assetId);
        console.log('   ✓ Asset state created block hash:', results.blockHash());
        console.log('   Asset ID:', assetState.assetId());
        console.log('   Mediators:', assetState.mediatorCount());
        console.log('   Encryption keys (auditors and mediators):', assetState.encryptionKeyCount());
        console.log('');
    } catch (e) {
        console.error('   ✗ Error creating confidential asset:', e);
        process.exit(1);
    }

    // Warm-up the curve tree parameters data in memory by generate one proof.
    // Need to do this before generating the account registration proof to get a more accurate time for the proof generation.
    const assetRegistrationWarmup = issuerKeys.accountAssetRegistration(assetId, issuer_did);

    // Register the issuer's account with the new asset.
    console.log('Registering issuer account with the new asset...');
    const timed_registration_proof = Date.now();
    const assetRegistration = issuerKeys.accountAssetRegistration(assetId, issuer_did);
    console.log('   Registration proof generation took', Date.now() - timed_registration_proof, 'ms');
    var issuerAccountState = assetRegistration.accountAssetState();
    console.log('   Account asset registration proof bytes length:', assetRegistration.proof().toBytes().length);
    try {
        const results = await issuer.registerAccountAsset(assetRegistration.proof());
        // a registration has no pending state: just record the leaf index
        const leaf = results.leafIndex();
        console.log('  Account leaf index from tx results:', leaf);
        issuerAccountState.setLeafIndex(leaf);
        console.log('   ✓ Issuer account registered with asset with tx hash:', results.blockHash());
        console.log('   Account Asset State:', issuerAccountState.toJson());
        console.log('   Issuer Account Leaf Index:', leaf);
        console.log('');
    } catch (e) {
        console.error('   ✗ Error registering issuer account with asset:', e);
        process.exit(1);
    }

    // Get the account curve tree.
    console.log('Getting account curve tree...');
    const accountCurveTree = await client.getAccountCurveTree();
    console.log('   ✓ Retrieved account curve tree');
    console.log('   Account Curve Tree:', accountCurveTree);
    console.log('');

    // Mint some asset to the into the issuer's account.
    const mintAmount = 123456789123n;
    try {
        const leaf = leafIndexOf(issuerAccountState);
        console.log('Get the path to the issuer account leaf: ', leaf);
        const timed_leaf_path = Date.now();
        const issuerAccountLeafPath = await accountCurveTree.getLeafPathAndRoot(leaf);
        console.log('   Leaf path retrieval took', Date.now() - timed_leaf_path, 'ms');

        // The issuer's account balance before minting
        console.log('   Issuer Account Asset State before minting:', issuerAccountState.balance());

        // Generate minting proof
        console.log('Generating asset minting proof for issuer account...');
        const timed_proof = Date.now();
        const mintingProof = issuerAccountState.assetMintingProof(
            issuerKeys,
            issuerAccountLeafPath,
            issuer_did,
            mintAmount
        );
        console.log('   Proof generation took', Date.now() - timed_proof, 'ms');
        console.log('   ✓ Generated asset minting proof');
        console.log('   Minting Proof Bytes Length:', mintingProof.toBytes().length);

        // Mint the asset
        console.log('Minting asset to issuer account...');
        const results = await submitAndCommit(issuerAccountState, () => issuer.mintAsset(mintingProof));
        console.log('  New Account leaf index from tx results:', results.leafIndex());

        // The issuer's account balance after minting
        console.log('   Issuer Account Asset Balance after minting:', issuerAccountState.balance());

        console.log('   Account Asset State after minting:', issuerAccountState.toJson());
        console.log('   ✓ Minted asset with tx hash:', results.blockHash());
        console.log('');
    } catch (e) {
        console.error('   ✗ Error getting issuer account leaf path:', e);
        process.exit(1);
    }

    // Register the investor's account with the new asset.
    console.log('Registering investor account with the new asset...');
    const timed_registration2_proof = Date.now();
    const investorAssetRegistration = investorKeys.accountAssetRegistration(assetId, investor_did);
    console.log('   Registration proof generation took', Date.now() - timed_registration2_proof, 'ms');
    var investorAccountState = investorAssetRegistration.accountAssetState();
    console.log('   Account asset registration proof bytes length:', investorAssetRegistration.proof().toBytes().length);
    try {
        const results = await investor.registerAccountAsset(investorAssetRegistration.proof());
        // a registration has no pending state: just record the leaf index
        const leaf = results.leafIndex();
        console.log('  Account leaf index from tx results:', leaf);
        investorAccountState.setLeafIndex(leaf);
        console.log('   ✓ Investor account registered with asset with tx hash:', results.blockHash());
        console.log('   Account Asset State:', investorAccountState.toJson());
        console.log('');
    } catch (e) {
        console.error('   ✗ Error registering investor account with asset:', e);
        process.exit(1);
    }

    // Get the asset curve tree.
    console.log('Getting asset curve tree...');
    const assetCurveTree = await client.getAssetCurveTree();
    console.log('   ✓ Retrieved asset curve tree');
    console.log('   Asset Curve Tree:', assetCurveTree);
    console.log('');

    // Get the asset state, then the asset path and the tree root, both at one block.
    const timed_asset_state = Date.now();
    const assetState = await client.getAssetState(assetId); // Using the Rust client here to create the `AssetState` object from on-chain data.
    console.log('   Asset state retrieval took', Date.now() - timed_asset_state, 'ms');
    // With Polkadot.js, build the `AssetState` from the chain's asset keys and frozen flag instead:
    // const assetKeys = await api.query.confidentialAssets.keys(assetId);
    // const frozen = await api.query.confidentialAssets.assetFrozen(assetId);
    // const assetState = new AssetState(assetId, assetKeys.unwrap().toU8a(), frozen.isSome);
    const assetLeafIndex = assetState.leafIndex();
    const timed_asset_path = Date.now();
    // With no block number, the path is read at the tree's last update; a settlement with several
    // assets passes one `getLastBlockNumber()` to each asset's `getLeafPathAndRoot` instead.
    const assetPath = await assetCurveTree.getLeafPathAndRoot(assetLeafIndex);
    console.log('   Asset path retrieval took', Date.now() - timed_asset_path, 'ms');

    // Build a settlement proof to transfer some asset from issuer to investor.
    console.log('Building settlement proof to transfer asset from issuer to investor...');

    // Create a settlement builder
    const timed_settlement_build = Date.now();
    const settlementBuilder = new SettlementBuilder("Test memo", assetPath.rootBlock(), assetPath.root());

    // Add the asset path to the settlement builder
    settlementBuilder.addAssetPath(assetId, assetPath.path()); // If the same asset is used in multiple legs, only need to add the asset path once.

    // Add a leg to transfer asset from issuer to investor
    const transferAmount = 250n;
    const issuerLegBuilder = new LegBuilder(issuerPublicKeys, investorPublicKeys, assetState, transferAmount);
    settlementBuilder.addLeg(issuerLegBuilder);

    // Build the settlement proof
    const settlementProof = settlementBuilder.build();
    console.log('   Settlement proof build took', Date.now() - timed_settlement_build, 'ms');

    console.log('   ✓ Built settlement proof');
    console.log('   Settlement Proof Bytes Length:', settlementProof.toBytes().length);
    console.log('');

    // Create the settlement on-chain using the issuer signer.
    console.log('Creating settlement on-chain...');
    /** @type {string} */
    let settlementRef;
    try {
        const results = await issuer.createSettlement(settlementProof);
        settlementRef = results.settlementRef();
        console.log('   ✓ Settlement created with tx hash:', results.blockHash());
        console.log('');
    } catch (e) {
        console.error('   ✗ Error creating settlement:', e);
        process.exit(1);
    }

    // Retrieve and try to decrypt the settlement legs
    console.log('Retrieving and trying to decrypt settlement legs...');
    const settlement_legs = await client.getSettlementLegs(settlementRef);
    console.log('   ✓ Retrieved settlement with', settlement_legs.legCount(), 'legs');
    const encryptedLeg = settlement_legs.getLeg(0);
    if (encryptedLeg === undefined) {
        console.error('   ✗ The settlement has no leg 0');
        process.exit(1);
    }

    try {
        // The sender and the receiver decrypt the leg with their account keys.
        console.log('   Trying to decrypt leg with issuer keys...');
        printLeg(encryptedLeg.tryDecrypt(issuerKeys));
        console.log('   Trying to decrypt leg with investor keys...');
        printLeg(encryptedLeg.tryDecrypt(investorKeys));

        // A mediator or auditor decrypts with its encryption key pair. A mediator also passes its
        // account public key as `affirmationKey`, or the leg's role comes back as `Auditor`. This
        // asset names the mediator's key only as an auditor, so the role is `Auditor`; for a key
        // in the asset's mediators it would be `Mediator`, with `roleIndex` the index the chain
        // records the mediator's affirmation under.
        console.log('   Trying to decrypt leg with mediator keys...');
        printLeg(encryptedLeg.tryDecryptAsMediatorOrAuditor(mediatorEncryptionKey, {
            affirmationKey: mediatorPublicKeys.accountPublicKey(),
            // The amount search is bounded by maxAmount: pass the smallest bound you know is safe
            // (here the minted supply, which no leg can exceed). A larger bound decrypts slower.
            maxAmount: mintAmount,
        }));
    } catch (e) {
        console.error('   ✗ Error decrypting settlement leg:', e);
        process.exit(1);
    }

    // Affirm settlement leg as the sender (issuer)
    try {
        const leaf = leafIndexOf(issuerAccountState);
        console.log('Get the path to the issuer account leaf: ', leaf);
        const timed_leaf_path = Date.now();
        const issuerAccountLeafPath = await accountCurveTree.getLeafPathAndRoot(leaf);
        console.log('   Leaf path retrieval took', Date.now() - timed_leaf_path, 'ms');

        // The issuer's account balance before affirming
        console.log('   Issuer Account Asset State before affirming:', issuerAccountState.balance());

        // Generate sender affirmation proof
        console.log('Generating sender affirmation proof for issuer account...');
        const timed_proof = Date.now();
        const senderAffirmationProof = issuerAccountState.senderAffirmationProof(
            issuerKeys,
            issuerAccountLeafPath,
            { settlementRef, legId: 0 },
            encryptedLeg,
            { assetId },
        );
        console.log('   Proof generation took', Date.now() - timed_proof, 'ms');
        console.log('   ✓ Generated sender affirmation proof');
        console.log('   Sender affirmation Proof Bytes Length:', senderAffirmationProof.toBytes().length);

        // Affirm the settlement leg as the sender
        console.log('Affirming settlement leg as sender...');
        const results = await submitAndCommit(issuerAccountState, () => issuer.senderAffirmation(senderAffirmationProof));
        console.log('  New Account leaf index from tx results:', results.leafIndex());

        // The issuer's account balance after affirming
        console.log('   Issuer Account Asset Balance after affirming:', issuerAccountState.balance());

        console.log('   Account Asset State after affirming:', issuerAccountState.toJson());
        console.log('   ✓ Sender affirm with tx hash:', results.blockHash());
        console.log('');
    } catch (e) {
        console.error('   ✗ Error affirming settlement leg as sender:', e);
        process.exit(1);
    }

    // Affirm settlement leg as the receiver (investor)
    try {
        const leaf = leafIndexOf(investorAccountState);
        console.log('Get the path to the investor account leaf: ', leaf);
        const timed_leaf_path = Date.now();
        const investorAccountLeafPath = await accountCurveTree.getLeafPathAndRoot(leaf);
        console.log('   Leaf path retrieval took', Date.now() - timed_leaf_path, 'ms');

        // The investor's account balance before affirming
        console.log('   Investor Account Asset State before affirming:', investorAccountState.balance());

        // Generate receiver affirmation proof
        console.log('Generating receiver affirmation proof for investor account...');
        const timed_proof = Date.now();
        const receiverAffirmationProof = investorAccountState.receiverAffirmationProof(
            investorKeys,
            investorAccountLeafPath,
            { settlementRef, legId: 0 },
            encryptedLeg,
            { assetId },
        );
        console.log('   Proof generation took', Date.now() - timed_proof, 'ms');
        console.log('   ✓ Generated receiver affirmation proof');
        console.log('   Receiver affirmation Proof Bytes Length:', receiverAffirmationProof.toBytes().length);

        // Affirm the settlement leg as the receiver
        console.log('Affirming settlement leg as receiver...');
        const results = await submitAndCommit(investorAccountState, () => investor.receiverAffirmation(receiverAffirmationProof));
        console.log('  New Account leaf index from tx results:', results.leafIndex());

        // The investor's account balance after affirming
        console.log('   Investor Account Asset Balance after affirming:', investorAccountState.balance());

        console.log('   Account Asset State after affirming:', investorAccountState.toJson());
        console.log('   ✓ Receiver affirm with tx hash:', results.blockHash());
        console.log('');
    } catch (e) {
        console.error('   ✗ Error affirming settlement leg as receiver:', e);
        process.exit(1);
    }

    // Every party has affirmed, so the settlement executed with the receiver's affirmation. Each
    // party that affirmed the ordinary way now finishes its side: the receiver claims, the sender
    // updates its counter.

    // Receiver (investor) claims the asset from the settlement leg
    try {
        const leaf = leafIndexOf(investorAccountState);
        console.log('Get the path to the investor account leaf: ', leaf);
        const timed_leaf_path = Date.now();
        const investorAccountLeafPath = await accountCurveTree.getLeafPathAndRoot(leaf);
        console.log('   Leaf path retrieval took', Date.now() - timed_leaf_path, 'ms');

        // The investor's account balance before claiming
        console.log('   Investor Account Asset State before claiming:', investorAccountState.balance());

        // Generate claim proof
        console.log('Generating claim proof for investor account...');
        const timed_proof = Date.now();
        const claimProof = investorAccountState.receiverClaimProof(
            investorKeys,
            investorAccountLeafPath,
            { settlementRef, legId: 0 },
            encryptedLeg,
            { assetId },
        );
        console.log('   Proof generation took', Date.now() - timed_proof, 'ms');
        console.log('   ✓ Generated claim proof');
        console.log('   Claim Proof Bytes Length:', claimProof.toBytes().length);

        // Claim the asset from the settlement leg
        console.log('Claiming asset from settlement leg as receiver...');
        const results = await submitAndCommit(investorAccountState, () => investor.receiverClaim(claimProof));
        console.log('  New Account leaf index from tx results:', results.leafIndex());

        // The investor's account balance after claiming
        console.log('   Investor Account Asset Balance after claiming:', investorAccountState.balance());

        console.log('   Account Asset State after claiming:', investorAccountState.toJson());
        console.log('   ✓ Receiver claim with tx hash:', results.blockHash());
        console.log('');
    } catch (e) {
        console.error('   ✗ Error claiming asset from settlement leg as receiver:', e);
        process.exit(1);
    }

    // The sender (issuer) affirmed the ordinary way, so it finishes its side of the executed leg
    // with a counter update, which takes away the pending-transaction count its affirmation
    // added. The chain finalizes the settlement, and prunes its storage, once every party has
    // finished: here the receiver's claim and the sender's counter update.
    try {
        console.log('Updating the issuer counter for the executed leg...');
        const issuerAccountLeafPath = await accountCurveTree.getLeafPathAndRoot(leafIndexOf(issuerAccountState));
        const counterUpdateProof = issuerAccountState.senderCounterUpdateProof(
            issuerKeys,
            issuerAccountLeafPath,
            { settlementRef, legId: 0 },
            encryptedLeg,
            { assetId },
        );
        const results = await submitAndCommit(issuerAccountState, () => issuer.senderCounterUpdate(counterUpdateProof));
        console.log('   Issuer counter after the update:', issuerAccountState.counter()); // back to 0
        console.log('   ✓ Sender counter update with tx hash:', results.blockHash());
        console.log('');
    } catch (e) {
        console.error('   ✗ Error updating the issuer counter:', e);
        process.exit(1);
    }

    console.log('=== Example Complete ===');
    process.exit(0);
}

main().catch((e) => {
    console.error('   ✗ Error:', e);
    process.exit(1);
});
