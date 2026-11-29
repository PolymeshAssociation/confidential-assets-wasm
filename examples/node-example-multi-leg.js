// Node.js example for using Polymesh DART WASM: a two-leg settlement with a mediator.
// Run with: node examples/node-example-multi-leg.js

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
const ISSUER = 0, MEDIATOR = 1, INVESTOR1 = 3, INVESTOR2 = 4;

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

    // Create and onboard some investors.
    console.log('Creating and onboarding test investor 1...');
    const investor1 = client.newSigner("//TestInvestor1");
    var investor1_did = await investor1.identity();
    if (investor1_did === null) {
        console.log('   No identity found for signer, onboarding account...');
        await client.onboardSigner(investor1);

        investor1_did = required(await investor1.identity(), 'The investor1 identity');
        console.log('   ✓ Account onboarded DID:', investor1_did);
    } else {
        console.log('   Signer identity DID:', investor1_did);
    }
    console.log('');

    console.log('Creating and onboarding test investor 2...');
    const investor2 = client.newSigner("//TestInvestor2");
    var investor2_did = await investor2.identity();
    if (investor2_did === null) {
        console.log('   No identity found for signer, onboarding account...');
        await client.onboardSigner(investor2);

        investor2_did = required(await investor2.identity(), 'The investor2 identity');
        console.log('   ✓ Account onboarded DID:', investor2_did);
    } else {
        console.log('   Signer identity DID:', investor2_did);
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
        const issuerRegistrationProof = issuerKeys.accountRegistrationProof(issuer_did);
        console.log('   Registration proof bytes length:', issuerRegistrationProof.toBytes().length);
        const txHash = await issuer.registerAccount(issuerRegistrationProof);
        console.log('   ✓ Account keys registered with tx hash:', txHash);
    } else {
        console.log('   Account identity DID for issuer keys:', issuerAccountDid);
    }

    // Create account keys for the investors.
    console.log('Creating account keys for test investor 1...');
    const investor1Keys = testSeed.deriveAccountKeys(INVESTOR1);
    const investor1PublicKeys = investor1Keys.publicKeys();
    console.log('   Public keys JSON:');
    console.log('  ', investor1PublicKeys.toJson());
    console.log('');

    // Register the investor 1's account keys if not already registered
    const investor1AccountDid = await client.getAccountIdentity(investor1PublicKeys.accountPublicKey());
    if (investor1AccountDid === null) {
        console.log('   No account identity found for investor keys, registering account keys...');
        const investorRegistrationProof = investor1Keys.accountRegistrationProof(investor1_did);
        console.log('   Registration proof bytes length:', investorRegistrationProof.toBytes().length);
        const txHash = await investor1.registerAccount(investorRegistrationProof);
        console.log('   ✓ Account keys registered with tx hash:', txHash);
    } else {
        console.log('   Account identity DID for investor keys:', investor1AccountDid);
    }
    console.log('');

    console.log('Creating account keys for test investor 2...');
    const investor2Keys = testSeed.deriveAccountKeys(INVESTOR2);
    const investor2PublicKeys = investor2Keys.publicKeys();
    console.log('   Public keys JSON:');
    console.log('  ', investor2PublicKeys.toJson());
    console.log('');

    // Register the investor 2's account keys if not already registered
    const investor2AccountDid = await client.getAccountIdentity(investor2PublicKeys.accountPublicKey());
    if (investor2AccountDid === null) {
        console.log('   No account identity found for investor keys, registering account keys...');
        const investorRegistrationProof = investor2Keys.accountRegistrationProof(investor2_did);
        console.log('   Registration proof bytes length:', investorRegistrationProof.toBytes().length);
        const txHash = await investor2.registerAccount(investorRegistrationProof);
        console.log('   ✓ Account keys registered with tx hash:', txHash);
    } else {
        console.log('   Account identity DID for investor keys:', investor2AccountDid);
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
        const mediatorRegistrationProof = mediatorKeys.accountRegistrationProof(mediator_did);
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
        // The mediator affirms every leg of the asset's settlements; its encryption key is also
        // the asset's auditor key.
        const mediators = [mediatorPublicKeys];
        const auditors = [mediatorEncryptionPublicKey];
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

    // Register the issuer's account with the new asset.
    console.log('Registering issuer account with the new asset...');
    const assetRegistration = issuerKeys.accountAssetRegistration(assetId, issuer_did);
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
    const mintAmount = 1000n;
    try {
        const leaf = leafIndexOf(issuerAccountState);
        console.log('Get the path to the issuer account leaf: ', leaf);
        const issuerAccountLeafPath = await accountCurveTree.getLeafPathAndRoot(leaf);

        // The issuer's account balance before minting
        console.log('   Issuer Account Asset State before minting:', issuerAccountState.balance());

        // Generate minting proof
        console.log('Generating asset minting proof for issuer account...');
        const mintingProof = issuerAccountState.assetMintingProof(
            issuerKeys,
            issuerAccountLeafPath,
            issuer_did,
            mintAmount
        );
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

    // Register the investor 1 account with the new asset.
    console.log('Registering investor 1 account with the new asset...');
    const investorAssetRegistration = investor1Keys.accountAssetRegistration(assetId, investor1_did);
    var investorAccountState = investorAssetRegistration.accountAssetState();
    console.log('   Account asset registration proof bytes length:', investorAssetRegistration.proof().toBytes().length);
    try {
        const results = await investor1.registerAccountAsset(investorAssetRegistration.proof());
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

    // Register the investor 2 account with the new asset.
    console.log('Registering investor 2 account with the new asset...');
    const investor2AssetRegistration = investor2Keys.accountAssetRegistration(assetId, investor2_did);
    var investor2AccountState = investor2AssetRegistration.accountAssetState();
    console.log('   Account asset registration proof bytes length:', investor2AssetRegistration.proof().toBytes().length);
    try {
        const results = await investor2.registerAccountAsset(investor2AssetRegistration.proof());
        // a registration has no pending state: just record the leaf index
        const leaf = results.leafIndex();
        console.log('  Account leaf index from tx results:', leaf);
        investor2AccountState.setLeafIndex(leaf);
        console.log('   ✓ Investor 2 account registered with asset with tx hash:', results.blockHash());
        console.log('   Account Asset State:', investor2AccountState.toJson());
        console.log('');
    } catch (e) {
        console.error('   ✗ Error registering investor 2 account with asset:', e);
        process.exit(1);
    }

    // Get the asset curve tree.
    console.log('Getting asset curve tree...');
    const assetCurveTree = await client.getAssetCurveTree();
    console.log('   ✓ Retrieved asset curve tree');
    console.log('   Asset Curve Tree:', assetCurveTree);
    console.log('');

    // Get the asset state, then the asset path and the tree root, both at one block.
    const assetState = await client.getAssetState(assetId); // Using the Rust client here to create the `AssetState` object from on-chain data.
    // With Polkadot.js, build the `AssetState` from the chain's asset keys and frozen flag instead:
    // const assetKeys = await api.query.confidentialAssets.keys(assetId);
    // const frozen = await api.query.confidentialAssets.assetFrozen(assetId);
    // const assetState = new AssetState(assetId, assetKeys.unwrap().toU8a(), frozen.isSome);
    const assetLeafIndex = assetState.leafIndex();
    // With no block number, the path is read at the tree's last update; a settlement with several
    // assets passes one `getLastBlockNumber()` to each asset's `getLeafPathAndRoot` instead.
    const assetPath = await assetCurveTree.getLeafPathAndRoot(assetLeafIndex);

    // Build a settlement proof to transfer some asset from issuer to investor.
    console.log('Building settlement proof to transfer asset from issuer to investor...');

    // Create a settlement builder
    const settlementBuilder = new SettlementBuilder("Test memo", assetPath.rootBlock(), assetPath.root());

    // Add the asset path to the settlement builder
    settlementBuilder.addAssetPath(assetId, assetPath.path()); // If the same asset is used in multiple legs, only need to add the asset path once.

    // Add a leg to transfer 250 units from issuer to investor 1
    const transferAmount = 250n;
    const issuerLegBuilder = new LegBuilder(issuerPublicKeys, investor1PublicKeys, assetState, transferAmount);
    settlementBuilder.addLeg(issuerLegBuilder);

    // Add a leg to transfer 150 units from issuer to investor 2
    const transferAmount2 = 150n;
    const issuerLegBuilder2 = new LegBuilder(issuerPublicKeys, investor2PublicKeys, assetState, transferAmount2);
    settlementBuilder.addLeg(issuerLegBuilder2);

    // Build the settlement proof
    const settlementProof = settlementBuilder.build();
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
    try {
        const settlement_legs = await client.getSettlementLegs(settlementRef);
        console.log('   ✓ Retrieved settlement with', settlement_legs.legCount(), 'legs');

        // The sender and the receivers decrypt the legs with their account keys: each leg
        // decrypts only for its own parties.
        const parties = [
            { name: 'issuer', keys: issuerKeys },
            { name: 'investor 1', keys: investor1Keys },
            { name: 'investor 2', keys: investor2Keys },
        ];
        for (const { name, keys } of parties) {
            console.log(`   Trying to decrypt legs with ${name} keys...`);
            const legs = settlement_legs.tryDecrypt(keys);
            for (let i = 0; i < legs.legCount(); i++) {
                console.log(`   Leg ${i}:`);
                printLeg(legs.getLeg(i));
            }
        }

        // The mediator decrypts with its encryption key pair and passes its account public key
        // as `affirmationKey`, so each leg's role is `Mediator`, with `roleIndex` the index the
        // chain records its affirmation under. Without `affirmationKey` the role is `Auditor`.
        console.log('   Trying to decrypt legs with mediator keys...');
        const mediatorLegs = settlement_legs.tryDecryptAsMediatorOrAuditor(mediatorEncryptionKey, {
            affirmationKey: mediatorPublicKeys.accountPublicKey(),
            // The amount search is bounded by maxAmount: pass the smallest bound you know is safe
            // (here the minted supply, which no leg can exceed). A larger bound decrypts slower.
            maxAmount: mintAmount,
        });
        for (let i = 0; i < mediatorLegs.legCount(); i++) {
            console.log(`   Leg ${i}:`);
            printLeg(mediatorLegs.getLeg(i));
        }

        // The mediator affirms (accepts) every leg. A mediator proof updates no account state.
        for (let legId = 0; legId < settlement_legs.legCount(); legId++) {
            const encryptedLeg = settlement_legs.getLeg(legId);
            if (encryptedLeg === undefined) throw new Error(`The settlement has no leg ${legId}`);
            const proof = mediatorKeys.mediatorAffirmationProof({ settlementRef, legId }, encryptedLeg, true, { assetId });
            await mediator.mediatorAffirmation(proof);
            console.log(`   ✓ Mediator affirmed leg ${legId}`);
        }
        console.log('');
    } catch (e) {
        console.error('   ✗ Error decrypting or affirming the settlement legs:', e);
        process.exit(1);
    }

    // This example stops at the mediator's affirmations: the settlement stays pending until the
    // issuer affirms both legs as sender and each investor affirms its leg as receiver. Once it
    // executes, each party that affirmed the ordinary way finishes its side, as node-example.js
    // shows: each receiver claims (`receiverClaimProof`) and the sender updates its counter once
    // per leg (`senderCounterUpdateProof`). The chain finalizes the settlement, and prunes its
    // storage, only when every party has finished.
    console.log('=== Example Complete ===');
    process.exit(0);
}

main().catch((e) => {
    console.error('   ✗ Error:', e);
    process.exit(1);
});
