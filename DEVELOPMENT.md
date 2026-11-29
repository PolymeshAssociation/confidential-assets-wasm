# Polymesh DART WASM Development Guide

This guide provides detailed information for developers working with the Polymesh DART WASM bindings.

## Table of Contents

1. [Architecture Overview](#architecture-overview)
2. [Key Concepts](#key-concepts)
3. [Building the WASM Package](#building-the-wasm-package)
4. [Integration Guide](#integration-guide)
5. [API Reference](#api-reference)
6. [Performance Considerations](#performance-considerations)
7. [Troubleshooting](#troubleshooting)

## Architecture Overview

The `polymesh-dart-wasm` package provides WebAssembly bindings for the Polymesh DART protocol. It wraps the core Rust implementation with JavaScript/TypeScript-friendly APIs using `wasm-bindgen`.

### Key Components

```
polymesh-dart-wasm/
├── src/
│   ├── lib.rs             # Entry point, init(), version(), module exports
│   ├── error.rs           # DartWasmError and its stable error codes (error_codes!: one line per code)
│   ├── string_enum.rs     # string_enum!: an enum, its names and its TypeScript union from one declaration
│   ├── keys.rs            # MasterSeed, AccountKeys, public keys, mediator affirmation proofs
│   ├── key_file.rs        # Encrypted key files (encryptKeyFile, decryptKeyFile)
│   ├── account.rs         # AccountAssetState and the proofs that update it
│   ├── asset.rs           # AssetState
│   ├── settlement.rs      # SettlementBuilder, LegBuilder, encrypted and decrypted legs
│   ├── settlement/leg.rs  # Leg checks shared by the leg proofs
│   ├── curve_tree.rs      # Curve tree paths, roots and the leaf path builders
│   ├── proof_accessors.rs # nullifier(), updatedCommitment(), legRef(), ... on state proofs
│   ├── convert.rs         # Conversion of JavaScript arguments (BalanceLike, BytesLike, keys)
│   ├── ts_types.rs        # TypeScript types added to the generated .d.ts
│   ├── core/              # Pure Rust helpers: codecs, strict parsing, decryption, state format
│   ├── recovery/          # Account state recovery (derive, upcoming nullifiers, replay)
│   ├── client.rs          # Optional PolymeshClient (polymesh-client feature)
│   ├── client/            # PolymeshSigner and the client's curve trees
│   ├── polymesh_api.rs    # The chain API, generated from metadata/polymesh-v8.2.1.v14.scale
│   └── test_support/      # Native test ledger and fixture generation
├── examples/              # Browser and Node.js examples, checked by `npm run examples:check`
├── tests/                 # wasm-bindgen tests, fixtures and shared test vectors
├── docs/                  # Key file format, state recovery walkthrough
├── scripts/               # Binding coverage, type and example checks, metadata tool
├── metadata/              # Checked-in Polymesh v8.2.1 runtime metadata
├── Cargo.toml             # Rust dependencies and features
├── package.json           # npm scripts
└── build.sh               # Build script for all targets
```

### Data Flow

1. **Key Derivation**: BIP-39 mnemonic → `MasterSeed` → `m/44'/595'/{account}'/0/0` → `AccountKeys`
2. **Proof Generation**: Keys + state + curve tree path → WASM → zero-knowledge proof → serialized proof (`toBytes()` / `toHex()`), which the chain verifies
3. **State Update**: the proof leaves a pending `AccountAssetState`; the host commits it at the leaf the transaction inserted, or discards it (see [Pending state](README.md#pending-state-commit-or-discard))

## Key Concepts

### Chain Integration is Optional

This library is designed to work with **any** chain client:

- **Polkadot.js** (Recommended): Lightweight, flexible, industry standard
- **PolymeshClient** (Optional): Convenience wrappers for Polymesh-specific operations (requires separate build)
- **Your custom client**: Use any solution that fits your architecture

The core proof generation and account/asset management APIs work independently.

### PolymeshClient Feature (Optional)

The `PolymeshClient` and signers are NOT included by default. They are provided as an optional feature for testing and development purposes.

**Default build** (use this for production):
```bash
./build.sh
```
This creates minimal, optimized WASM bindings with only proof generation APIs.

**Build with PolymeshClient** (for testing/development with Polymesh-specific convenience methods):
```bash
./build_with_rust_client.sh
```
This includes `PolymeshClient`, `PolymeshSigner`, and related APIs. `FEATURES=dev-helpers ./build_with_rust_client.sh` also includes the development-chain helpers `PolymeshClient.onboardSigner` and `onboardConfidentialRoles` (the `dev-helpers` feature), which Alice signs.

The feature flag in `Cargo.toml`:
```toml
[features]
default = ["decode_checks", "console_error_panic_hook"]  # no PolymeshClient by default
polymesh-client = ["serde", "polymesh-api-client", "polymesh-api-codegen-macro", ...]
dev-helpers = ["polymesh-client"]  # onboardSigner, onboardConfidentialRoles
```

**Key differences:**

| Feature | Default Build | With `build_with_rust_client.sh` |
|---------|---------------|----------------------------------|
| AccountKeys, AssetState, proofs | ✓ | ✓ |
| PolymeshClient | ✗ | ✓ |
| PolymeshSigner | ✗ | ✓ |
| WASM size (uncompressed / gzip) | ~2.2 MB / ~0.8 MB | ~4.4 MB / ~1.7 MB |
| Use case | Production | Testing/Development |
| Dependencies | Minimal | Polymesh chain types |

You only need PolymeshClient if you want to use the convenience wrapper for Polymesh operations. For most use cases with Polkadot.js, use the default build.

## Building the WASM Package

### Prerequisites

Install the required tools:

```bash
# Install rustup. The toolchain pinned in rust-toolchain.toml (nightly-2026-09-01, with the
# wasm32-unknown-unknown target and clippy) is installed on the first cargo command here.
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
rustup toolchain install   # optional: install the pinned toolchain now

# Install wasm-pack, the version CI uses
cargo install wasm-pack --version 0.15.1 --locked
```

CI also uses Node.js 22.

See [Testing](README.md#testing) in the README for running the browser tests and the examples against a local chain.

The wasm tests read fixtures from `tests/fixtures/` (paths, proofs and states that need a ledger to build). To regenerate them after a format change, run the ignored native test `cargo test --lib dump_fixtures -- --ignored` (`src/test_support/fixtures.rs`), then commit `tests/fixtures/`.

### Build Commands

#### Build for all targets (recommended)

```bash
./build.sh            # or ./build.sh --locked, as CI and the release build
```

Arguments are passed on to cargo, after wasm-pack's `--`: `./build.sh --locked` fails rather than
update `Cargo.lock`. This creates three output directories:
- `pkg/` - For bundlers (webpack, rollup, parcel, etc.)
- `pkg-web/` - For direct browser use with ES modules
- `pkg-node/` - For Node.js applications

#### Build the npm package

The published package, `@polymesh/dart-wasm`, is one `dist/` directory that holds all three
builds. The root `package.json` is private: only `dist/` is ever packed or published.

```bash
npm run package      # ./build.sh --locked, then npm run assemble
```

`npm run assemble` (`scripts/assemble-package.mjs`) writes `dist/`:

| Import | Gets | Build |
| --- | --- | --- |
| `@polymesh/dart-wasm` in Node.js (`require` or `import`) | `dist/node/` | `pkg-node/` (CommonJS) |
| `@polymesh/dart-wasm` in a bundler | `dist/bundler/` | `pkg/` |
| `@polymesh/dart-wasm/web` | `dist/web/` | `pkg-web/` |
| `@polymesh/dart-wasm/web/polymesh_dart_wasm_bg.wasm` | the web build's `.wasm`, for `initSync` or `init(url)` | `pkg-web/` |

The package also ships `README.md`, `LICENSE`, `MIGRATION.md` and
`schemas/dart-key-file-v1.schema.json`. Its version is the `[package]` version in `Cargo.toml`;
its name and metadata come from the root `package.json`. The script fails unless the three builds
are present, have that version and have byte-identical `.wasm` binaries, and are default-features
builds: it refuses the output of `./build_with_rust_client.sh`, since the client and `dev-helpers`
are never published.

To pack the package and test the tarball, as CI's `package` job and the release build do:

```bash
npm run package
npm pack ./dist                                           # writes polymesh-dart-wasm-<version>.tgz
npm run smoke:package -- polymesh-dart-wasm-<version>.tgz
```

`scripts/smoke-package.mjs` installs the tarball into a new project in a temporary directory and
checks its contents, then loads it through `require`, `import`, `@polymesh/dart-wasm/web` (with
`initSync` and the exported `.wasm`) and the bundler build. Node.js can't resolve the bundler
entry itself, since it always applies the `node` condition. So the script resolves `exports['.']`
with a bundler's conditions, and imports that file through Node's WebAssembly ES module
integration (`--experimental-wasm-modules`), which is what a bundler implements. Last, it runs
`scripts/smoke.mjs` against the installed package. Use `npm pack ./dist --dry-run` to list the
files without writing the tarball.

#### The API snapshot

`api/dart-wasm.d.ts` is the public API: the generated `.d.ts` of the Node.js build (`pkg-node/`,
default features), checked in. The bundler build's `.d.ts` is the same file, and the web build's
adds only `init`/`initSync`. CI's `build` job runs `npm run api:check` after `./build.sh --locked`,
and fails with a diff (`-` snapshot, `+` build) when the build's types differ from the snapshot.
So every change to the published types, including one that only a doc comment or a dependency
update makes, shows up in the pull request's diff.

To change the API on purpose, rebuild and update the snapshot in the same commit as the change:

```bash
./build.sh --locked   # or only the Node.js build, with wasm-pack's --target nodejs --out-dir pkg-node
npm run api:snapshot  # rewrites api/dart-wasm.d.ts from pkg-node/
git diff api/         # review it, then commit it with the change
```

Don't edit the snapshot by hand. Both scripts refuse a polymesh-client build
(`./build_with_rust_client.sh` writes `pkg-node/` too). If the diff removes or changes anything a
consumer uses (an export, a parameter or return type, a class member), the change is breaking: add
a row to `MIGRATION.md` and mark the commit breaking (`feat(scope)!:` or a `BREAKING CHANGE:`
footer), so the changelog records it.

#### Build for specific targets

```bash
# For bundlers (webpack, rollup, etc.)
wasm-pack build --target bundler --out-dir pkg

# For web browsers (ES modules)
wasm-pack build --target web --out-dir pkg-web

# For Node.js
wasm-pack build --target nodejs --out-dir pkg-node
```

#### Development build with debug symbols

```bash
wasm-pack build --dev --target web
```

#### Production build (optimized)

```bash
wasm-pack build --release --target bundler
```

### Build Options

The `Cargo.toml` includes optimizations for WASM:

```toml
[profile.release]
opt-level = "s"  # Optimize for size
lto = true       # Enable link-time optimization
```

For even smaller builds, you can use `opt-level = "z"` and enable `wasm-opt`:

```bash
wasm-pack build --target web -- -Z build-std=std,panic_abort
```

## Integration Guide

### Option 1: Using Polkadot.js (Recommended)

This is the recommended approach for production applications. You use Polkadot.js for all chain interactions while using `polymesh-dart-wasm` for proof generation. This works with the default build from `./build.sh`.

```typescript
import { ApiPromise, WsProvider } from '@polkadot/api';
import { 
  AccountKeys, 
  AssetState, 
  SettlementBuilder,
  LegBuilder,
  MasterSeed,
  generateMnemonic
} from '@polymesh/dart-wasm';
import { Keyring } from '@polkadot/keyring';

async function main() {
  // 1. Connect to chain using Polkadot.js
  const provider = new WsProvider('ws://localhost:9944');
  const api = await ApiPromise.create({ provider });

  // 2. Generate or load DART keys (independent of chain)
  const masterSeed = MasterSeed.fromMnemonic(generateMnemonic());
  const dartKeys = masterSeed.deriveAccountKeys(0);
  const publicKeys = dartKeys.publicKeys();

  // 3. Query asset state from chain (frozen must be a boolean, not the Codec)
  const assetId = 1;
  const assetKeys = await api.query.confidentialAssets.keys(assetId);
  const frozen = await api.query.confidentialAssets.assetFrozen(assetId);
  const assetState = new AssetState(assetId, assetKeys.unwrap().toU8a(), frozen.isSome);

  // 4. Generate proof (pure computation, no chain needed)
  const accountDid = '0x1234...'; // Your account DID
  const registration = dartKeys.accountAssetRegistration(assetId, accountDid);

  // 5. Submit using Polkadot.js
  const keyring = new Keyring({ type: 'sr25519' });
  const pair = keyring.addFromUri('//Alice');
  
  const extrinsic = api.tx.confidentialAssets.registerAccountAssets(
    registration.batchedProof().toBytes()
  );
  
  const hash = await extrinsic.signAndSend(pair);
  console.log('Transaction hash:', hash);

  // 6. Track account state after transaction
  const accountState = registration.accountAssetState();
  // Once the transaction is in a block, read the leaf index from its
  // `confidentialAssets.AccountStateUpdated` event. A registration has no pending state, so:
  // accountState.setLeafIndex(BigInt(event.leafIndex.toString()));
  // Later proofs leave a pending state: commitPendingState(leafIndex) on success,
  // discardPendingState() if the chain refuses the transaction.
}

main().catch(console.error);
```

**Advantages:**
- Minimal dependencies
- Works with any Polkadot-compatible chain
- Maximum flexibility
- Production-ready
- Largest ecosystem of tools and libraries
- Smallest bundle size

### Option 2: Using PolymeshClient (For Testing/Development)

The `PolymeshClient` provides convenient wrappers for Polymesh-specific operations. It's best used for rapid testing and development.

**Important:** PolymeshClient is NOT included in the default build. You must build with the special script:

```bash
./build_with_rust_client.sh
```

The example below also uses the development-chain helpers `onboardSigner` and `onboardConfidentialRoles`, which need the `dev-helpers` feature: `FEATURES=dev-helpers ./build_with_rust_client.sh`.

After building, you can use PolymeshClient and PolymeshSigner:

```typescript
import { 
  PolymeshClient,
  AccountKeys,
  AssetState,
  MasterSeed,
  generateMnemonic
} from '@polymesh/dart-wasm';

async function main() {
  // 1. Connect to Polymesh node
  const client = await PolymeshClient.connect("ws://localhost:9944");
  client.finalize = true; // Wait for finalization (or false for faster testing)

  // 2. Create a signer for submitting transactions
  const issuer = client.newSigner("//TestIssuer");
  let issuerDid = await issuer.identity();
  
  if (!issuerDid) {
    // Onboard new account (development chains; needs the `dev-helpers` feature)
    await client.onboardSigner(issuer);
    issuerDid = await issuer.identity();
  }

  // Development chains only (`dev-helpers` feature): add the DART role claims (Alice is the trusted claim issuer)
  await client.onboardConfidentialRoles(issuer, ["AssetCreator"]);
  // Other chains: the trusted claim issuer signs
  // await trustedIssuer.addConfidentialRoleClaims(issuerDid, ["AssetCreator"]);

  // 3. Generate DART keys
  const masterSeed = MasterSeed.fromMnemonic(generateMnemonic());
  const dartKeys = masterSeed.deriveAccountKeys(0);

  console.log('Creating account keys for test mediator...');
  const mediatorKeys = masterSeed.deriveAccountKeys(1);
  const mediatorEncryptionKey = mediatorKeys.encryptionKeyPair();
  const mediatorPublicKeys = mediatorKeys.publicKeys();
  const mediatorEncryptionPublicKey = mediatorPublicKeys.encryptionPublicKey();

  // 4. Register account
  const accountProof = dartKeys.accountRegistrationProof(issuerDid);
  await issuer.registerAccount(accountProof);

  // 5. Create asset and register account for asset.
  // Auditors and mediators need the "Auditor" / "Mediator" role claims.
  const mediators = [];
  const auditors = [mediatorEncryptionPublicKey];
  const created = await issuer.createAsset("TestAsset", "TST", 2, mediators, auditors, "metadata");
  const assetId = created.assetState().assetId();
  const registration = dartKeys.accountAssetRegistration(assetId, issuerDid);
  
  const result = await issuer.registerAccountAsset(registration.proof());

  // 6. Track state
  const accountState = registration.accountAssetState();
  accountState.setLeafIndex(result.leafIndex());
}

main().catch(console.error);
```

**Requirements:**
- Build with: `./build_with_rust_client.sh` (`FEATURES=dev-helpers` for `onboardSigner` and `onboardConfidentialRoles`), or `npm run build:node:client` for a Node.js build with both in `pkg-node-client/`
- Only available in that special build
- Larger bundle size than default build

**Advantages:**
- Quick development and testing
- Convenience methods for common operations
- Handles Polymesh-specific details automatically

**Disadvantages:**
- Larger bundle size
- Tied to Polymesh chain specifics
- Not suitable for production browser apps

### Webpack Configuration

If you encounter issues with WASM loading, update your webpack config:

```javascript
// webpack.config.js
module.exports = {
  experiments: {
    asyncWebAssembly: true,
  },
  // ... other config
};
```

### Vite Configuration

For Vite projects:

```javascript
// vite.config.js
export default {
  optimizeDeps: {
    exclude: ['@polymesh/dart-wasm']
  }
}
```

### React Application Example

```typescript
import React, { useEffect, useState } from 'react';
import { AccountKeys, MasterSeed, generateMnemonic } from '@polymesh/dart-wasm';

function DartKeyManager() {
  const [accountKeys, setAccountKeys] = useState<AccountKeys | null>(null);

  const generateKeys = () => {
    const mnemonic = generateMnemonic();
    const keys = MasterSeed.fromMnemonic(mnemonic).deriveAccountKeys(0);
    setAccountKeys(keys);
  };

  return (
    <div>
      <button onClick={generateKeys}>Generate Keys</button>
      
      {accountKeys && (
        <pre>{JSON.stringify({
          account: accountKeys.publicKeys().accountPublicKey().toHex(),
          encryption: accountKeys.publicKeys().encryptionPublicKey().toHex()
        }, null, 2)}</pre>
      )}
    </div>
  );
}

export default DartKeyManager;
```

### Vue.js Application Example

```typescript
<template>
  <div>
    <button @click="generateKeys">Generate Keys</button>
    <pre v-if="publicKeys">{{ publicKeys }}</pre>
  </div>
</template>

<script setup lang="ts">
import { ref } from 'vue';
import { MasterSeed, generateMnemonic } from '@polymesh/dart-wasm';

const publicKeys = ref<string | null>(null);

const generateKeys = () => {
  const mnemonic = generateMnemonic();
  const keys = MasterSeed.fromMnemonic(mnemonic).deriveAccountKeys(0);
  publicKeys.value = JSON.stringify({
    account: keys.publicKeys().accountPublicKey().toHex(),
    encryption: keys.publicKeys().encryptionPublicKey().toHex()
  }, null, 2);
};
</script>
```

### Next.js Application Example

```typescript
// pages/dart-keys.tsx
import { useEffect, useState } from 'react';
import dynamic from 'next/dynamic';

const DartKeyManager = dynamic(() => import('../components/DartKeyManager'), {
  ssr: false,
});

export default function DartKeysPage() {
  return (
    <div>
      <h1>DART Key Management</h1>
      <DartKeyManager />
    </div>
  );
}

// components/DartKeyManager.tsx
import { useEffect, useState } from 'react';
import { AccountKeys, MasterSeed, generateMnemonic } from '@polymesh/dart-wasm';

export default function DartKeyManager() {
  const [keys, setKeys] = useState<AccountKeys | null>(null);

  const generateKeys = () => {
    const mnemonic = generateMnemonic();
    const newKeys = MasterSeed.fromMnemonic(mnemonic).deriveAccountKeys(0);
    setKeys(newKeys);
  };

  return (
    <div>
      <button onClick={generateKeys}>Generate Keys</button>
      {keys && (
        <pre>{JSON.stringify({
          account: keys.publicKeys().accountPublicKey().toHex(),
          encryption: keys.publicKeys().encryptionPublicKey().toHex()
        }, null, 2)}</pre>
      )}
    </div>
  );
}
```

## API Reference

### Type Conversions

All WASM types provide serialization methods for flexibility:

```typescript
// Binary (compact): SCALE encoding. AccountAssetState bytes are versioned (magic `DWAS`,
// format version 1, then SCALE); bytes saved by a pre-v1 build throw UnsupportedStateVersion.
const bytes: Uint8Array = accountAssetState.toBytes();
const restoredState = AccountAssetState.fromBytes(bytes);

// AccountKeys: recreate them from the mnemonic, or export the private key (treat it like a seed)
const restoredKeys = MasterSeed.fromMnemonic(mnemonic).deriveAccountKeys(0);
const sameKeys = AccountKeys.fromSecretKeyHex(restoredKeys.toSecretKeyHex());

// Hex encoding (for display/storage/transmission)
const hex: string = proof.toHex();
const restoredProof = SenderAffirmationProof.fromHex(hex);

// JSON (for debugging - not all types support this)
const pubKeys = accountKeys.publicKeys();
const json: string = pubKeys.toJson();
```

### Error Handling

Every error the library raises is a `DartWasmError`, an `Error` with a stable `code` (the codes are in [Errors](README.md#errors)). Async methods reject with the same errors. Match on `code`, never on `message`:

```typescript
import type { DartWasmError } from '@polymesh/dart-wasm';

try {
  const masterSeed = MasterSeed.fromMnemonic(userInput);
} catch (error) {
  const e = error as DartWasmError;
  if (e.code === 'InvalidInput') showError('That is not a valid recovery phrase');
  else throw error;
}

try {
  await PolymeshClient.connect(url);
} catch (error) {
  console.error('Connection failed:', (error as DartWasmError).code); // 'Chain' or 'InvalidInput'
}
```

An error without a `code` comes from the wasm-bindgen glue (a `number` passed for a `bigint`, an object of the wrong class, an object used after `free()` or `clear()`) and is a programming error.

### Memory Management

Each WASM object owns memory inside the WASM instance. The JavaScript garbage collector frees it eventually, through a `FinalizationRegistry`, but not at a predictable time. Call `free()` on objects you are done with in long-running code, and `clear()` on secrets (`MasterSeed`, `AccountKeys`, `EncryptionKeyPair`), which zeroes them before freeing. Calling any method on an object after `free()` or `clear()` throws.

```typescript
const seed = MasterSeed.fromMnemonic(mnemonic);
const keys = seed.deriveAccountKeys(0);
seed.clear(); // the seed is no longer needed: zero it now

const pubKeys = keys.publicKeys();
// ... use keys and pubKeys ...
keys.clear();
pubKeys.free();
```

## Performance Considerations

### Initialization

The WASM module loads asynchronously. Initialize once at app startup:

```typescript
// Good: Initialize once at app startup
let wasmInitialized = false;

async function ensureWasmReady() {
  if (!wasmInitialized) {
    await init();
    wasmInitialized = true;
  }
}

// Use in your app
await ensureWasmReady();
const keys = MasterSeed.fromMnemonic(mnemonic).deriveAccountKeys(0);
```

### Batch Operations

When performing multiple operations, minimize JavaScript ↔ WASM boundary crossings:

```typescript
// Good: All computation happens in WASM
const masterSeed = MasterSeed.fromMnemonic(mnemonic);
const proofs = [];
for (let i = 0; i < 100; i++) {
  const keys = masterSeed.deriveAccountKeys(i);
  const proof = keys.accountRegistrationProof(didArray[i]);
  proofs.push(proof.toBytes());
}

// Less efficient: Multiple boundary crossings per iteration
for (let i = 0; i < 100; i++) {
  const keys = masterSeed.deriveAccountKeys(i);
  const pubKeys = keys.publicKeys();
  const acctKey = pubKeys.accountPublicKey();
  const encKey = pubKeys.encryptionPublicKey();
  // Multiple operations spread across boundaries
}
```

### Proof Generation Performance

Proof generation is CPU-intensive (can take seconds for complex proofs). Strategies:

1. **Web Workers**: Offload to background thread (browser/Node.js)
2. **Progress Updates**: Long operations should provide user feedback
3. **Caching**: Cache proofs when possible
4. **Batching**: Generate multiple proofs together when feasible

#### Example with Web Worker

```typescript
// worker.ts
import init, { 
  AccountKeys, 
  SettlementBuilder 
} from '@polymesh/dart-wasm/web';

let wasmReady = false;

self.onmessage = async (e) => {
  if (!wasmReady) {
    await init();
    wasmReady = true;
  }

  const { type, data } = e.data;

  if (type === 'generateProof') {
    const keys = AccountKeys.fromSecretKeyHex(data.secretKeyHex);
    const proof = keys.accountRegistrationProof(data.did);
    self.postMessage({ proof: proof.toBytes() });
  }
};

// main.ts
const worker = new Worker(new URL('./worker.ts', import.meta.url));

function generateProofInWorker(secretKeyHex: string, did: string): Promise<Uint8Array> {
  return new Promise((resolve) => {
    worker.onmessage = (e) => {
      resolve(e.data.proof);
    };
    worker.postMessage({ type: 'generateProof', data: { secretKeyHex, did } });
  });
}

// Usage
const proof = await generateProofInWorker(myKeys.toSecretKeyHex(), myDid);
```

### Bundle Size

The WASM binary size depends on which build you use:

**Default build** (`./build.sh`):
- ~2.2 MB WASM binary (~0.8 MB gzipped)
- Just proof generation APIs
- Recommended for production

**With PolymeshClient** (`./build_with_rust_client.sh`):
- ~4.4 MB WASM binary (~1.7 MB gzipped)
- Includes PolymeshClient and signers
- For testing and development

Optimize bundle size with:

1. **Lazy Loading**: Load WASM only when needed
2. **Code Splitting**: Separate WASM from main bundle
3. **Compression**: Ensure server serves `.wasm` with gzip/brotli
4. **Use default build**: Don't build with PolymeshClient unless you need it

```typescript
// Lazy load WASM module
const loadDartWasm = () => import('@polymesh/dart-wasm');

// Only load when user needs it
button.onclick = async () => {
  const dart = await loadDartWasm();
  // ... use dart functions
};
```

### Polkadot.js vs PolymeshClient

- **Polkadot.js**: Smaller bundle, faster load, works with any chain, production-ready (recommended)
- **PolymeshClient**: Larger bundle, convenience methods, testing/development, requires different build script

For production browser apps, use Polkadot.js with the default build. For Node.js or desktop apps, either works fine.

## Troubleshooting

### Common Issues

#### 1. "WASM module not initialized"

**Problem**: Trying to use WASM functions before initialization completes.

**Solution**: Always await `init()` before using WASM:
```typescript
import init, { MasterSeed } from '@polymesh/dart-wasm/web';

// MUST call init first
await init();

// Now safe to use
const keys = MasterSeed.fromMnemonic(mnemonic).deriveAccountKeys(0);
```

#### 2. "Module parse failed" or "Unexpected token"

**Problem**: Bundler doesn't support WASM or async modules.

**Solution**: Update bundler configuration (see Integration Guide above).

#### 3. `InvalidInput` errors

**Problem**: An argument has the wrong type or is out of range. The library coerces nothing.

**Solution**: Pass the types the `.d.ts` names:
```typescript
// 64-bit values are bigints: leaf indices and amounts
state.setLeafIndex(BigInt(indexerRow.leafIndex)); // not a string or a number
const proof = state.assetMintingProof(keys, path, did, 1000n);

// 32-bit values are integer numbers: asset IDs, leg IDs, block numbers
const blockNumber = header.number.toNumber(); // not the Polkadot.js Codec

// Booleans are booleans
const assetState = new AssetState(assetId, keys, frozen.isSome); // not the Option Codec

// DIDs and settlement references are 32 bytes, as a Uint8Array or hex (0x optional)
const did = identityId.toHex();
```

#### 4. "PolymeshClient is not defined"

**Problem**: Trying to use PolymeshClient when the default build was used.

**Solution**: Build different script that includes PolymeshClient:
```bash
./build_with_rust_client.sh
```

Then import and use PolymeshClient. If you only need the default proof generation APIs, you don't need this build - use the default `./build.sh` or the npm package instead.

#### 5. Performance issues or "out of memory"

**Problem**: Generating very large proofs or many proofs simultaneously.

**Solution**:
- Use Web Workers to parallelize work
- Process proofs sequentially instead of in parallel
- Increase available memory if possible

#### 6. TypeScript errors with WASM types

**Problem**: Missing type definitions or incorrect imports.

**Solution**: Ensure you're importing from the package correctly:
```typescript
// For npm package
import { AccountKeys } from '@polymesh/dart-wasm';

// For local builds
import { AccountKeys } from './pkg-web/polymesh_dart_wasm.js';

// TypeScript types are included in the package
```

#### 7. "Failed to decode" errors (`DecodeFailed`, `TrailingBytes`, `UnsupportedStateVersion`)

**Problem**: Invalid serialized data or format mismatch. `TrailingBytes` means extra data follows the value, such as an `Option`-wrapped Polkadot.js `toU8a()`: pass `codec.unwrap().toU8a()`. `UnsupportedStateVersion` means an `AccountAssetState` saved by a pre-v1 build: recover it ([docs/RECOVERY.md](docs/RECOVERY.md)).

**Solution**: Ensure data was serialized with the same version of the library:
```typescript
// Make sure you're using matching versions
const bytes = someProof.toBytes();  // From version X
const restored = SomeProof.fromBytes(bytes);  // Also from version X

// Don't mix versions or formats
```

### Debugging

Enable debug logging in the browser console:

```javascript
// Check WASM initialization
console.log('WASM available:', typeof window.polymesh_dart_wasm !== 'undefined');

// Monitor proof generation
const startTime = performance.now();
const proof = keys.accountRegistrationProof(did);
console.log('Proof generation took:', performance.now() - startTime, 'ms');
```

Check WASM memory usage (in Chrome DevTools):

```javascript
// In browser console
console.log(performance.memory);
```

Verify on-chain integration is working:

```typescript
// With Polkadot.js
const extrinsic = api.tx.confidentialAssets.registerAccount(proof.toBytes());
console.log('Extrinsic created successfully');

// Check if it will succeed by dry running
const res = await extrinsic.dryRun(signer);
console.log('Dry run result:', res);
```

## Checking the Examples

`npm run examples:check` runs `node --check` on every `examples/*.js` and `examples/web/*.js`, and type-checks them and `examples/*.ts` with `tsc --allowJs --checkJs --noEmit` (`scripts/tsconfig.examples-check.json`, strict) against the built `.d.ts` files, so build first:

```bash
./build.sh                  # pkg-web (web/basic-keys.js) and pkg-node (node-example-keys.js)
npm run build:node:client   # pkg-node-client: the client examples
npm run examples:check
```

The client examples are the main type check of the `PolymeshClient` and `PolymeshSigner` API, so a client method an example doesn't call is type-checked only if `scripts/types-check-client.ts` names it (`npm run types-check` checks `scripts/types-check.ts` against `pkg-node/` and that file against `pkg-node-client/`, so it needs both builds). CI runs the check in its `build` job. The browser script is in `examples/web/`, whose `package.json` sets `"type": "module"`, so Node and tsc read it as an ES module on every Node version, without relying on Node's module syntax detection. `scripts/examples-env.d.ts` declares the few Node.js globals the examples use, so the check needs no `@types/node`.

## Upgrading DART

When `Cargo.toml` moves to a new `polymesh-dart` tag:

- Re-check `src/core/decrypt.rs` against DART's own mediator and auditor decryption: it reimplements part of it (the mediator lookup with `affirmationKey`, the `maxAssetId` / `maxAmount` bounds), so a change in DART's leg encryption isn't caught by the compiler.
- Regenerate the fixtures (`cargo test --lib dump_fixtures -- --ignored`, and the receiver fixtures with `dump_receiver_fixtures`) and the test vectors in `tests/vectors/` only for a deliberate format change, and record it in MIGRATION.md.
- Check the chain's runtime: the client's API is generated from `metadata/polymesh-v8.2.1.v14.scale` (see [`metadata/README.md`](metadata/README.md)).

## Additional Resources

- [wasm-bindgen Documentation](https://rustwasm.github.io/wasm-bindgen/)
- [WASM Pack Guide](https://rustwasm.github.io/wasm-pack/)
- [Polymesh DART Paper](https://assets.polymesh.network/P-DART-v1.pdf)
- [GitHub Repository](https://github.com/PolymeshAssociation/confidential-assets-wasm)
- [polymesh-dart](https://github.com/PolymeshAssociation/polymesh-dart) (the DART library)
