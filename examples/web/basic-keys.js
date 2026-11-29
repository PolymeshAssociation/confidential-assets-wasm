// The script of examples/basic-keys.html: BIP-39 key generation and an encrypted key backup in
// the browser, with the web build (`./build.sh` writes pkg-web/).
import init, {
    AccountPublicKeys,
    MasterSeed,
    decryptKeyFile,
    encryptKeyFile,
    generateMnemonic,
} from '../../pkg-web/polymesh_dart_wasm.js';

/** @typedef {import('../../pkg-web/polymesh_dart_wasm.js').AccountKeys} AccountKeys */

// Account 0 of the mnemonic, at path m/44'/595'/0'/0/0.
const ACCOUNT = 0;
const DERIVATION_PATH = MasterSeed.DART_KEY_PATH_TEMPLATE.replace('{account}', String(ACCOUNT));

/** @type {string | null} */
let currentMnemonic = null;
/** @type {AccountKeys | null} */
let currentKeys = null;
/** @type {Uint8Array | null} */
let exportedBytes = null;
/** @type {string | null} */
let keyFileJson = null;

/** @param {string} id */
function element(id) {
    const el = document.getElementById(id);
    if (el === null) throw new Error(`No element #${id}`);
    return el;
}

/** @param {string} id */
function button(id) {
    return /** @type {HTMLButtonElement} */ (element(id));
}

/**
 * @param {string} message
 * @param {string} [type]
 */
function updateStatus(message, type = '') {
    const statusEl = element('status');
    statusEl.textContent = message;
    statusEl.className = 'output ' + type;
}

/**
 * @param {string} id
 * @param {string} content
 */
function updateOutput(id, content) {
    element(id).textContent = content;
}

/** @param {unknown} error */
function describe(error) {
    // Library errors are DartWasmErrors: an Error with a stable `code`.
    const e = /** @type {{ code?: string, message?: string }} */ (error);
    return e.code ? `${e.code}: ${e.message}` : String(error);
}

/** Derives the account's keys from the mnemonic, then zeroes the seed. @param {string} mnemonic */
function deriveKeys(mnemonic) {
    const seed = MasterSeed.fromMnemonic(mnemonic);
    try {
        return seed.deriveAccountKeys(ACCOUNT);
    } finally {
        seed.clear();
    }
}

/** @returns {string} */
function password() {
    return /** @type {HTMLInputElement} */ (element('password')).value;
}

// Generate a random mnemonic: a new wallet, so every later step starts over.
button('generateSeed').addEventListener('click', () => {
    try {
        currentMnemonic = generateMnemonic();
        currentKeys?.clear();
        currentKeys = null;
        exportedBytes = null;
        keyFileJson = null;
        for (const id of ['recreateKeys', 'exportKeys', 'importKeys', 'backupKeys', 'restoreKeys']) {
            button(id).disabled = true;
        }
        for (const id of ['publicKeys', 'accountPubKey', 'encryptionPubKey', 'keyBytes', 'keyFile']) {
            updateOutput(id, '');
        }
        updateOutput('seed', currentMnemonic);
        updateStatus('✓ Random mnemonic generated! Write it down: it recovers the keys.', 'success');
        button('createKeys').disabled = false;
    } catch (error) {
        updateStatus('✗ Error generating mnemonic: ' + describe(error), 'error');
    }
});

// Derive the account keys from the mnemonic.
button('createKeys').addEventListener('click', () => {
    try {
        if (currentMnemonic === null) throw new Error('Generate a mnemonic first');
        currentKeys?.clear();
        currentKeys = deriveKeys(currentMnemonic);
        const publicKeys = currentKeys.publicKeys();

        updateOutput('publicKeys', publicKeys.toJson());
        updateOutput('accountPubKey', publicKeys.accountPublicKey().toJson());
        updateOutput('encryptionPubKey', publicKeys.encryptionPublicKey().toJson());

        updateStatus('✓ Account keys created!', 'success');
        for (const id of ['recreateKeys', 'exportKeys', 'backupKeys']) {
            button(id).disabled = false;
        }
    } catch (error) {
        updateStatus('✗ Error creating keys: ' + describe(error), 'error');
    }
});

// Recreate the keys from the mnemonic, which is what a wallet's recovery phrase does.
button('recreateKeys').addEventListener('click', () => {
    try {
        if (currentMnemonic === null || currentKeys === null) throw new Error('Create the keys first');
        const recreatedKeys = deriveKeys(currentMnemonic);
        const matches = recreatedKeys.publicKeys().toJson() === currentKeys.publicKeys().toJson();
        recreatedKeys.clear();
        if (matches) {
            updateStatus('✓ Keys recreated from the mnemonic! They match the original keys.', 'success');
        } else {
            updateStatus('✗ Warning: Recreated keys do not match original keys!', 'error');
        }
    } catch (error) {
        updateStatus('✗ Error recreating keys: ' + describe(error), 'error');
    }
});

// Export the public keys, which are safe to share.
button('exportKeys').addEventListener('click', () => {
    try {
        if (currentKeys === null) throw new Error('Create the keys first');
        const publicKeys = currentKeys.publicKeys();
        exportedBytes = publicKeys.toBytes();
        // toHex() is `0x` + lowercase hex of toBytes().
        updateOutput('keyBytes', publicKeys.toHex() + '\n\nLength: ' + exportedBytes.length + ' bytes');
        updateStatus('✓ Public keys exported as bytes!', 'success');
        button('importKeys').disabled = false;
    } catch (error) {
        updateStatus('✗ Error exporting keys: ' + describe(error), 'error');
    }
});

// Re-import the public keys from their bytes.
button('importKeys').addEventListener('click', () => {
    try {
        if (currentKeys === null || exportedBytes === null) throw new Error('Export the keys first');
        const reimportedPublicKeys = AccountPublicKeys.fromBytes(exportedBytes);
        if (reimportedPublicKeys.toJson() === currentKeys.publicKeys().toJson()) {
            updateStatus('✓ Public keys successfully re-imported and verified! They match the original keys.', 'success');
        } else {
            updateStatus('✗ Warning: Re-imported public keys do not match original keys!', 'error');
        }
    } catch (error) {
        updateStatus('✗ Error importing public keys: ' + describe(error), 'error');
    }
});

// Back the keys up as a password-encrypted DART key file (docs/KEY_FILE_FORMAT.md). This file,
// not the mnemonic or the secret keys, is what an app stores or lets the user download.
button('backupKeys').addEventListener('click', () => {
    try {
        if (currentKeys === null) throw new Error('Create the keys first');
        // About a second and 128 MiB of memory (scrypt): run it in a Web Worker in a real app.
        keyFileJson = encryptKeyFile(currentKeys, password(), 'Account 0', DERIVATION_PATH);
        updateOutput('keyFile', keyFileJson);
        updateStatus('✓ Keys backed up as an encrypted key file!', 'success');
        button('restoreKeys').disabled = false;
    } catch (error) {
        // An empty password throws InvalidInput.
        updateStatus('✗ Error backing up keys: ' + describe(error), 'error');
    }
});

// Restore the keys from the backup with the password.
button('restoreKeys').addEventListener('click', () => {
    try {
        if (currentKeys === null || keyFileJson === null) throw new Error('Back up the keys first');
        const keyFile = decryptKeyFile(keyFileJson, password());
        const restoredKeys = keyFile.accountKeys();
        const label = `"${keyFile.name()}" (${keyFile.derivationPath()})`;
        // The decrypted file holds a copy of the keys and has no clear(): free() drops it, and
        // the keys are zeroed when dropped.
        keyFile.free();
        const matches = restoredKeys.publicKeys().toJson() === currentKeys.publicKeys().toJson();
        restoredKeys.clear();
        if (matches) {
            updateStatus(`✓ Keys restored from ${label}. They match the original keys.`, 'success');
        } else {
            updateStatus('✗ Warning: Restored keys do not match original keys!', 'error');
        }
    } catch (error) {
        // A wrong password throws InvalidPassword.
        updateStatus('✗ Error restoring keys: ' + describe(error), 'error');
    }
});

// Initialize the WASM module, then enable the first step.
try {
    await init();
    updateStatus('✓ WASM module initialized successfully!', 'success');
    button('generateSeed').disabled = false;
} catch (error) {
    updateStatus('✗ Failed to initialize WASM: ' + describe(error), 'error');
}
