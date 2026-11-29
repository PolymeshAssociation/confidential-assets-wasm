# Polymesh DART WASM

WebAssembly bindings for Polymesh DART (Decentralized, Anonymous and Regulation-Friendly Tokenization).

This package provides JavaScript/TypeScript bindings for the Polymesh DART protocol, enabling privacy-preserving asset transfers with zero-knowledge proofs in web browsers and Node.js environments.

This release targets [`polymesh-dart` `dart-v1.0.1`](https://github.com/PolymeshAssociation/polymesh-dart/tree/dart-v1.0.1) and a chain running the DART v1 confidential-assets pallet. See [MIGRATION.md](MIGRATION.md) for the changes from the DART v0.1 release.

## Features

- **Account Management**: Generate and manage DART account keys
- **Zero-Knowledge Proofs**: Generate privacy-preserving proofs for confidential transactions
- **Asset Handling**: Work with asset states and mediators/auditors
- **Settlement Operations**: Create and manage confidential asset settlements
- **TypeScript Support**: Full TypeScript type definitions included
- **Framework Flexible**: Works with or without on-chain integration (use with Polkadot.js, PolymeshClient, or any other chain client)

## Installation

```bash
npm install @polymesh/dart-wasm
```

The package needs Node.js 22 or later. It holds three builds of the same library, with the same API. The import path picks the build:

| Import | Build | Loading |
| --- | --- | --- |
| `@polymesh/dart-wasm` in Node.js, with `require` or `import` | Node.js build (CommonJS) | Loads the WASM module on import. No init call. |
| `@polymesh/dart-wasm` in a bundler (webpack, Vite, Rollup) | bundler build | The bundler loads the WASM module. No init call. The bundler needs WebAssembly ES module support, for example `vite-plugin-wasm` with Vite. |
| `@polymesh/dart-wasm/web` | web build (ES modules, no bundler) | Call the default export, `init`, and wait for it before any other call. |

`@polymesh/dart-wasm/web/polymesh_dart_wasm_bg.wasm` is the web build's `.wasm` file, for `init(url)` or `initSync({ module })`. `@polymesh/dart-wasm/schemas/dart-key-file-v1.schema.json` is the JSON Schema of the encrypted key file. Earlier builds were used as a local package named `@polymesh/polymesh-dart-wasm`; [MIGRATION.md](MIGRATION.md#package-name-and-entry-points) lists what to change.

## Key Concepts

### On-Chain Integration is Optional

This library focuses on **zero-knowledge proof generation** for confidential transactions. You have two options for chain integration:

**Option 1: Use Polkadot.js (Recommended for most developers)**
- Use Polkadot.js to query chain state and submit transactions
- Use `@polymesh/dart-wasm` to generate proofs
- This approach is more flexible and requires fewer dependencies
- Perfect if you're already using Polkadot.js in your project

**Option 2: Use PolymeshClient (For testing/development - requires special build)**
- `PolymeshClient` and `PolymeshSigner` provide a convenient wrapper around Polymesh-specific operations
- Best for rapid testing and development
- Requires building with `build_with_rust_client.sh` script
- See [DEVELOPMENT.md](DEVELOPMENT.md) for detailed integration examples

The core proof generation APIs (AccountKeys, AssetState, SettlementBuilder, etc.) work independently and are the primary focus of this library.

### Role Claims

The DART v1 chain only lets an identity create a confidential asset, or be named as its auditor or mediator, if the identity holds the matching claim from a trusted claim issuer. 
The default claims are `KnowYourCustomer(Custom("DART:AssetCreator"))`, `KnowYourCustomer(Custom("DART:Auditor"))` and `KnowYourCustomer(Custom("DART:Mediator"))`. 
Without them, asset creation fails with `MissingRequiredClaim`. Each role's required claim and trusted issuers are stored on chain in `confidentialAssets.requiredClaims(role)`, and Root changes them with `setRequiredClaim` and `removeRequiredClaim`. If `requiredClaims(Mediator)` is unset, mediators are checked against `requiredClaims(Auditor)`, so they need the `DART:Auditor` claim.

The trusted issuer adds the claims with `PolymeshSigner.addConfidentialRoleClaims(did, roles)`, signed with its own key. On the development chain, where Alice is the trusted issuer, `PolymeshClient.onboardConfidentialRoles(signer, roles)` has Alice add them to the signer's identity. On other chains `onboardConfidentialRoles` fails or adds claims the chain ignores. `onboardConfidentialRoles` and `onboardSigner` exist only in a build with the `dev-helpers` feature (`FEATURES=dev-helpers ./build_with_rust_client.sh`).

## Usage

The builds differ in how the WASM module loads. Only the **web build** (`@polymesh/dart-wasm/web`) has a default export, the loader, which must be awaited before any other call. The **Node.js build** and the **bundler build** (both `@polymesh/dart-wasm`) load the module on import and have no default export; their named `init()` (no argument, nothing to await) only sets up logging and runs on load anyway. The snippets below name the build they need.

### Browser (ES Modules, web build)

```javascript
// Web build only: the default export is the module loader.
import init, { MasterSeed, generateMnemonic } from '@polymesh/dart-wasm/web';

// Initialize the WASM module before any other call
await init();

// Generate a BIP-39 mnemonic; the user backs it up
const mnemonic = generateMnemonic();

// Derive account 0's keys from the mnemonic
const accountKeys = MasterSeed.fromMnemonic(mnemonic).deriveAccountKeys(0);

// Get public keys
const publicKeys = accountKeys.publicKeys();
console.log('Public keys:', publicKeys.toJson());
```

### Bundler (bundler build)

```javascript
// No init call: the bundler loads the WASM module with the import.
import { MasterSeed, generateMnemonic } from '@polymesh/dart-wasm';

const accountKeys = MasterSeed.fromMnemonic(generateMnemonic()).deriveAccountKeys(0);
```

With Vite, add `vite-plugin-wasm` to `plugins` and list `@polymesh/dart-wasm` in `optimizeDeps.exclude`. [DEVELOPMENT.md](DEVELOPMENT.md#vite-configuration) has webpack and Vite configurations.

### Node.js (Node.js build)

```javascript
// No init call: the Node.js build loads the WASM module on require.
// In an ES module, `import { MasterSeed, generateMnemonic } from '@polymesh/dart-wasm'` gets the same build.
const { MasterSeed, generateMnemonic } = require('@polymesh/dart-wasm');

// Several accounts from one BIP-39 mnemonic
const masterSeed = MasterSeed.fromMnemonic(generateMnemonic());
const accountKeys = masterSeed.deriveAccountKeys(0);
const account1 = masterSeed.deriveAccountKeys(1);
const publicKeys = accountKeys.publicKeys();

console.log('Account public key:', publicKeys.accountPublicKey().toHex());
console.log('Encryption public key:', publicKeys.encryptionPublicKey().toHex());
```

### TypeScript

The same types come with every build. In Node.js or with a bundler there is nothing to initialize:

```typescript
import { AccountKeys, AccountPublicKeys, MasterSeed, generateMnemonic } from '@polymesh/dart-wasm';

// Generate keys with full type safety
const mnemonic: string = generateMnemonic();
const keys: AccountKeys = MasterSeed.fromMnemonic(mnemonic).deriveAccountKeys(0);
const pubKeys: AccountPublicKeys = keys.publicKeys();
```

With the web build, import from `@polymesh/dart-wasm/web` instead, and `await init()` first (`import init from '@polymesh/dart-wasm/web'`), as in the browser snippet. The `.d.ts` uses `Symbol.dispose`, so compile with the `esnext` library (`"lib": ["esnext"]`, or add `esnext.disposable`); in Node.js projects, `@types/node` also declares `Symbol.dispose`, so with it installed no `esnext` lib is needed. `examples/node-example-typescript.ts` is a complete Node.js program, type-checked by `npm run examples:check`.

## Building from Source

### Prerequisites

- Rust via rustup. The repository pins its toolchain in `rust-toolchain.toml` (`nightly-2026-09-01`, Polymesh v8.2.1's, with the `wasm32-unknown-unknown` target and clippy); rustup installs it on the first build in the repository
- wasm-pack 0.15.1, the version CI uses (`cargo install wasm-pack --version 0.15.1 --locked`)
- Node.js 22 or later for the Node.js build, the tests and the examples

On Apple Silicon, if `wasm-pack` fails with `bad CPU type in executable`, the installed binary is an x86_64 build. Reinstall it with `cargo install --force wasm-pack`.

### Build

```bash
# Build for all targets (web, node, bundler)
./build.sh

# Or build for specific target
wasm-pack build --target web
wasm-pack build --target nodejs
wasm-pack build --target bundler
```

The built packages will be in:
- `pkg/` - For bundlers (webpack, rollup, etc.)
- `pkg-web/` - For web browsers (ES modules)
- `pkg-node/` - For Node.js

`./build_with_rust_client.sh` builds the same targets with `PolymeshClient` and `PolymeshSigner`. `FEATURES=dev-helpers ./build_with_rust_client.sh` adds the development-chain helpers `PolymeshClient.onboardSigner` and `onboardConfidentialRoles`, which Alice signs. That build generates its chain API from the checked-in Polymesh v8.2.1 metadata ([`metadata/`](metadata/README.md)), so it needs no node. To generate it from a running node's metadata instead, add the `download_metadata` feature (`FEATURES=polymesh-client,download_metadata ./build_with_rust_client.sh`), which reads `POLYMESH_NODE_URL` (default `ws://localhost:9944`).

## Testing

`npm test` runs the native tests (`npm run test:native`) and the wasm tests in Node.js (`npm run test:wasm`, which is `wasm-pack test --node --release`). `npm run examples:check`, after `./build.sh` and `npm run build:node:client`, runs `node --check` on every example in `examples/` and type-checks them with `tsc --allowJs --checkJs` against the built `.d.ts` (`scripts/tsconfig.examples-check.json`): the browser example against `pkg-web/`, `node-example-keys.js` against `pkg-node/`, and the client examples against `pkg-node-client/`, which makes it the type check of the `PolymeshClient` and `PolymeshSigner` API. `npm run lint` runs rustfmt and clippy, and `npm run check:bindings`, after `./build.sh`, fails if an exported JS binding has no wasm test and isn't in `scripts/binding-coverage-allow.json` (its header comment gives the matching rules). `npm run test:scripts` tests that check against its fixtures. For the client: `npm run test:native:client` runs the native tests with `polymesh-client`, `npm run test:wasm:client` its wasm tests (`tests/wasm_client.rs`), and `npm run check:bindings:client`, after `npm run build:node:client` (a Node.js build with `dev-helpers`, in `pkg-node-client/`), runs the binding check over the client's bindings too, with `scripts/binding-coverage-allow-client.json`, which gives the reason each untested client binding is exempt (most need a live node). After `./build.sh`, `npm run test:js` runs the Node.js checks of `pkg-node` that need JavaScript (objects stay usable after an error, `clear()`, and the JS-only methods wasm-bindgen generates), and `node scripts/smoke.mjs` is a smoke test of it: it loads, `version()` is the Cargo.toml version, and a mnemonic, a registration proof and an error work.

### Browser tests

The same wasm tests also run in headless Firefox. They need Firefox and `geckodriver`:

```bash
cargo install geckodriver
```

```bash
npm run test:browser
```

`npm run test:browser` runs `wasm-pack test --headless --firefox --release` with `WASM_BINDGEN_USE_BROWSER=1` and `WASM_BINDGEN_TEST_TIMEOUT=600`. Without `WASM_BINDGEN_USE_BROWSER=1`, `--headless` skips every test suite (they are configured for Node.js) and still exits 0. To use Chrome instead, install a `chromedriver` that matches the installed Chrome version and run:

```bash
WASM_BINDGEN_USE_BROWSER=1 wasm-pack test --headless --chrome
```

Without `--headless`, `wasm-pack test` serves the tests at a printed URL to open in any browser.

### Integration tests against a local chain

The Node.js examples in `examples/` run full flows (account and asset registration, minting, settlement, affirmations, claims) against a local development chain.

1. Build and start a Polymesh node from the [`v8.2.1`](https://github.com/PolymeshAssociation/Polymesh/tree/v8.2.1) tag (spec `8002010`), the runtime the client's checked-in metadata is from:

   ```bash
   cargo build --release
   ```

   ```bash
   ./target/release/polymesh --dev --tmp
   ```

2. Build the Node.js package with `PolymeshClient` and the development-chain helpers the examples use (`onboardSigner`, `onboardConfidentialRoles`; the `dev-helpers` feature). The examples load it from `pkg-node-client/`:

   ```bash
   npm run build:node:client
   ```

3. Install the WebSocket package the examples load (`ws`, a devDependency), and run them:

   ```bash
   npm install
   ```

   ```bash
   node examples/node-example.js
   ```

   ```bash
   node examples/node-example-multi-leg.js
   ```

   ```bash
   node examples/node-example-instant-and-revert.js
   ```

   ```bash
   node examples/node-example-instant.js
   ```

The examples onboard their own identities and role claims, using Alice as the trusted claim issuer. `examples/node-example-keys.js` needs no chain, only `pkg-node/` from `./build.sh`.

## API Documentation

The generated `polymesh_dart_wasm.d.ts` in each built package is the complete reference. This section covers the main types.

### Values: bigints, balances and hex

- **Every 64-bit integer is a `bigint`**, in both directions: balances (`balance()`, `SettlementLeg.amount`, `LegBuilder.amount`) and leaf indices (`leafIndex()`, `setLeafIndex`, `commitPendingState`, `getLeafPathAndRoot`, the leaf path builders). A leaf index must be a `bigint` from 0 to 2^64 - 1: nothing is coerced or wrapped, so a `number`, a string, `-1n` or `2n ** 64n` throws `InvalidInput` naming the argument (`Invalid leafIndex: expected a bigint from 0 to 2^64 - 1, not 5`). Write `5n` or `BigInt(value)`; indexer IDs usually arrive as strings, so wrap them with `BigInt(...)`. `bigint` and `number` don't mix in arithmetic, and `JSON.stringify` throws on a `bigint` (use `.toString()`).
- **Balance inputs** (`amount`, `maxAmount` and the `LegBuilder.amount` setter, typed `BalanceLike`) accept a `bigint` from 0 to 2^64 - 1, a `number` that is a non-negative safe integer (up to `Number.MAX_SAFE_INTEGER`), a decimal string, or a `0x`/`0X`-prefixed hex string. Anything else throws `InvalidInput`.
- **32-bit and smaller integers are `number`s**: asset IDs, block numbers, leg IDs, account indices, counters. They must be integers in range (from 0 to 2^32 - 1; to 255 for a leg ID, tree height or `decimals`; to 65535 for a registration `counter`; to 2^31 - 1 for an account index); nothing is coerced, so `"1"`, `1n`, `1.5` or `null` throws `InvalidInput`. Booleans (`frozen`, `accept`, `finalize`) must be JavaScript `boolean`s.
- **Hex output** is always `0x` + lowercase hex. **Hex input** (`fromHex`, `BytesLike` arguments such as DIDs and settlement references, keys, leaves and roots) takes a `0x` or `0X` prefix or none, and digits in either case. Compare hex strings from other sources (an indexer, Polkadot.js) only after converting them to this form, as the library's own outputs already are.

### Errors

Every error the library raises is a `DartWasmError`: an `Error` with `name` `"DartWasmError"`, a human-readable `message`, and a stable `code`. Match on `code`; the message may change.

```javascript
try {
  decryptKeyFile(json, password);
} catch (e) {
  if (e.code === 'InvalidPassword') askForThePasswordAgain();
  else throw e;
}
```

| `code` | Meaning | Typical source |
|---|---|---|
| `InvalidInput` | An argument is malformed or out of range | Any call: a wrong type, an integer out of range, bad hex, an empty password |
| `DecodeFailed` | Bytes don't decode as the expected type | `fromBytes` / `fromHex`, a key that isn't a valid curve point, a malformed leg |
| `TrailingBytes` | Bytes decode, but data follows the value | `fromBytes` / `fromHex` of an `Option`-wrapped or padded value |
| `UnsupportedStateVersion` | A saved `AccountAssetState` has a format this library doesn't read | `AccountAssetState.fromBytes` of bytes from a pre-v1 build: offer [state recovery](docs/RECOVERY.md) |
| `DecryptFailed` | An encrypted leg couldn't be decrypted with the given keys | The leg proofs of `AccountAssetState`, `mediatorAffirmationProof` |
| `AssetMismatch` | A leg is for a different asset than expected | The leg proofs, `tryDecryptAsMediatorOrAuditor` with `maxAssetId` |
| `AmountMismatch` | A leg has a different amount than expected | The leg proofs with `amount`, `tryDecryptAsMediatorOrAuditor` with `maxAmount` |
| `NotMediator` | The keys aren't a mediator of the leg | `mediatorAffirmationProof` |
| `NoPendingState` | There is no pending state to commit | `commitPendingState` without a proof built since the last commit or discard, or after a registration (use `setLeafIndex`) |
| `CommitmentMismatch` | An observed update doesn't reproduce its commitment | `applyObservedTransition` |
| `ProofFailed` | A DART proof couldn't be generated | Proof builders, e.g. a balance below the amount, a revert with `counter()` 0, a settlement without an asset path |
| `UnknownTransitionKind` | A transition kind this library doesn't know | `applyObservedTransition` |
| `Chain` | A chain query failed, or a submitted transaction's outcome is unknown | `PolymeshClient`, `PolymeshSigner` |
| `TransactionRefused` | The chain refused a submitted transaction (a dispatch error, named by the error's `dispatchError`, such as `'ConfidentialAssets.SettlementAlreadyExecuted'`); it changed nothing but the fee | `PolymeshSigner` transactions |
| `InvalidPassword` | A wrong key file password, or a modified key file | `decryptKeyFile` |
| `UnsupportedFormat` | A key file version, encoding or scrypt parameter set this library doesn't support | `decryptKeyFile` |
| `KeyMismatch` | Public keys that don't match their secret keys | `AccountKeys.fromSecretKeyHex`, `decryptKeyFile` |
| `Internal` | A bug, or an unavailable platform facility such as the random number generator | Any call |

Errors from the wasm-bindgen glue are plain `Error`s or `TypeError`s without a `code`, and are programming errors: an object of the wrong class, an object used after `free()` or `clear()`, or reentrant use of an object. The `.d.ts` exports the `DartWasmError` and `DartErrorCode` types.

### Pending state: commit or discard

Every proof that updates an account (`assetMintingProof`, the sender, receiver, revert, counter update, claim and instant proofs of `AccountAssetState`) leaves the new state **pending** in the `AccountAssetState`. Its transaction's outcome decides what happens to it:

- **The transaction succeeded**: call `commitPendingState(leafIndex)` with the leaf index the transaction inserted (`AccountStateResult.leafIndex()` from `PolymeshSigner`, or the `ConfidentialAssets.AccountStateUpdated` event). `AccountStateResult.commitment()` must then equal `state.commitment()`.
- **The chain refused it** (`TransactionRefused`, with the dispatch error in `dispatchError`), or it was never submitted (a `PolymeshSigner` error with any code but `Chain` or `TransactionRefused`): call `discardPendingState()`. Nothing changed on chain.
- **The outcome is unknown** (`Chain` from a `PolymeshSigner` transaction: a client-side failure after the transaction may have landed): keep the pending state. Look up the proof's `nullifier()` on chain; if the transaction landed, resync with `applyObservedTransition` (see [Recovering state](#recovering-state)), otherwise discard.
- **The proof builder threw**: call `discardPendingState()`, since DART sets the pending state before generating the proof.

An account registration (`accountAssetRegistration`) has no pending state: call `setLeafIndex(leafIndex)` instead. Build one proof per account at a time, and commit or discard it before building the next.

```javascript
const proof = state.senderAffirmationProof(keys, await accountTree.getLeafPathAndRoot(state.leafIndex()), { settlementRef, legId: 0 }, leg, { assetId });
let results;
try {
  results = await signer.senderAffirmation(proof);
} catch (e) {
  if (e.code === 'TransactionRefused') state.discardPendingState(); // refused: nothing changed on chain
  throw e;
}
state.commitPendingState(results.leafIndex());
if (results.commitment() !== state.commitment()) throw new Error('state out of sync');
localStore.save(state.toBytes()); // persist after every commit
```

### Backing up keys

The mnemonic recovers every account's keys, so it is the user's backup; don't store it in the clear. To keep one account's keys on a device, or move them, store a password-encrypted DART key file ([`docs/KEY_FILE_FORMAT.md`](docs/KEY_FILE_FORMAT.md)) instead of the mnemonic or the secret keys, in `localStorage` or anywhere else:

```javascript
import { MasterSeed, encryptKeyFile, decryptKeyFile } from '@polymesh/dart-wasm';

const seed = MasterSeed.fromMnemonic(mnemonic);
const keys = seed.deriveAccountKeys(0);
seed.clear();

// About a second and 128 MiB of memory (scrypt N = 2^17): run it in a Web Worker in a browser.
const json = encryptKeyFile(keys, password, 'Treasury', "m/44'/595'/0'/0/0");
saveFile('treasury.dart.json', json); // safe to store: the keys are encrypted

const file = decryptKeyFile(json, password); // throws InvalidPassword for a wrong password
const restored = file.accountKeys();
console.log(file.name(), file.derivationPath(), new Date(file.created()));
file.free(); // the decrypted file holds a copy of the keys: drop it (its keys are zeroed on drop)
```

polkadot.js `jsonDecrypt` opens the file too (the same scrypt and XSalsa20-Poly1305 encryption). `AccountKeys.toSecretKeyHex()` exports the raw private key; treat it like the mnemonic. Call `clear()` on `MasterSeed` and `AccountKeys` objects once they're no longer needed, to zero their secrets, and `free()` on a `DecryptedKeyFile`, which has no `clear()` (its keys are zeroed when it is freed).

### Key Management

#### `generateMnemonic(words?: number): string`
Generates a random BIP-39 mnemonic (English wordlist) of 12, 15, 18, 21 or 24 words (default 24).

#### `AccountKeys`
Represents an account's private keys. Get them from `MasterSeed.deriveAccountKeys`; there is no constructor.

- `toSecretKeyHex(): string` - The private key (`0x` + SCALE `AccountKeys`). Treat it like a seed.
- `AccountKeys.fromSecretKeyHex(hex: string)` - Restore keys from `toSecretKeyHex()` output. Rejects keys whose public keys don't match their secret keys
- `publicKeys(): AccountPublicKeys` - Get corresponding public keys
- `encryptionKeyPair(): EncryptionKeyPair` - Get the encryption key pair, used to decrypt legs as an auditor or mediator
- `accountRegistrationProof(did)` - Generate an `AccountRegistrationProof`
- `accountAssetRegistration(assetId: number, did, counter?: number)` - Generate an `AccountAssetRegistration` (proof and initial `AccountAssetState`). `counter` (0 to 65535, default 0) is the registration's nullifier counter
- `deriveAccountAssetState(assetId: number, did, counter?: number): AccountAssetState` - Re-derive the initial state `accountAssetRegistration` returned, from the keys alone, with no leaf index and no pending state
- `mediatorAffirmationProof(legRef: LegRefLike, legEnc, accept: boolean, check: LegCheck)` - Generate a `MediatorAffirmationProof`: `legRef` and `check` as the leg proofs of `AccountAssetState` take them (see there), and `accept` `true` to affirm the leg, `false` to reject it, a JavaScript `boolean` (a string such as `"true"` or a Polkadot.js `bool` Codec throws `InvalidInput`). Throws `NotMediator` if the keys aren't a mediator of the leg
- `clear()` - Zero the secret keys

#### `MasterSeed`
Derives an account's `AccountKeys` from a BIP-39 mnemonic. This is the only way to create keys.

- `MasterSeed.fromMnemonic(phrase: string, passphrase?: string)` - Create from a BIP-39 mnemonic (checksum validated, NFKD-normalised)
- `MasterSeed.fromBytes(seed: Uint8Array)` - Create from raw seed bytes (at least 32), for tests and advanced hosts
- `deriveAccountKeys(account: number): AccountKeys` - Derive account `account`'s keys (an integer from 0 to 2^31 - 1), at path `m/44'/595'/{account}'/0/0`
- `MasterSeed.DART_KEY_PATH_TEMPLATE` - The path template, `m/44'/595'/{account}'/0/0`
- `clear()` - Zero the seed

#### `AccountPublicKeys`
Represents an account's public keys.

- `new AccountPublicKeys(keys)` - Create from bytes, hex or a JS object
- `fromBytes(bytes: Uint8Array)` - Import from bytes
- `toBytes(): Uint8Array` - Export as bytes
- `accountPublicKey(): AccountPublicKey` - Get account's affirmation public key
- `encryptionPublicKey(): EncryptionPublicKey` - Get encryption public key

### Account State

#### `AccountAssetState`
Represents the confidential state of an account for a specific asset.

- `fromBytes(bytes: Uint8Array)` - Import bytes from `toBytes()`; throws `UnsupportedStateVersion` for bytes saved by a pre-v1 build or with an unknown format version
- `toBytes(): Uint8Array` - Export as versioned bytes: the magic `DWAS`, a format version byte (1), then the SCALE-encoded state and leaf index
- `assetId(): number` - Get the asset ID
- `balance(): bigint` - Get current balance
- `leafIndex(): bigint | undefined` - Get the leaf index in the account tree (`undefined` until set)
- `setLeafIndex(leafIndex: bigint)` - Set the leaf index, e.g. after registering the account for the asset
- `hasPendingState(): boolean` - Whether a generated proof's state change is not yet committed
- `commitPendingState(leafIndex: bigint)` - Commit pending state after on-chain transaction; throws `NoPendingState` if there is none
- `discardPendingState(): boolean` - Drop the pending state (e.g. the transaction failed); `true` if there was one
- `commitment(): string` - The current state's commitment, the account tree leaf the chain stores for it: `0x` + the lowercase hex of the SCALE-encoded `AccountStateCommitment` (32 bytes)
- `nullifier(): string` - The current state's nullifier, which the chain records when a proof spends the state, encoded the same way
- `pendingCommitment(): string | undefined` - The pending state's commitment, the leaf the chain inserts if the last proof's transaction succeeds; `undefined` if there is no pending state
- `counter(): number` - The pending-transaction counter: legs this account affirmed (as sender or receiver) that are not yet claimed, counter-updated or reverted
- `toJson(): string` - The public values only, no secrets: `{"assetId", "balance" (decimal string), "counter", "leafIndex" (decimal string or null), "commitment", "nullifier", "hasPendingState"}`. It contains no key material, but links the account to its on-chain leaf and its next transaction's nullifier, and shows the confidential balance; don't send it to telemetry or logs
- `upcomingNullifiers(count: number): string[]` - The nullifiers this state and the next `count - 1` states will publish (`count` from 1 to 256); entry 0 is `nullifier()`. Used to recover a lost state
- `applyObservedTransition(t: ObservedTransition)` - Replay one update observed on chain, `{ kind, amount?, newCommitment, leafIndex }`; accepted only if the new commitment matches exactly, otherwise throws `CommitmentMismatch` and changes nothing. Used to recover a lost state, or to resync a pending state whose transaction landed
- `assetMintingProof(keys, path, did, amount)` - Generate the proof that mints to this state
- `senderAffirmationProof`, `receiverAffirmationProof`, `receiverClaimProof`, `senderCounterUpdateProof`, `senderRevertAffirmationProof`, `receiverRevertAffirmationProof`, `instantSenderAffirmationProof`, `instantReceiverAffirmationProof` - Generate the leg proofs that update this state. Each takes `(keys, path, legRef: LegRefLike, legEnc, check: LegCheck)`: `legRef` is the leg, `{ settlementRef, legId }`, such as a proof's `legRef()` (`settlementRef` may also be a `Uint8Array`); `check` is `{ assetId, amount? }`, the asset the leg must be of (`AssetMismatch` otherwise) and, if given, its amount (`AmountMismatch` otherwise). Both must be plain objects; a bad one, or a bad field, throws `InvalidInput` before the leg is decrypted

#### Recovering state

A host that has lost its local `AccountAssetState` can rebuild it from the keys. The first step is `keys.deriveAccountAssetState(assetId, did, counter?)`, which returns the state the registration created; find its `commitment()` on chain and set the leaf index with `setLeafIndex`. Next, `state.upcomingNullifiers(count)` computes the nullifiers the account's next states will publish: they depend only on the keys and the registration, so the host can look the chain's state updates up by nullifier before it knows anything else about the account's history. Then it replays each update it finds, in order, with `state.applyObservedTransition({ kind, amount, newCommitment, leafIndex })`: `kind` is the indexer's `ConfidentialAccountStateUpdateKind`, `amount` the minted amount or the decrypted leg amount (left out for `ReceiverAffirmation`, `SenderUpdateCounter` and `ReceiverRevertAffirmation`), and `newCommitment` and `leafIndex` the leaf the update inserted. `leafIndex` must be a `bigint`: indexer IDs usually arrive as strings, so wrap them with `BigInt(...)`. The state accepts an update only if it reproduces that leaf exactly, so the recovered state (balance, counter and randomness) is verified: a wrong indexer can stop recovery with `CommitmentMismatch` but can't make the host adopt a wrong state. The leaf index is not verified; it is taken as given, and `toBytes()` saves it. A wrong leaf index can't move funds (the next proof would fail), but check it before persisting, as below. [`docs/RECOVERY.md`](docs/RECOVERY.md) walks through the whole loop in JavaScript. The design behind it is the recovery design (`docs/ACCOUNT_STATE_RECOVERY.md` in the `confidential-assets-ui` repository, sections 1.4, 2 and 3).

When no update matches the next nullifier, finish with the design's steps 5 and 6:

- Step 5: confirm the final `state.nullifier()` is unspent on chain (if the indexer is behind the chain, wait and retry), and check that the chain's account leaf at `state.leafIndex()` equals `state.commitment()`. Only then persist the state with `toBytes()`.
- Step 6: for incoming legs the account hasn't acted on yet, which left no update under its nullifiers, scan the open legs with `SettlementLegEncrypted.identifyRole(keys)`, and `tryDecrypt` only the legs it is a party to.

The indexer must store, and the host must compare, nullifiers and commitments in the canonical form: `0x` followed by lowercase hex, as `tests/vectors/recovery-v1.json` shows and as `upcomingNullifiers`, `nullifier()` and `commitment()` return them. The host-side lookups are plain string comparisons, so `0xAB…` or a bare `ab…` won't match.

Asking an indexer or RPC node for exact nullifiers tells its operator which updates, and which future transactions, are yours. Against a service you don't run, fetch whole buckets instead: `nullifierPrefix(nullifier): number` gives a nullifier's 16-bit bucket, the first two bytes of its 32-byte encoding read big-endian (the first four hex digits after `0x`). It accepts `0x`, `0X` or bare hex in either case. `tests/vectors/recovery-v1.json` pins the nullifiers, prefixes and commitments of five derived states, for indexers to test against.

### Asset Management

#### `AssetState`
Represents a confidential asset's state, including mediators and auditors.

- `new AssetState(assetId: number, keys, frozen?: boolean)` - Create from the chain's `confidentialAssets.keys(assetId)` and `confidentialAssets.assetFrozen(assetId)` values
  - `keys` is the SCALE bytes of that value (`Uint8Array` or hex string), or an object `{ encKeys: [...], mediators: [...] }` of hex strings, where `encKeys` are the auditor and mediator encryption public keys and `mediators` are the mediators' account public keys
  - `frozen` must be a JavaScript `boolean`, or `null`/`undefined` for `false` (the default). Pass `(await api.query.confidentialAssets.assetFrozen(assetId)).isSome`, not the Codec itself: a Codec, `"false"` or `0` throws `InvalidInput`. `PolymeshClient.getAssetState(assetId)` reads it from the chain
- `fromBytes(bytes: Uint8Array)` - Import from SCALE-encoded bytes
- `toBytes(): Uint8Array` - Export as SCALE-encoded bytes
- `assetId(): number` - Get asset ID
- `isFrozen(): boolean` - Whether the asset is frozen. The chain rejects new settlements for a frozen asset
- `mediatorCount(): number` - Get number of mediators
- `encryptionKeyCount(): number` - Get number of encryption keys (auditors and mediators)

### Settlement Operations

#### `SettlementBuilder`
Builds a confidential settlement with multiple transfer legs.

- `new SettlementBuilder(memo: string|Uint8Array, blockNumber: number, assetTreeRoot: AssetTreeRoot)` - Create builder
- `addLeg(leg: LegBuilder)` - Add a transfer leg
- `addAssetPath(assetId: number, path: AssetLeafPath)` - Add asset curve tree path (once per asset)
- `build(): SettlementProof` - Generate the settlement proof

Take the block, the root and each asset's path from one `AssetLeafPathAndRoot`: `new SettlementBuilder(memo, p.rootBlock(), p.root())`, then `addAssetPath(assetId, p.path())`. For several assets, read `getLastBlockNumber()` once and pass it to each asset's `getLeafPathAndRoot`, so every path ends at the same root.

#### `LegBuilder`
Represents a single transfer leg in a settlement.

- `new LegBuilder(sender: AccountPublicKeys, receiver: AccountPublicKeys, assetState: AssetState, amount: BalanceLike)` - Create leg (pass the amount as a `bigint`, e.g. `250n`)
- Handles encryption of transfer details for mediators and auditors

#### `SettlementProof`
The zero-knowledge proof for a settlement.

- `fromBytes(bytes: Uint8Array)` - Import from bytes
- `toBytes(): Uint8Array` - Export as bytes
- `encryptedLegs(): SettlementLegsEncrypted` - Get the encrypted legs
- `legCount(): number`, `memo(): Uint8Array`, `memoText(): string | undefined` (the memo if it is UTF-8), `rootBlock(): number`

#### `SettlementLegEncrypted` / `SettlementLegsEncrypted`
An encrypted settlement leg, and all encrypted legs of a settlement.

- `tryDecrypt(keys: AccountKeys)` - Decrypt as the sender or receiver
- `SettlementLegEncrypted.identifyRole(keys: AccountKeys): "Sender" | "Receiver" | undefined` - Whether the account is the leg's sender or receiver, without decrypting the amount; `"Sender"` when it is both (a self-transfer). Throws `DecodeFailed` for a malformed leg, where `tryDecrypt` returns `undefined`: catch errors per leg when scanning
- `SettlementLegEncrypted.mediatorIndex(encryptionKey: EncryptionKeyPair, affirmationKey: AccountPublicKey): number | undefined` - The account's mediator index in the leg, without decrypting it: the index the chain records its affirmation under (`legAffirmationStatus(settlementRef, legId, { Mediator: index })`), or `undefined` if it isn't a mediator of the leg. Throws `DecodeFailed` for a malformed leg
- `SettlementLegEncrypted.tryDecryptAsMediatorOrAuditor(keys: EncryptionKeyPair, options?: DecryptOptions): SettlementLeg | undefined` - Decrypt as an auditor or mediator
- `SettlementLegsEncrypted.tryDecryptAsMediatorOrAuditor(keys: EncryptionKeyPair, options?: DecryptOptions): SettlementLegs` - Same, for all legs

`DecryptOptions` is `{ affirmationKey?, maxAssetId?, maxAmount? }`. Without `affirmationKey`, the decrypted role is `Auditor`. A mediator passes its account public key (`AccountPublicKey`, hex string or `Uint8Array`) to be identified as `Mediator`. `maxAmount` (a `BalanceLike`, such as the asset's total supply) bounds the decryption time. `undefined` means the key can't decrypt the leg; a leg the key decrypts with an amount over `maxAmount` throws `AmountMismatch`, and one with an asset ID over `maxAssetId` throws `AssetMismatch`. `maxAssetId` is a validity bound, not a speed-up: it checks the leg's asset ID, but it does not shorten decryption of legs the key can't decrypt, which are searched over every asset ID to tell `AssetMismatch` from not a party.

The bounds of `SettlementLegsEncrypted.tryDecryptAsMediatorOrAuditor` apply to every leg, whatever its asset, and an error on one leg throws for the whole call. For legs of several assets (one auditor or mediator key covering two assets), pass bounds that hold for all of them, such as the largest total supply among those assets, or leave `maxAmount` out, or decrypt per leg with `getLeg(index)`.

```javascript
const legs = settlementLegs.tryDecryptAsMediatorOrAuditor(mediatorKeys.encryptionKeyPair(), {
  affirmationKey: mediatorKeys.publicKeys().accountPublicKey(),
  // Every leg is checked against it: the largest total supply among the legs' assets.
  maxAmount: largestTotalSupply,
});
for (let i = 0; i < legs.legCount(); i++) {
  const leg = legs.getLeg(i);
  if (leg === undefined) continue; // this key can't decrypt leg i
  // role is 'Mediator' (roleIndex: the index the chain records the affirmation under)
  // or 'Auditor' (roleIndex: the asset encryption key's index).
  console.log(i, leg.role, leg.roleIndex, leg.assetId, leg.amount); // amount is a bigint
}
```

A decrypted `SettlementLeg` has readonly fields: `role` (`"Sender"`, `"Receiver"`, `"Mediator"` or `"Auditor"`), `roleIndex` (`number` for a mediator or auditor, otherwise `undefined`), `sender` and `receiver` (`EncryptionPublicKey`), `assetId` (`number`) and `amount` (`bigint`).

#### Proof Types

Every proof type, `SettlementProof`, `SettlementLegsEncrypted`, `SettlementLegEncrypted`, `AssetState`, `AccountPublicKeys`, `AccountPublicKey`, `EncryptionPublicKey`, the three `*LeafPathAndRoot` types, `AssetLeafPath` and `AssetTreeRoot` support:
- `fromBytes(bytes: Uint8Array)` - Import the exact SCALE encoding; trailing data throws `TrailingBytes`
- `toBytes(): Uint8Array` - Export as SCALE bytes
- `fromHex(hex: string)` - Import from hex, with a `0x` or `0X` prefix or none, digits in either case
- `toHex(): string` - Export as `0x` + lowercase hex of `toBytes()`

`AccountAssetState` has only `toBytes` and `fromBytes` (its own versioned format, see above), and `MasterSeed` only `fromBytes`. `SettlementLegEncrypted.fromBareHex(hex)` reads the hex of a leg's bare payload, without the SCALE length prefix, as Polkadot.js `Bytes.toHex()` and indexers give it.

Available proofs:
- `AccountRegistrationProof` - Register account keys on-chain
- `AccountAssetRegistrationProof` - Register account for a specific asset
- `BatchedAccountAssetRegistrationProof` - Register accounts for assets in one batch
- `AssetMintingProof` - Mint tokens of a confidential asset
- `SenderAffirmationProof` - Sender affirmation for a settlement leg
- `ReceiverAffirmationProof` - Receiver affirmation for a settlement leg
- `ReceiverClaimProof` - Claim received tokens
- `SenderCounterUpdateProof` - Finish the sender's side of an executed leg it affirmed the ordinary way: takes away the pending-transaction count the affirmation added. Submit it with `PolymeshSigner.senderCounterUpdate(proof)`
- `SenderRevertAffirmationProof` - Revert a sender's affirmation and take the leg amount back; allowed while the settlement is pending (this rejects the settlement) or after it was rejected, not once it has executed (update the counter instead). Submit it with `PolymeshSigner.senderRevert(proof)`. See [Revert refusals](#revert-refusals)
- `ReceiverRevertAffirmationProof` - Revert a receiver's affirmation; allowed while the settlement is pending (this rejects the settlement) or after it was rejected, not once it has executed (claim instead). Submit it with `PolymeshSigner.receiverRevert(proof)`, or as the `confidentialAssets.receiverRevertAffirmation` extrinsic with Polkadot.js (`proof.toHex()`). See [Revert refusals](#revert-refusals)
- `InstantSenderAffirmationProof`, `InstantReceiverAffirmationProof` - Affirm a leg and send or receive its amount at once, with no counter update or claim after; accepted only as the settlement's last pending affirmation (every other party, mediators included, has affirmed), which executes the settlement; otherwise the chain refuses it with `NotLastPendingAffirmation`, and the fee is still paid. Settling a whole settlement in one transaction (the chain's `executeInstantSettlement`) is not in this release. Check before building: `api.query.confidentialAssets.settlementPendingAffirmations(settlementRef)` must be `1` and `legAffirmationStatus(settlementRef, legId, 'Sender' | 'Receiver')` must be `Pending` (a snapshot: another party can still reject the settlement first). Submit it with `PolymeshSigner.instantSenderAffirmation(proof)` or `instantReceiverAffirmation(proof)`, or as the `confidentialAssets.instantSenderAffirmation` or `instantReceiverAffirmation` extrinsic with Polkadot.js (`proof.toHex()`)
- `MediatorAffirmationProof` - Mediator affirmation for a settlement
- `SettlementProof` - Complete settlement with multiple legs

After a settlement executes, each sender and receiver that affirmed the ordinary way finishes its side of each leg: the receiver claims (`ReceiverClaimProof`) and the sender updates its counter (`SenderCounterUpdateProof`); an instant affirmation needs neither. The chain finalizes the settlement, and prunes its storage, only once every party has finished, and an unfinished party's `counter()` stays raised.

#### Revert refusals

The library can't see a settlement's or a leg's status, so a revert the chain will refuse still builds a proof and leaves a pending state: call `discardPendingState()` when the chain refuses it. Polymesh v8.2.1 refuses `senderRevertAffirmation` and `receiverRevertAffirmation` with:

| Dispatch error | When |
|---|---|
| `SettlementAlreadyExecuted` | The settlement is neither pending nor rejected: it has executed (the sender updates its counter, the receiver claims instead), or it was rejected and has since been finalized |
| `AlreadyFinalized` | This account already reverted the leg, or affirmed it with an instant affirmation |
| `InvalidAffirmationStatusTransition` | This account never affirmed the leg |
| `LegNotFound` | The settlement has no leg `legId` |
| `SettlementNotFound` | No settlement has that reference |
| `NullifierAlreadyUsed` | The account state was already spent: resync it (see [Recovering state](#recovering-state)) |
| `CurveTreeRootNotFound` | The path's account tree root is missing or expired: rebuild the proof with a fresh path |
| `InvalidProof` | The proof doesn't verify |

`AlreadyRejected` doesn't occur for a revert, although the pallet's documentation lists it: the chain sets a rejected status only on a mediator that rejects a leg, never on the sender or the receiver. With `PolymeshSigner`, each refusal is a `TransactionRefused` error whose `dispatchError` is the name above with its pallet, such as `ConfidentialAssets.SettlementAlreadyExecuted`; its message is `Failed to process sender revert transaction: refused by the chain in block 0x...: ConfidentialAssets.SettlementAlreadyExecuted (...)` (or `receiver revert`).

The proofs that update an account state (`AssetMintingProof`, `SenderAffirmationProof`, `ReceiverAffirmationProof`, `ReceiverClaimProof`, `SenderCounterUpdateProof`, `SenderRevertAffirmationProof`, `ReceiverRevertAffirmationProof`, `InstantSenderAffirmationProof`, `InstantReceiverAffirmationProof`) also say what update they make, so a host can find a submitted proof's `AccountStateUpdated` event or indexer row: `nullifier()` (the spent state's nullifier, to match on), `updatedCommitment()` (the new leaf, to check before committing its leaf index), `rootBlock()` (the account tree root's block), `legRef()` (`{ settlementRef, legId }`, which the leg proof builders take back as their `legRef`; `undefined` for minting) and `updateKind()` (the `TransitionKind`, as `applyObservedTransition` takes it).

## Examples

See the `examples/` directory for complete working examples. `npm run examples:check` type-checks every one against the built `.d.ts` (see [Testing](#testing)).
- `basic-keys.html` (script in `web/basic-keys.js`) - Key generation and an encrypted key backup in the browser
- `node-example-typescript.ts` - The QUICKSTART TypeScript program, for the Node.js build (no `init`)
- `node-example-keys.js` - Key generation, an encrypted key backup, asset state and registration proofs, no chain needed
- `node-example.js` - Single-leg settlement with PolymeshClient: mint, affirm, claim, counter update, committing or discarding each pending state
- `node-example-multi-leg.js` - Multi-leg settlement with a mediator, which decrypts the legs with its `affirmationKey` and affirms them
- `node-example-instant-and-revert.js` - Instant sender and receiver affirmations, a receiver revert and a sender counter update
- `node-example-instant.js` - Instant settlement: every party's affirmation bundled with `InstantSettlementProofBuilder` and settled in one `executeInstantSettlement` transaction
- `node-example-account-leaf-path-and-root.js`, `node-example-asset-leaf-path-and-root.js` - Curve tree leaf paths

[`docs/RECOVERY.md`](docs/RECOVERY.md) walks through recovering a lost account state.

## Using with Polkadot.js (Without PolymeshClient)

For most production use cases, you'll want to use Polkadot.js for chain queries and transactions. Here's how to integrate:

```javascript
import { ApiPromise, WsProvider, Keyring } from '@polkadot/api';
import { 
  AssetState,
  MasterSeed
} from '@polymesh/dart-wasm';

// Connect to chain using Polkadot.js
const provider = new WsProvider('ws://localhost:9944');
const api = await ApiPromise.create({ provider });
const signer = new Keyring({ type: 'sr25519' }).addFromUri('//Alice');

// Derive DART keys for confidential transactions from the user's BIP-39 mnemonic
const dartKeys = MasterSeed.fromMnemonic(mnemonic).deriveAccountKeys(0);
const publicKeys = dartKeys.publicKeys();

// Query asset state from chain
const assetId = 1;
const assetKeys = await api.query.confidentialAssets.keys(assetId);
const frozen = await api.query.confidentialAssets.assetFrozen(assetId);
const assetState = new AssetState(assetId, assetKeys.unwrap().toU8a(), frozen.isSome);

// Generate proof for registration
const accountDid = '0x1234...'; // Your account DID
const registration = dartKeys.accountAssetRegistration(assetId, accountDid);

// Submit transaction using Polkadot.js
const extrinsic = api.tx.confidentialAssets.registerAccountAssets(
  registration.batchedProof().toBytes()
);
const hash = await extrinsic.signAndSend(signer);
console.log('Transaction hash:', hash);

// Once the transaction is in a block, read the leaf index from its
// `confidentialAssets.AccountStateUpdated` event. A registration has no pending state:
const accountState = registration.accountAssetState();
accountState.setLeafIndex(BigInt(leafIndexFromEvent.toString())); // a bigint, not a Codec
```

## License

GPL-3.0

## Links

- [Polymesh Website](https://polymesh.network)
- [GitHub Repository](https://github.com/PolymeshAssociation/confidential-assets-wasm)
- [polymesh-dart](https://github.com/PolymeshAssociation/polymesh-dart) (the DART library)
- [P-DART Paper](https://assets.polymesh.network/P-DART-v1.pdf)
