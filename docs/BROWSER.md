# Browser applications

This guide is for a web application that uses `@polymesh/dart-wasm`. Loading the module and
configuring a bundler are in the README ([Loading the module](../README.md#loading-the-module),
[Bundlers](../README.md#bundlers)); freeing objects and zeroing secrets are in
[Memory](../README.md#memory-free-and-clear).

## Keys and proofs in a Web Worker

Many proofs, and key files, are slow. In Node.js on a laptop, registering an account for an asset
takes about a second, and encrypting or opening a key file takes the scrypt time given in
[Backing up keys](../README.md#backing-up-keys); a phone is slower. On the main thread that
freezes the page. Run them in a Web Worker.

Keep the keys in the worker. The page sends the encrypted key file and its password once, the
worker decrypts the file and holds the `AccountKeys`, and after that the messages carry only
public inputs (a DID, an asset ID, a leg) and the proofs that come back. Never send the mnemonic
or `toSecretKeyHex()` through `postMessage`.

```javascript
// dart-worker.js: holds the account's keys. Messages carry only public inputs and proofs.
import init, { decryptKeyFile } from '@polymesh/dart-wasm/web';

const ready = init();
let keys = null;
const states = new Map(); // assetId -> AccountAssetState

const ops = {
  // Once per session: the encrypted key file (safe to store) and its password.
  unlock({ keyFile, password }) {
    const file = decryptKeyFile(keyFile, password); // slow: scrypt
    ops.lock(); // drop the previous account's keys and states
    keys = file.accountKeys();
    file.free();
    const publicKeys = keys.publicKeys();
    const shown = publicKeys.toJs(); // { accountPublicKey, encryptionPublicKey }, hex
    publicKeys.free();
    return shown;
  },
  // Registers the account for an asset: about a second. Returns the extrinsic's argument.
  accountAssetRegistration({ assetId, did }) {
    if (!keys) throw Object.assign(new Error('locked'), { code: 'Locked' });
    const registration = keys.accountAssetRegistration(assetId, did);
    const proof = registration.batchedProof();
    const proofHex = proof.toHex();
    states.get(assetId)?.free();
    states.set(assetId, registration.accountAssetState());
    proof.free();
    registration.free();
    return proofHex;
  },
  // The registration is in a block: its AccountStateUpdated event gives the leaf index.
  registered({ assetId, leafIndex }) {
    const state = states.get(assetId);
    if (!state) {
      throw Object.assign(new Error(`no registration for asset ${assetId}`), { code: 'NoState' });
    }
    state.setLeafIndex(leafIndex); // a bigint: structured cloning keeps it
    return state.toBytes(); // for the page to persist
  },
  lock() {
    keys?.clear();
    keys = null;
    for (const state of states.values()) state.free();
    states.clear();
  },
};

self.onmessage = async ({ data: { id, op, args } }) => {
  try {
    await ready;
    self.postMessage({ id, result: ops[op](args) });
  } catch (e) {
    // Structured cloning drops an Error's `code`: send it as data.
    self.postMessage({ id, error: { code: e.code, message: e.message } });
  }
};
```

```javascript
// main.js
const worker = new Worker(new URL('./dart-worker.js', import.meta.url), { type: 'module' });
const pending = new Map();
let nextId = 0;

worker.onmessage = ({ data: { id, result, error } }) => {
  const { resolve, reject } = pending.get(id);
  pending.delete(id);
  if (error) reject(Object.assign(new Error(error.message), { code: error.code }));
  else resolve(result);
};

function call(op, args) {
  return new Promise((resolve, reject) => {
    const id = nextId++;
    pending.set(id, { resolve, reject });
    worker.postMessage({ id, op, args });
  });
}

// keyFile: the JSON from encryptKeyFile, from wherever the app stores it
const { accountPublicKey } = await call('unlock', { keyFile, password });
const proofHex = await call('accountAssetRegistration', { assetId, did });
// ... submit proofHex with the chain client (registerAccountAssets), read the leaf index ...
const stateBytes = await call('registered', { assetId, leafIndex });
// ... persist stateBytes ...
await call('lock'); // on sign-out: the worker zeroes the keys
```

Each request has an `id`, so several can be in flight and each answer reaches its caller. Errors
keep their `code` (`InvalidPassword` for a wrong password), so the page matches on `code` as in
[Errors](../README.md#errors). `Locked` and `NoState` are the worker's own codes, not the library's.

The worker uses the web build (`@polymesh/dart-wasm/web`), which loads its `.wasm` file from
`new URL(..., import.meta.url)`, so it needs no bundler plugin. Vite bundles the worker and the
`.wasm` file from the `new Worker(new URL(...))` call. Without a bundler, serve the package's
`web/` directory and map `@polymesh/dart-wasm/web` to its `polymesh_dart_wasm.js` with an import
map, or import that file by its path.

Add an operation for each proof the app builds. A proof that spends an account state also needs
the state: keep the `AccountAssetState` objects in the worker, as `registered` does (load saved
ones once with `AccountAssetState.fromBytes`), send the curve tree path and the leg in, and the
proof out. When the transaction's outcome is known, send an operation that commits or discards
the pending state ([Pending state](../README.md#pending-state-commit-or-discard)) and returns the
state's `toBytes()` for the page to persist.

## Loading the module only when it's needed

The `.wasm` file is large (its size is in [Chain clients](../README.md#chain-clients)). If only
some pages use the library, import it dynamically so the rest of the app doesn't wait for it:

```javascript
button.onclick = async () => {
  const { MasterSeed, generateMnemonic } = await import('@polymesh/dart-wasm');
  // ...
};
```

A worker that imports the library loads it only when the page creates the worker. Serve `.wasm`
files with `Content-Type: application/wasm` and gzip or brotli compression.
