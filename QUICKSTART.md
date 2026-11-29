# Quick Start Guide - Polymesh DART WASM

Get up and running with Polymesh DART WASM bindings in minutes!

## Important: Chain Integration is Optional

This library generates zero-knowledge proofs for confidential transactions. You have flexibility in how you submit these proofs to the blockchain:

- **With Polkadot.js (Recommended)**: Lightweight, flexible, minimal dependencies
- **With PolymeshClient** (Testing/Development only): Requires `./build_with_rust_client.sh` script
- **Your own chain client**: Use any solution that works for you

The core WASM APIs (proof generation, key management) work independently and don't require PolymeshClient.

This release targets DART v1 and a chain running the DART v1 confidential-assets pallet. If you are upgrading from the DART v0.1 release, read [MIGRATION.md](MIGRATION.md).

## Installation

### For NPM/Yarn users

```bash
npm install @polymesh/dart-wasm
```

This installs the default build with core proof generation APIs.

### For local development with PolymeshClient (optional)

If you want to use `PolymeshClient` and `PolymeshSigner` for testing:

```bash
cd polymesh-dart-wasm
./build_with_rust_client.sh
```

`FEATURES=dev-helpers ./build_with_rust_client.sh` adds the development-chain helpers (`onboardSigner`, `onboardConfidentialRoles`). The examples in `examples/` load a Node.js build with them from `pkg-node-client/`: `npm run build:node:client`.

### Standard local development build

```bash
cd polymesh-dart-wasm
./build.sh
```

## Your First DART Application

### Browser (Vanilla JavaScript)

Create an HTML file:

```html
<!DOCTYPE html>
<html>
<head>
    <title>My First DART App</title>
</head>
<body>
    <h1>Polymesh DART Demo</h1>
    <button id="createKeys">Create Keys</button>
    <pre id="output"></pre>

    <script type="module">
        import init, { MasterSeed, generateMnemonic }
            from './pkg-web/polymesh_dart_wasm.js';

        // Initialize WASM
        await init();

        document.getElementById('createKeys').onclick = () => {
            // Generate a mnemonic and derive account 0's keys
            const mnemonic = generateMnemonic();
            const keys = MasterSeed.fromMnemonic(mnemonic).deriveAccountKeys(0);
            const pubKeys = keys.publicKeys();

            // Display results
            document.getElementById('output').textContent =
                'Mnemonic: ' + mnemonic + '\n\n' +
                'Public Keys:\n' + JSON.stringify({
                  accountKey: pubKeys.accountPublicKey().toJson(),
                  encryptionKey: pubKeys.encryptionPublicKey().toJson()
                }, null, 2);
        };
    </script>
</body>
</html>
```

Serve with a local server:
```bash
python3 -m http.server 8000
# Visit http://localhost:8000
```

### Node.js

Create `app.js`:

```javascript
const { MasterSeed, generateMnemonic } =
    require('./pkg-node/polymesh_dart_wasm.js');

// Generate a mnemonic and derive account 0's keys
const mnemonic = generateMnemonic();
console.log('Mnemonic:', mnemonic);

const keys = MasterSeed.fromMnemonic(mnemonic).deriveAccountKeys(0);
const pubKeys = keys.publicKeys();

console.log('Account public key:', pubKeys.accountPublicKey().toJson());
console.log('Encryption public key:', pubKeys.encryptionPublicKey().toJson());
```

Run it:
```bash
node app.js
```

### TypeScript (Node.js)

Create `app.ts`. The Node.js build loads the WASM module on import, so there is no `init()` to await (only the web build, used in the browser example above, has the default-export loader):

```typescript
import { AccountKeys, AccountPublicKeys, MasterSeed, generateMnemonic } from '@polymesh/dart-wasm';

function main(): void {
    // Generate keys
    const mnemonic: string = generateMnemonic();
    const seed: MasterSeed = MasterSeed.fromMnemonic(mnemonic);
    const keys: AccountKeys = seed.deriveAccountKeys(0);
    seed.clear();
    const pubKeys: AccountPublicKeys = keys.publicKeys();

    console.log('Mnemonic:', mnemonic);
    console.log('Account key:', pubKeys.accountPublicKey().toJson());
    console.log('Encryption key:', pubKeys.encryptionPublicKey().toJson());
}

main();
```

Compile and run. The `.d.ts` uses `Symbol.dispose`, so the compiler needs the `esnext` library (or `esnext.disposable`), or `@types/node`, which also declares it; here `dom` supplies `console` without `@types/node`:
```bash
tsc --module commonjs --target es2022 --lib esnext,dom app.ts
node app.js
```

The same program is `examples/node-example-typescript.ts` (importing the local `pkg-node/` build), which `npm run examples:check` type-checks. In a browser bundle with the web build, import from `@polymesh/dart-wasm/web`, add `import init from '@polymesh/dart-wasm/web'` and `await init()` before the first call.

## Common Use Cases

### 1. Create and Store Account Keys

```javascript
import { MasterSeed, generateMnemonic } from '@polymesh/dart-wasm';

// Generate a mnemonic. The user writes it down: it recovers every account's keys.
const mnemonic = generateMnemonic();
const keys = MasterSeed.fromMnemonic(mnemonic).deriveAccountKeys(0);

// Later: Recreate the same keys from the mnemonic
const restoredKeys = MasterSeed.fromMnemonic(mnemonic).deriveAccountKeys(0);
```

### 2. Share Public Keys

```javascript
// Get public keys to share
const pubKeys = keys.publicKeys();
const accountPubKey = pubKeys.accountPublicKey();
const encryptionPubKey = pubKeys.encryptionPublicKey();

// Export as JSON for display
console.log('Share these public keys:');
console.log({
  account: accountPubKey.toJson(),
  encryption: encryptionPubKey.toJson()
});
```

### 3. Register Account on-Chain (Proof Generation)

```javascript
import { MasterSeed } from '@polymesh/dart-wasm';

// Your keys and DID
const keys = MasterSeed.fromMnemonic(mnemonic).deriveAccountKeys(0);
const myDid = '0x1234...'; // Your identity

// Generate registration proof (without submitting to chain)
const proof = keys.registerAccountProof(myDid);
const proofBytes = proof.toBytes();
const proofHex = proof.toHex();

console.log('Generated proof - ready to submit to chain');
// Now use your chain client (Polkadot.js, PolymeshClient, etc.)
// to submit this proof
```

### 4. Work with Asset States

An `AssetState` holds the asset's encryption keys (`encKeys`, one per auditor and mediator) and its mediators' account public keys (`mediators`). It matches the chain's `confidentialAssets.keys(assetId)` storage value.

```javascript
import { AssetState } from '@polymesh/dart-wasm';

// Option A: From a Polkadot.js chain query (SCALE bytes)
const assetId = 42;
const assetKeys = await api.query.confidentialAssets.keys(assetId);
const frozen = await api.query.confidentialAssets.assetFrozen(assetId);
const assetState = new AssetState(assetId, assetKeys.unwrap().toU8a(), frozen.isSome);

// Option B: From hex strings
const assetStateFromHex = new AssetState(assetId, {
  encKeys: ['0x5678...', '0xabcd...'], // auditor and mediator encryption public keys
  mediators: ['0x1234...'],            // mediator account public keys
});

console.log('Asset ID:', assetState.assetId());
console.log('Mediators:', assetState.mediatorCount());
console.log('Encryption keys:', assetState.auditorCount());

// Without a third argument the constructor sets frozen = false. Pass the chain's frozen
// status as a boolean (`frozen.isSome` above), never the Codec itself, which throws
// InvalidInput; or use PolymeshClient.getAssetState.
console.log('Frozen:', assetState.isFrozen());

// Export asset state
const assetBytes = assetState.toBytes();
```

### 5. Deterministic Key Generation

```javascript
import { MasterSeed } from '@polymesh/dart-wasm';

// The same mnemonic and account always produce the same keys
const keys1 = MasterSeed.fromMnemonic(mnemonic).deriveAccountKeys(0);
const keys2 = MasterSeed.fromMnemonic(mnemonic).deriveAccountKeys(0);

// These will be identical
console.assert(
  keys1.publicKeys().accountPublicKey().toJson() ===
  keys2.publicKeys().accountPublicKey().toJson()
);

// Several accounts from one mnemonic, at path m/44'/595'/{account}'/0/0
const masterSeed = MasterSeed.fromMnemonic(mnemonic);
const account0 = masterSeed.deriveAccountKeys(0);
const account1 = masterSeed.deriveAccountKeys(1);
```

### 6. Decrypt a Settlement Leg as an Auditor or Mediator

```javascript
import { SettlementLegsEncrypted } from '@polymesh/dart-wasm';

const legs = SettlementLegsEncrypted.fromBytes(encryptedLegBytes);

// Auditor: the encryption key pair is enough. The role is always `Auditor`.
const auditorView = legs.tryDecryptAsMediatorOrAuditor(auditorKeys.encryptionKeyPair());

// Mediator: also pass the account public key, or the role comes back as `Auditor`.
const mediatorView = legs.tryDecryptAsMediatorOrAuditor(mediatorKeys.encryptionKeyPair(), {
  affirmationKey: mediatorKeys.publicKeys().accountPublicKey(),
});

for (let i = 0; i < mediatorView.legCount(); i++) {
  const leg = mediatorView.getLeg(i); // undefined if this key can't decrypt leg i
  if (leg) {
    // 'Mediator', with roleIndex the index the chain records its affirmation under
    console.log(i, leg.role, leg.roleIndex, leg.amount); // amount is a bigint
  }
}
```

### 7. Back Up Keys

Store a password-encrypted key file, not the mnemonic or the secret keys:

```javascript
import { encryptKeyFile, decryptKeyFile } from '@polymesh/dart-wasm';

const json = encryptKeyFile(keys, password, 'My account', "m/44'/595'/0'/0/0"); // ~1 s, 128 MiB
const restored = decryptKeyFile(json, password).accountKeys(); // InvalidPassword if wrong
```

See [Backing up keys](README.md#backing-up-keys).

### 8. Amounts Are BigInts

```javascript
const balance = accountState.balance(); // always a bigint
const amount = 250n;                    // pass amounts as bigints (or safe-integer numbers)
if (balance >= amount) { /* ... */ }
accountState.setLeafIndex(BigInt(leafIndexFromIndexer)); // leaf indices are bigints too
```

## Next Steps

1. **Read the Full Documentation**: See [README.md](README.md) for complete API reference
2. **Explore Examples**: Check the `examples/` directory for more complex scenarios
3. **Development Guide**: Read [DEVELOPMENT.md](DEVELOPMENT.md) for integration patterns
4. **Upgrading from DART v0.1**: Read [MIGRATION.md](MIGRATION.md)
5. **Learn DART**: Review the [P-DART paper](https://assets.polymesh.network/P-DART-v1.pdf) for protocol details
6. **Chain Integration**: 
   - See [README.md - Using with Polkadot.js](README.md#using-with-polkadotjs-without-polymeshclient) for examples
   - See [DEVELOPMENT.md](DEVELOPMENT.md) for PolymeshClient integration (optional)

## Troubleshooting

### Issue: "Cannot find module '@polymesh/dart-wasm'"

Make sure you've built the package or installed it via npm:
```bash
cd polymesh-dart-wasm
./build.sh
```

### Issue: "WASM module not initialized"

In the browser (the `pkg-web` build), call the default export `init()` before using other functions. The Node.js and bundler builds load the module on import and need no call:
```javascript
await init(); // Important!
const keys = MasterSeed.fromMnemonic(mnemonic).deriveAccountKeys(0); // Now this works
```

### Issue: Bundler errors with WASM

Update your bundler config to support WASM modules. See [DEVELOPMENT.md](DEVELOPMENT.md) for specific bundler configurations.

### Issue: "Proof generation" or "Proof verification" errors

Ensure your input data is valid:
- DIDs should be 32 bytes (64 hex characters)
- Asset IDs should be valid numbers
- Keys should come from the same mnemonic
- `AssetState` keys should come from the chain's `confidentialAssets.keys(assetId)`
- Proofs and encrypted legs from the DART v0.1 release do not verify on a DART v1 chain. Regenerate them

### Issue: `TypeError: Cannot convert 5 to a BigInt`

A 64-bit value (a leaf index, a `bigint` parameter) was passed as a `number`. Pass a `bigint`: `5n` or `BigInt(value)`. Errors like this one, without a `code`, come from the wasm-bindgen glue and are programming errors; the library's own errors have a stable `code` (see [Errors](README.md#errors)).

### Issue: "Invalid mnemonic"

`MasterSeed.fromMnemonic(phrase)` requires a valid BIP-39 mnemonic from the English wordlist: 12, 15, 18, 21 or 24 words with a correct checksum; otherwise it throws an `InvalidInput` error (`Invalid mnemonic: ...`). Generate one with `generateMnemonic()`.

### Issue: `MissingRequiredClaim` when creating an asset

The chain requires the asset creator, auditors and mediators to hold DART role claims from a trusted claim issuer. See [Role Claims](README.md#role-claims). On a development chain, call `client.onboardConfidentialRoles(signer, ["AssetCreator"])` for the issuer and `client.onboardConfidentialRoles(signer, ["Auditor", "Mediator"])` for auditors and mediators; `onboardConfidentialRoles` exists only in a build with the `dev-helpers` feature (`FEATURES=dev-helpers ./build_with_rust_client.sh`). On other chains the trusted issuer calls `trustedIssuer.addConfidentialRoleClaims(did, roles)` for each identity.

## Getting Help

- **Issues**: [GitHub Issues](https://github.com/PolymeshAssociation/confidential-assets-wasm/issues)
- **Discussions**: [GitHub Discussions](https://github.com/PolymeshAssociation/confidential-assets-wasm/discussions)
- **Documentation**: [Full API Docs](README.md)

## PolymeshClient vs. Polkadot.js

**Use Polkadot.js if you:**
- Are building production applications
- Want minimal dependencies
- Are already using Polkadot.js in your project
- Want maximum flexibility with chain interactions
- Want the smallest bundle size (recommended)

**Use PolymeshClient if you:**
- Are testing or developing proof generation
- Want convenience Polymesh-specific operations
- Are building desktop or Node.js applications (not browser)
- Don't mind the extra build step (`./build_with_rust_client.sh`)
- Don't mind the larger bundle size

**To use PolymeshClient**, you must build with:
```bash
./build_with_rust_client.sh
```

This is NOT the default build. The default `./build.sh` creates a minimal bundle with just proof generation APIs.

Both approaches work equally well with the core WASM proof generation!

Happy building! 🚀
