// Node.js example for using Polymesh DART WASM
// Run with: node examples/node-example.js

//const WebSocket = require('ws');
Object.assign(global, { WebSocket: require('ws') });

const {
    MasterSeed,
    AssetState,
    PolymeshClient,
    PolymeshSigner,
    SettlementBuilder,
    LegBuilder,
} = require('../pkg-node/polymesh_dart_wasm.js');

// Deterministic test keys, so re-runs reuse the accounts already registered on the dev chain.
// This is the well-known BIP-39 test mnemonic: never use it for real funds.
const TEST_MNEMONIC = 'abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about';
const testSeed = MasterSeed.fromMnemonic(TEST_MNEMONIC);
// Account index of each test role.
const ISSUER = 0, MEDIATOR = 1, INVESTOR = 2;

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

        issuer_did = await issuer.identity();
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

        investor_did = await investor.identity();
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

        mediator_did = await mediator.identity();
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
        const issuerRegistrationProof = issuerKeys.registerAccountProof(issuer_did);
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
        const investorRegistrationProof = investorKeys.registerAccountProof(investor_did);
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
        const mediatorRegistrationProof = mediatorKeys.registerAccountProof(mediator_did);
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
    var assetId = null;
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
        console.log('   Auditors:', assetState.auditorCount());
        console.log('');
    } catch (e) {
        console.error('   ✗ Error creating confidential asset:', e);
        process.exit(1);
    }

    // Warm-up the curve tree parameters data in memory by generate one proof.
    // Need to do this before generating the account registration proof to get a more accurate time for the proof generation.
    const assetRegistrationWarmup = issuerKeys.registerAccountAssetProof(assetId, issuer_did);

    // Register the issuer's account with the new asset.
    console.log('Registering issuer account with the new asset...');
    const timed_registration_proof = Date.now();
    const assetRegistration = issuerKeys.registerAccountAssetProof(assetId, issuer_did);
    console.log('   Registration proof generation took', Date.now() - timed_registration_proof, 'ms');
    var issuerAccountState = assetRegistration.getAccountAssetState();
    console.log('   Account asset registration proof bytes length:', assetRegistration.getProofBytes().length);
    try {
        const results = await issuer.registerAccountAsset(assetRegistration.getProof());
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
        const leaf = issuerAccountState.leafIndex();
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
        const results = await issuer.mintAsset(mintingProof);
        // Commit pending state to account state
        const newLeaf = results.leafIndex();
        console.log('  New Account leaf index from tx results:', newLeaf);
        issuerAccountState.commitPendingState(newLeaf);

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
    const investorAssetRegistration = investorKeys.registerAccountAssetProof(assetId, investor_did);
    console.log('   Registration proof generation took', Date.now() - timed_registration2_proof, 'ms');
    var investorAccountState = investorAssetRegistration.getAccountAssetState();
    console.log('   Account asset registration proof bytes length:', investorAssetRegistration.getProofBytes().length);
    try {
        const results = await investor.registerAccountAsset(investorAssetRegistration.getProof());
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

    // Get the last block number and root from the asset curve tree.
    const blockNumber = await assetCurveTree.getLastBlockNumber();
    const timed_root = Date.now();
    const assetTreeRoot = await assetCurveTree.getRoot(blockNumber);
    console.log('   Asset curve tree root retrieval took', Date.now() - timed_root, 'ms');

    // Get the asset state and asset path.
    const timed_asset_state = Date.now();
    const assetState = await client.getAssetState(assetId); // Using the Rust client here to create the `AssetState` object from on-chain data.
    console.log('   Asset state retrieval took', Date.now() - timed_asset_state, 'ms');
    // The `AssetState` object can be recreated from the asset keys on-chain.
    // const assetKeys = await api.query.confidentialAssets.keys(assetId);
    // const assetState = new AssetState(assetId, assetKeys.unwrap().toU8a());
    const assetLeafIndex = assetState.leafIndex();
    const timed_asset_path = Date.now();
    const assetPath = await assetCurveTree.getLeafPath(assetLeafIndex);
    console.log('   Asset path retrieval took', Date.now() - timed_asset_path, 'ms');

    // Build a settlement proof to transfer some asset from issuer to investor.
    console.log('Building settlement proof to transfer asset from issuer to investor...');

    // Create a settlement builder
    const timed_settlement_build = Date.now();
    const settlementBuilder = new SettlementBuilder("Test memo", blockNumber, assetTreeRoot);

    // Add the asset path to the settlement builder
    settlementBuilder.addAssetPath(assetId, assetPath); // If the same asset is used in multiple legs, only need to add the asset path once.

    // Add a leg to transfer asset from issuer to investor
    const transferAmount = BigInt(250);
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
    var settlementRef = null;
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

    try {
        // Try to decrypt leg with issuer keys
        console.log('   Trying to decrypt leg with issuer keys...');
        const decrypted_leg_issuer = encryptedLeg.tryDecrypt(issuerKeys);
        if (decrypted_leg_issuer !== null) {
            const leg = decrypted_leg_issuer;
            console.log(`   ✓ Decrypted leg:`);
            console.log('     Sender Public Key:', leg.sender?.toJson());
            console.log('     Receiver Public Key:', leg.receiver?.toJson());
            console.log('     Asset ID:', leg.assetId);
            console.log('     Amount:', leg.amount.toString());
        } else {
            console.log(`   ✗ Could not decrypt leg`);
        }
        console.log('');

        // Try to decrypt leg with investor keys
        console.log('   Trying to decrypt leg with investor keys...');
        const decrypted_leg_investor = encryptedLeg.tryDecrypt(investorKeys);
        if (decrypted_leg_investor !== null) {
            const leg = decrypted_leg_investor;
            console.log(`   ✓ Decrypted leg:`);
            console.log('     Sender Public Key:', leg.sender?.toJson());
            console.log('     Receiver Public Key:', leg.receiver?.toJson());
            console.log('     Asset ID:', leg.assetId);
            console.log('     Amount:', leg.amount.toString());
        } else {
            console.log(`   ✗ Could not decrypt leg`);
        }
        console.log('');

        // Try to decrypt leg with mediator keys
        console.log('   Trying to decrypt leg with mediator keys...');
        const decrypted_leg_mediator = encryptedLeg.tryDecryptAsMediatorOrAuditor(mediatorEncryptionKey);
        if (decrypted_leg_mediator) {
            const leg = decrypted_leg_mediator;
            console.log(`   ✓ Decrypted leg:`);
            console.log('     Sender Public Key:', leg.sender?.toJson());
            console.log('     Receiver Public Key:', leg.receiver?.toJson());
            console.log('     Asset ID:', leg.assetId);
            console.log('     Amount:', leg.amount.toString());
        } else {
            console.log(`   ✗ Could not decrypt leg`);
        }
        console.log('');
    } catch (e) {
        console.error('   ✗ Error decrypting settlement leg:', e);
        process.exit(1);
    }

    // Affirm settlement leg as the sender (issuer)
    try {
        const leaf = issuerAccountState.leafIndex();
        console.log('Get the path to the issuer account leaf: ', leaf);
        const timed_leaf_path = Date.now();
        const issuerAccountLeafPath = await accountCurveTree.getLeafPathAndRoot(leaf);
        console.log('   Leaf path retrieval took', Date.now() - timed_leaf_path, 'ms');

        // The issuer's account balance before affirming
        console.log('   Issuer Account Asset State before affirming:', issuerAccountState.balance());

        // Generate sender affirmation proof
        console.log('Generating sender affirmation proof for issuer account...');
        const timed_proof = Date.now();
        const senderAffirmProof = issuerAccountState.senderAffirmProof(
            issuerKeys,
            issuerAccountLeafPath,
            settlementRef,
            0,
            encryptedLeg,
            assetId,
        );
        console.log('   Proof generation took', Date.now() - timed_proof, 'ms');
        console.log('   ✓ Generated sender affirmation proof');
        console.log('   Sender affirmation Proof Bytes Length:', senderAffirmProof.toBytes().length);

        // Affirm the settlement leg as the sender
        console.log('Affirming settlement leg as sender...');
        const results = await issuer.senderAffirmation(senderAffirmProof);
        // Commit pending state to account state
        const newLeaf = results.leafIndex();
        console.log('  New Account leaf index from tx results:', newLeaf);
        issuerAccountState.commitPendingState(newLeaf);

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
        const leaf = investorAccountState.leafIndex();
        console.log('Get the path to the investor account leaf: ', leaf);
        const timed_leaf_path = Date.now();
        const investorAccountLeafPath = await accountCurveTree.getLeafPathAndRoot(leaf);
        console.log('   Leaf path retrieval took', Date.now() - timed_leaf_path, 'ms');

        // The investor's account balance before affirming
        console.log('   Investor Account Asset State before affirming:', investorAccountState.balance());

        // Generate receiver affirmation proof
        console.log('Generating receiver affirmation proof for investor account...');
        const timed_proof = Date.now();
        const receiverAffirmProof = investorAccountState.receiverAffirmProof(
            investorKeys,
            investorAccountLeafPath,
            settlementRef,
            0,
            encryptedLeg,
            assetId,
        );
        console.log('   Proof generation took', Date.now() - timed_proof, 'ms');
        console.log('   ✓ Generated receiver affirmation proof');
        console.log('   Receiver affirmation Proof Bytes Length:', receiverAffirmProof.toBytes().length);

        // Affirm the settlement leg as the receiver
        console.log('Affirming settlement leg as receiver...');
        const results = await investor.receiverAffirmation(receiverAffirmProof);
        // Commit pending state to account state
        const newLeaf = results.leafIndex();
        console.log('  New Account leaf index from tx results:', newLeaf);
        investorAccountState.commitPendingState(newLeaf);

        // The investor's account balance after affirming
        console.log('   Investor Account Asset Balance after affirming:', investorAccountState.balance());

        console.log('   Account Asset State after affirming:', investorAccountState.toJson());
        console.log('   ✓ Receiver affirm with tx hash:', results.blockHash());
        console.log('');
    } catch (e) {
        console.error('   ✗ Error affirming settlement leg as receiver:', e);
        process.exit(1);
    }

    // All parties have affirmed the settlement it should now have executed on-chain.  The receiver can now claim their assets.

    // Receiver (investor) claims the asset from the settlement leg
    try {
        const leaf = investorAccountState.leafIndex();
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
            settlementRef,
            0,
            encryptedLeg,
            assetId,
        );
        console.log('   Proof generation took', Date.now() - timed_proof, 'ms');
        console.log('   ✓ Generated claim proof');
        console.log('   Claim Proof Bytes Length:', claimProof.toBytes().length);

        // Claim the asset from the settlement leg
        console.log('Claiming asset from settlement leg as receiver...');
        const results = await investor.receiverClaim(claimProof);
        // Commit pending state to account state
        const newLeaf = results.leafIndex();
        console.log('  New Account leaf index from tx results:', newLeaf);
        investorAccountState.commitPendingState(newLeaf);

        // The investor's account balance after claiming
        console.log('   Investor Account Asset Balance after claiming:', investorAccountState.balance());

        console.log('   Account Asset State after claiming:', investorAccountState.toJson());
        console.log('   ✓ Receiver claim with tx hash:', results.blockHash());
        console.log('');
    } catch (e) {
        console.error('   ✗ Error claiming asset from settlement leg as receiver:', e);
        process.exit(1);
    }

    console.log('=== Example Complete ===');
    process.exit(0);
}

main();
