// Node.js example for Polymesh DART WASM key management. It needs no chain.
// Build the Node.js package with `./build.sh` (or `wasm-pack build --target nodejs --out-dir pkg-node`),
// then run: node examples/node-example-keys.js

const {
    AccountKeys,
    MasterSeed,
    generateMnemonic,
    encryptKeyFile,
    decryptKeyFile,
    AssetState,
} = require('../pkg-node/polymesh_dart_wasm.js');

console.log('=== Polymesh DART WASM Node.js Example ===\n');

// 1. Generate a random mnemonic
console.log('1. Generating random mnemonic...');
const mnemonic = generateMnemonic();
console.log('   Mnemonic:', mnemonic);
console.log('');

// 2. Derive account keys from the mnemonic
console.log('2. Deriving account 0 keys from the mnemonic...');
const masterSeed = MasterSeed.fromMnemonic(mnemonic);
const accountKeys = masterSeed.deriveAccountKeys(0);
console.log('   ✓ Account keys created');
console.log('');

// 3. Get public keys
console.log('3. Extracting public keys...');
const publicKeys = accountKeys.publicKeys();
console.log('   Public keys JSON:');
console.log('  ', publicKeys.toJson());
console.log('');

// 4. Get individual key components
console.log('4. Getting individual key components...');
const accountPubKey = publicKeys.accountPublicKey();
const encryptionPubKey = publicKeys.encryptionPublicKey();
console.log('   Account public key:', accountPubKey.toHex());
console.log('   Encryption public key:', encryptionPubKey.toHex());
console.log('');

// 5. Export and import keys
console.log('5. Recreating keys from the mnemonic...');
const recreatedKeys = MasterSeed.fromMnemonic(mnemonic).deriveAccountKeys(0);
const recreatedPublicKeys = recreatedKeys.publicKeys();
console.log('   Recreated public keys:', recreatedPublicKeys.toJson());

// Verify they match
if (publicKeys.toJson() === recreatedPublicKeys.toJson()) {
    console.log('   ✓ Keys match after recreating from the mnemonic!');
} else {
    console.log('   ✗ Error: Keys do not match!');
}
console.log('');

// 6. Back up the account's keys as a password-encrypted key file (docs/KEY_FILE_FORMAT.md).
// Persist this file (a download, a database, browser storage), never the mnemonic or the
// secret keys in the clear. `encryptKeyFile` takes about a second and 128 MiB (scrypt).
console.log('6. Backing up the keys as an encrypted key file...');
const password = 'correct horse battery staple'; // ask the user for it
const keyFileJson = encryptKeyFile(accountKeys, password, 'Account 0', MasterSeed.DART_KEY_PATH_TEMPLATE.replace('{account}', '0'));
const keyFile = decryptKeyFile(keyFileJson, password);
console.log('   Key file name:', keyFile.name(), 'path:', keyFile.derivationPath());
console.log('   Restored public keys:', keyFile.accountKeys().publicKeys().toJson());
try {
    decryptKeyFile(keyFileJson, 'wrong password');
} catch (error) {
    // Every library error is a DartWasmError with a stable `code`.
    console.log('   Wrong password rejected with code:', /** @type {any} */ (error).code); // InvalidPassword
}
// `toSecretKeyHex()` is the raw private key: treat it like the mnemonic.
const restoredKeys = AccountKeys.fromSecretKeyHex(accountKeys.toSecretKeyHex());
console.log('   Restored from toSecretKeyHex():', restoredKeys.publicKeys().toJson() === publicKeys.toJson());
console.log('');

// 7. Create an asset state
console.log('7. Creating an asset state...');
const assetId = 0;
const auditorPublicKeys = masterSeed.deriveAccountKeys(1).publicKeys();
const mediatorPublicKeys = masterSeed.deriveAccountKeys(2).publicKeys();
// Same shape as the chain's `confidentialAssets.keys(assetId)` value.
const assetKeys = {
    encKeys: [
        auditorPublicKeys.encryptionPublicKey().toHex(),
        mediatorPublicKeys.encryptionPublicKey().toHex(),
    ],
    mediators: [mediatorPublicKeys.accountPublicKey().toHex()],
};

try {
    const assetState = new AssetState(assetId, assetKeys);
    console.log('   ✓ Asset state created');
    console.log('   Asset ID:', assetState.assetId());
    console.log('   Mediators:', assetState.mediatorCount());
    console.log('   Encryption keys:', assetState.encryptionKeyCount());
    console.log('   Frozen:', assetState.isFrozen());

    const assetBytes = assetState.toBytes();
    console.log('   Asset state bytes length:', assetBytes.length);
} catch (error) {
    console.log('   ✗ Error creating asset state:', error);
}
console.log('');

// Generate account registration proof.
console.log('8. Generating account registration proof...');
const did = new Uint8Array(32);
const registrationProof = accountKeys.accountRegistrationProof(did);

console.log('   Registration proof bytes length:', registrationProof.toBytes().length);

// Generate account asset registration.
console.log('9. Generating account asset registration...');
const assetRegistration = accountKeys.accountAssetRegistration(assetId, did);

console.log('   Account asset registration proof bytes length:', assetRegistration.proof().toBytes().length);

// Zero the seed once no more accounts are derived from it.
masterSeed.clear();

