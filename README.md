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

## Key Concepts

### On-Chain Integration is Optional

This library focuses on **zero-knowledge proof generation** for confidential transactions. You have two options for chain integration:

**Option 1: Use Polkadot.js (Recommended for most developers)**
- Use Polkadot.js to query chain state and submit transactions
- Use `polymesh-dart-wasm` to generate proofs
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

### Browser (ES Modules)

```javascript
import init, { MasterSeed, generateMnemonic } from '@polymesh/dart-wasm';

// Initialize the WASM module
await init();

// Generate a BIP-39 mnemonic; the user backs it up
const mnemonic = generateMnemonic();

// Derive account 0's keys from the mnemonic
const accountKeys = MasterSeed.fromMnemonic(mnemonic).deriveAccountKeys(0);

// Get public keys
const publicKeys = accountKeys.publicKeys();
console.log('Public keys:', publicKeys.toJson());
```

### Node.js

```javascript
const { MasterSeed, generateMnemonic } = require('@polymesh/dart-wasm');

// Several accounts from one BIP-39 mnemonic
const masterSeed = MasterSeed.fromMnemonic(generateMnemonic());
const accountKeys = masterSeed.deriveAccountKeys(0);
const account1 = masterSeed.deriveAccountKeys(1);
const publicKeys = accountKeys.publicKeys();

console.log('Account public key:', publicKeys.accountPublicKey().toJson());
console.log('Encryption public key:', publicKeys.encryptionPublicKey().toJson());
```

### TypeScript

```typescript
import init, { 
  AccountKeys, 
  AccountPublicKeys,
  AssetState,
  MasterSeed,
  generateMnemonic
} from '@polymesh/dart-wasm';

await init();

// Generate keys with full type safety
const mnemonic: string = generateMnemonic();
const keys: AccountKeys = MasterSeed.fromMnemonic(mnemonic).deriveAccountKeys(0);
const pubKeys: AccountPublicKeys = keys.publicKeys();
```

## Building from Source

### Prerequisites

- Rust (latest stable) with the `wasm32-unknown-unknown` target (`rustup target add wasm32-unknown-unknown`)
- wasm-pack (`cargo install wasm-pack`)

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

`npm test` runs the native tests (`npm run test:native`) and the wasm tests in Node.js (`npm run test:wasm`, which is `wasm-pack test --node --release`). `npm run lint` runs rustfmt and clippy, and `npm run check:bindings`, after `./build.sh`, fails if an exported JS binding has no wasm test and isn't in `scripts/binding-coverage-allow.json` (its header comment gives the matching rules). `npm run test:scripts` tests that check against its fixtures. For the client: `npm run test:native:client` runs the native tests with `polymesh-client`, `npm run test:wasm:client` its wasm tests (`tests/wasm_client.rs`), and `npm run check:bindings:client`, after `npm run build:node:client` (a Node.js build with `dev-helpers`, in `pkg-node-client/`), runs the binding check over the client's bindings too, with `scripts/binding-coverage-allow-client.json`, which gives the reason each untested client binding is exempt (most need a live node).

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

2. Build the package with `PolymeshClient` and the development-chain helpers the examples use (`onboardSigner`, `onboardConfidentialRoles`; the `dev-helpers` feature):

   ```bash
   FEATURES=dev-helpers ./build_with_rust_client.sh
   ```

3. Install the WebSocket dependency the examples load, and run them:

   ```bash
   npm install --no-save ws
   ```

   ```bash
   node examples/node-example.js
   ```

   ```bash
   node examples/node-example-multi-leg.js
   ```

   ```bash
   node examples/node-example-instant.js
   ```

The examples onboard their own identities and role claims, using Alice as the trusted claim issuer. `examples/node-example-keys.js` needs no chain.

## API Documentation

The generated `polymesh_dart_wasm.d.ts` in each built package is the complete reference. This section covers the main types.

### Key Management

#### `generateMnemonic(words?: number): string`
Generates a random BIP-39 mnemonic (English wordlist) of 12, 15, 18, 21 or 24 words (default 24).

#### `AccountKeys`
Represents an account's private keys. Get them from `MasterSeed.deriveAccountKeys`; there is no constructor.

- `toSecretKeyHex(): string` - The private key (`0x` + SCALE `AccountKeys`). Treat it like a seed.
- `AccountKeys.fromSecretKeyHex(hex: string)` - Restore keys from `toSecretKeyHex()` output. Rejects keys whose public keys don't match their secret keys
- `publicKeys(): AccountPublicKeys` - Get corresponding public keys
- `encryptionKeyPair(): EncryptionKeyPair` - Get the encryption key pair, used to decrypt legs as an auditor or mediator
- `registerAccountProof(did)` - Generate an `AccountRegistrationProof`
- `registerAccountAssetProof(assetId: number, did, counter?: number)` - Generate an `AccountAssetRegistration` (proof and initial `AccountAssetState`). `counter` (0 to 65535, default 0) is the registration's nullifier counter
- `deriveAccountAssetState(assetId: number, did, counter?: number): AccountAssetState` - Re-derive the initial state `registerAccountAssetProof` returned, from the keys alone, with no leaf index and no pending state
- `mediatorAffirmationProof(settlementRef, legId, legEnc, accept, assetId, amount)` - Generate a `MediatorAffirmationProof`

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
- `assetMintingProof`, `senderAffirmProof`, `receiverAffirmProof`, `receiverClaimProof`, `senderCounterUpdateProof`, `senderRevertProof`, `receiverRevertProof`, `instantSenderAffirmProof`, `instantReceiverAffirmProof` - Generate the proofs that update this state

#### Recovering state

A host that has lost its local `AccountAssetState` can rebuild it from the keys. The first step is `keys.deriveAccountAssetState(assetId, did, counter?)`, which returns the state the registration created; find its `commitment()` on chain and set the leaf index with `setLeafIndex`. Next, `state.upcomingNullifiers(count)` computes the nullifiers the account's next states will publish: they depend only on the keys and the registration, so the host can look the chain's state updates up by nullifier before it knows anything else about the account's history. Then it replays each update it finds, in order, with `state.applyObservedTransition({ kind, amount, newCommitment, leafIndex })`: `kind` is the indexer's `ConfidentialAccountStateUpdateKind`, `amount` the minted amount or the decrypted leg amount (left out for `ReceiverAffirmation`, `SenderUpdateCounter` and `ReceiverRevertAffirmation`), and `newCommitment` and `leafIndex` the leaf the update inserted. `leafIndex` must be a `bigint`: indexer IDs usually arrive as strings, so wrap them with `BigInt(...)`. The state accepts an update only if it reproduces that leaf exactly, so the recovered state (balance, counter and randomness) is verified: a wrong indexer can stop recovery with `CommitmentMismatch` but can't make the host adopt a wrong state. The leaf index is not verified; it is taken as given, and `toBytes()` saves it. A wrong leaf index can't move funds (the next proof would fail), but check it before persisting, as below. The full procedure (looking up the updates and replaying them) is in the recovery design (`docs/ACCOUNT_STATE_RECOVERY.md` in the `confidential-assets-ui` repository, sections 1.4, 2 and 3).

When no update matches the next nullifier, finish with the design's steps 5 and 6:

- Step 5: confirm the final `state.nullifier()` is unspent on chain (if the indexer is behind the chain, wait and retry), and check that the chain's account leaf at `state.leafIndex()` equals `state.commitment()`. Only then persist the state with `toBytes()`.
- Step 6: for incoming legs the account hasn't acted on yet, which left no update under its nullifiers, scan the open legs with `SettlementLegEncrypted.identifyRole(keys)`, and `tryDecrypt` only the legs it is a party to.

The indexer must store, and the host must compare, nullifiers and commitments in the canonical form: `0x` followed by lowercase hex, as `tests/vectors/recovery-v1.json` shows and as `upcomingNullifiers`, `nullifier()` and `commitment()` return them. The host-side lookups are plain string comparisons, so `0xAB…` or a bare `ab…` won't match.

Asking an indexer or RPC node for exact nullifiers tells its operator which updates, and which future transactions, are yours. Against a service you don't run, fetch whole buckets instead: `nullifierPrefix(nullifier): number` gives a nullifier's 16-bit bucket, the first two bytes of its 32-byte encoding read big-endian (the first four hex digits after `0x`). It accepts `0x`, `0X` or bare hex in either case. `tests/vectors/recovery-v1.json` pins the nullifiers, prefixes and commitments of five derived states, for indexers to test against.

### Asset Management

#### `AssetState`
Represents a confidential asset's state, including mediators and auditors.

- `new AssetState(assetId: number, keys, frozen?: boolean)` - Create from the chain's `confidentialAssets.keys(assetId)` and `confidentialAssets.assetFrozen(assetId)` values
  - `keys` is the SCALE bytes of that value (`Uint8Array` or hex string), or an object `{ encKeys: [...], mediators: [...] }` of hex strings or bytes, where `encKeys` are the auditor and mediator encryption public keys and `mediators` are the mediators' account public keys
  - `frozen` defaults to `false`. `PolymeshClient.getAssetState(assetId)` reads it from the chain
- `fromBytes(bytes: Uint8Array)` - Import from SCALE-encoded bytes
- `toBytes(): Uint8Array` - Export as SCALE-encoded bytes
- `assetId(): number` - Get asset ID
- `isFrozen(): boolean` - Whether the asset is frozen. The chain rejects new settlements for a frozen asset
- `mediatorCount(): number` - Get number of mediators
- `auditorCount(): number` - Get number of encryption keys (auditors and mediators)

### Settlement Operations

#### `SettlementBuilder`
Builds a confidential settlement with multiple transfer legs.

- `new SettlementBuilder(memo: string|Uint8Array, blockNumber: number, assetTreeRoot: AssetTreeRoot)` - Create builder
- `addLeg(leg: LegBuilder)` - Add a transfer leg
- `addAssetPath(assetId: number, path: AssetLeafPath)` - Add asset curve tree path (once per asset)
- `build(): SettlementProof` - Generate the settlement proof

#### `LegBuilder`
Represents a single transfer leg in a settlement.

- `new LegBuilder(sender: AccountPublicKeys, receiver: AccountPublicKeys, assetState: AssetState, amount: bigint)` - Create leg
- Handles encryption of transfer details for mediators and auditors

#### `SettlementProof`
The zero-knowledge proof for a settlement.

- `fromBytes(bytes: Uint8Array)` - Import from bytes
- `toBytes(): Uint8Array` - Export as bytes
- `getEncryptedLegs(): SettlementLegsEncrypted` - Get the encrypted legs
- `getLegCount(): number`, `getMemo(): Uint8Array`, `getMemoText(): string | undefined` (the memo if it is UTF-8), `getBlockNumber(): number`

#### `SettlementLegEncrypted` / `SettlementLegsEncrypted`
An encrypted settlement leg, and all encrypted legs of a settlement.

- `tryDecrypt(keys: AccountKeys)` - Decrypt as the sender or receiver
- `SettlementLegEncrypted.identifyRole(keys: AccountKeys): "Sender" | "Receiver" | undefined` - Whether the account is the leg's sender or receiver, without decrypting the amount; `"Sender"` when it is both (a self-transfer). Throws `DecodeFailed` for a malformed leg, where `tryDecrypt` returns `undefined`: catch errors per leg when scanning
- `SettlementLegEncrypted.tryDecryptAsMediatorOrAuditor(encryptionKey: EncryptionKeyPair, maxAssetId?, affirmationKey?, maxAmount?)` - Decrypt as an auditor or mediator
- `SettlementLegsEncrypted.tryDecryptAsMediatorOrAuditor(encryptionKey: EncryptionKeyPair, affirmationKey?, maxAmount?)` - Same, for all legs

Without `affirmationKey`, the decrypted role is `Auditor`. A mediator passes its account public key (`AccountPublicKey`, hex string or `Uint8Array`) to be identified as `Mediator`:

```javascript
const legs = settlementLegs.tryDecryptAsMediatorOrAuditor(
  mediatorKeys.encryptionKeyPair(),
  mediatorKeys.publicKeys().accountPublicKey(),
);
```

#### Proof Types

All proof types support:
- `fromBytes(bytes: Uint8Array)` - Import from bytes
- `toBytes(): Uint8Array` - Export as bytes

All except `AccountRegistrationProof`, `BatchedAccountAssetRegistrationProof` and `SettlementProof` also support:
- `fromHex(hex: string)` - Import from hex
- `toHex(): string` - Export as hex

Available proofs:
- `AccountRegistrationProof` - Register account keys on-chain
- `AccountAssetRegistrationProof` - Register account for a specific asset
- `BatchedAccountAssetRegistrationProof` - Register accounts for assets in one batch
- `AssetMintingProof` - Mint tokens of a confidential asset
- `SenderAffirmationProof` - Sender affirmation for a settlement leg
- `ReceiverAffirmationProof` - Receiver affirmation for a settlement leg
- `ReceiverClaimProof` - Claim received tokens
- `SenderCounterUpdateProof` - Update sender's counter after transaction
- `SenderRevertAffirmationProof` - Revert a sender's affirmation and take the leg amount back; allowed while the settlement is pending (this rejects the settlement) or after it was rejected, not once it has executed (update the counter instead). Submit it with `PolymeshSigner.senderRevert(proof)`
- `ReceiverRevertAffirmationProof` - Revert a receiver's affirmation; allowed while the settlement is pending (this rejects the settlement) or after it was rejected, not once it has executed (claim instead). Submit it with `PolymeshSigner.receiverRevert(proof)`, or as the `confidentialAssets.receiverRevertAffirmation` extrinsic with Polkadot.js (`proof.toHex()`)
- `InstantSenderAffirmationProof`, `InstantReceiverAffirmationProof` - Affirm a leg and send or receive its amount at once, with no counter update or claim after; accepted only as the settlement's last pending affirmation (every other party, mediators included, has affirmed), which executes the settlement; otherwise the chain refuses it with `NotLastPendingAffirmation`, and the fee is still paid. Check before building: `api.query.confidentialAssets.settlementPendingAffirmations(settlementRef)` must be `1` and `legAffirmationStatus(settlementRef, legId, 'Sender' | 'Receiver')` must be `Pending` (a snapshot: another party can still reject the settlement first). Submit it with `PolymeshSigner.instantSenderAffirmation(proof)` or `instantReceiverAffirmation(proof)`, or as the `confidentialAssets.instantSenderAffirmation` or `instantReceiverAffirmation` extrinsic with Polkadot.js (`proof.toHex()`)
- `MediatorAffirmationProof` - Mediator affirmation for a settlement
- `SettlementProof` - Complete settlement with multiple legs

The proofs that update an account state (`AssetMintingProof`, `SenderAffirmationProof`, `ReceiverAffirmationProof`, `ReceiverClaimProof`, `SenderCounterUpdateProof`, `SenderRevertAffirmationProof`, `ReceiverRevertAffirmationProof`, `InstantSenderAffirmationProof`, `InstantReceiverAffirmationProof`) also say what update they make, so a host can find a submitted proof's `AccountStateUpdated` event or indexer row: `nullifier()` (the spent state's nullifier, to match on), `updatedCommitment()` (the new leaf, to check before committing its leaf index), `rootBlock()` (the account tree root's block), `legRef()` (`{ settlementRef, legId }`, `undefined` for minting) and `updateKind()` (the `TransitionKind`, as `applyObservedTransition` takes it).

## Examples

See the `examples/` directory for complete working examples:
- `basic-keys.html` - Key generation and management in the browser
- `node-example-keys.js` - Key generation, asset state and registration proofs, no chain needed
- `node-example.js` - Single-leg settlement with PolymeshClient
- `node-example-multi-leg.js` - Multi-leg settlement with PolymeshClient
- `node-example-instant.js` - Instant settlement, created and settled in one transaction, with PolymeshClient
- `node-example-account-leaf-path-and-root.js`, `node-example-asset-leaf-path-and-root.js` - Curve tree leaf paths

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
const registration = dartKeys.registerAccountAssetProof(assetId, accountDid);

// Submit transaction using Polkadot.js
const extrinsic = api.tx.confidentialAssets.registerAccountAssets(
  registration.getBatchedProofBytes()
);
const hash = await extrinsic.signAndSend(signer);
console.log('Transaction hash:', hash);
```

## License

GPL-3.0

## Links

- [Polymesh Website](https://polymesh.network)
- [GitHub Repository](https://github.com/PolymeshAssociation/polymesh-dart)
- [P-DART Paper](https://assets.polymesh.network/P-DART-v1.pdf)
