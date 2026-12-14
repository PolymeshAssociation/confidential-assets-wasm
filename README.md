# Polymesh DART WASM

WebAssembly bindings for Polymesh DART (Decentralized, Anonymous and Regulation-Friendly Tokenization).

This package provides JavaScript/TypeScript bindings for the Polymesh DART protocol, enabling privacy-preserving asset transfers with zero-knowledge proofs in web browsers and Node.js environments.

This release targets [`polymesh-dart` 1.1.0](https://github.com/PolymeshAssociation/polymesh-dart/tree/dart-v1.1.0) (the `dart-v1.1.0` branch; `Cargo.lock` holds the exact commit) and a chain running the DART v1 confidential-assets pallet. See [MIGRATION.md](MIGRATION.md) for the changes from the DART v0.1 release.

The library builds keys, proofs and account states; it doesn't talk to the chain. Query the chain and submit the proofs with any chain client, such as Polkadot.js (see [Chain clients](#chain-clients)).

**Start here:** [QUICKSTART.md](QUICKSTART.md) has the first programs and the flow of one transaction from keys to a committed state. This page holds the rules every integration must follow. The generated TypeScript declarations are the per-method reference (see [API reference](#api-reference)).

## Installation

```bash
npm install @polymesh/dart-wasm
```

`latest` is the newest stable release. Betas, including every release before 1.0.0, install with the `beta` tag: `npm install @polymesh/dart-wasm@beta` (until 1.0.0, `latest` is an empty placeholder).

The package needs Node.js 22 or later. It holds three builds of the same library, with the same API. The import path picks the build:

| Import | Build | Loading |
| --- | --- | --- |
| `@polymesh/dart-wasm` in Node.js, with `require` or `import` | Node.js build (CommonJS) | Loads the WASM module on import. No init call. |
| `@polymesh/dart-wasm` in a bundler (webpack, Vite, Rollup) | bundler build | The bundler loads the WASM module. No init call. The bundler needs WebAssembly ES module support: see [Bundlers](#bundlers). |
| `@polymesh/dart-wasm/web` | web build (ES modules, no bundler) | Call the default export, `init`, and wait for it before any other call. |

`@polymesh/dart-wasm/web/polymesh_dart_wasm_bg.wasm` is the web build's `.wasm` file, for `init(url)` or `initSync({ module })`. `@polymesh/dart-wasm/schemas/dart-key-file-v1.schema.json` is the JSON Schema of the encrypted key file. Earlier builds were used as a local package named `@polymesh/polymesh-dart-wasm`; [MIGRATION.md](MIGRATION.md#package-name-and-entry-points) lists what to change.

## Loading the module

Only the **web build** (`@polymesh/dart-wasm/web`) has a default export, the loader, which must be awaited before any other call. The **Node.js build** and the **bundler build** (both `@polymesh/dart-wasm`) load the module on import and have no default export.

```javascript
// Node.js: no init call. `import { MasterSeed } from '@polymesh/dart-wasm'` gets the same build.
const { MasterSeed, generateMnemonic } = require('@polymesh/dart-wasm');
const keys = MasterSeed.fromMnemonic(generateMnemonic()).deriveAccountKeys(0);
```

```javascript
// Bundler: no init call; the bundler loads the WASM module with the import.
import { MasterSeed, generateMnemonic } from '@polymesh/dart-wasm';
```

```javascript
// Web build, in a browser without a bundler: the default export loads the module.
import init, { MasterSeed, generateMnemonic } from '@polymesh/dart-wasm/web';
await init(); // before any other call
```

Calling the web build before `init()` has resolved fails with a `TypeError` from the generated glue, without a `code`: `Cannot read properties of undefined (reading '...')` in Chrome and Node.js, `wasm is undefined` in Firefox.

**TypeScript.** Every build ships the same `.d.ts`. It uses `Symbol.dispose`, so compile with the `esnext` library (`"lib": ["esnext"]`, or add `esnext.disposable`); `@types/node` also declares `Symbol.dispose`, so with it installed no `esnext` lib is needed.

### Bundlers

The bundler build imports its `.wasm` file as a WebAssembly ES module.

webpack 5 (the standard wasm-pack bundler setup, not tested with this package):

```javascript
// webpack.config.js
module.exports = {
  experiments: { asyncWebAssembly: true },
};
```

Vite, with [`vite-plugin-wasm`](https://www.npmjs.com/package/vite-plugin-wasm) (`npm install --save-dev vite-plugin-wasm`). The module uses top-level `await`, so build for a target that has it:

```javascript
// vite.config.js
import { defineConfig } from 'vite';
import wasm from 'vite-plugin-wasm';

export default defineConfig({
  plugins: [wasm()],
  optimizeDeps: { exclude: ['@polymesh/dart-wasm'] },
  build: { target: 'esnext' },
});
```

Without a plugin, import the web build instead (`@polymesh/dart-wasm/web`) and `await init()`: it loads its `.wasm` file from `new URL('polymesh_dart_wasm_bg.wasm', import.meta.url)`, a pattern Vite resolves and copies into the build. With Vite, keep `@polymesh/dart-wasm` in `optimizeDeps.exclude`, or the dev server's dependency pre-bundling moves the module away from its `.wasm` file.

[docs/BROWSER.md](docs/BROWSER.md) shows how a web application builds proofs in a Web Worker that holds the keys, and loads the module only when it's needed.

## Chain clients

The published package has no chain client. Use the one your application already has:

- **Polkadot.js**, or any other Substrate client, for production. Query storage, then pass the values to the library; submit each proof as its extrinsic's argument (`proof.toHex()`). The example below shows the pattern.
- **`PolymeshClient` and `PolymeshSigner`**, the library's own Rust client, for tests and development chains. They are not in the npm package: build them from source with `./build_with_rust_client.sh` ([DEVELOPMENT.md](https://github.com/PolymeshAssociation/confidential-assets-wasm/blob/main/DEVELOPMENT.md#polymeshclient-feature-optional)). That build's WASM file is about twice the size (about 4.4 MB, 1.7 MB gzipped, against 2.2 MB and 0.8 MB). The [examples](#examples) use it against a local development chain.

### Using with Polkadot.js

```javascript
import { ApiPromise, WsProvider, Keyring } from '@polkadot/api';
import { AssetState, MasterSeed } from '@polymesh/dart-wasm';

const api = await ApiPromise.create({ provider: new WsProvider('ws://localhost:9944') });
const signer = new Keyring({ type: 'sr25519' }).addFromUri('//Alice');

// DART keys from the user's BIP-39 mnemonic.
const dartKeys = MasterSeed.fromMnemonic(mnemonic).deriveAccountKeys(0);
const did = '0x1234...'; // the signer's identity (DID), 32 bytes

// Storage values go in as SCALE bytes, booleans as booleans (not Codecs).
const assetId = 1;
const assetKeys = await api.query.confidentialAssets.keys(assetId);
const frozen = await api.query.confidentialAssets.assetFrozen(assetId);
const assetState = new AssetState(assetId, assetKeys.unwrap().toU8a(), frozen.isSome);

// Proofs go out as their extrinsic's argument.
await api.tx.confidentialAssets
  .registerAccounts(dartKeys.accountRegistrationProof(did).toHex())
  .signAndSend(signer);
const registration = dartKeys.accountAssetRegistration(assetId, did);
await api.tx.confidentialAssets
  .registerAccountAssets(registration.batchedProof().toHex())
  .signAndSend(signer);

// Once the transaction is in a block, read the leaf index from its
// `confidentialAssets.AccountStateUpdated` event. A registration has no pending state:
const accountState = registration.accountAssetState();
accountState.setLeafIndex(BigInt(leafIndexFromEvent.toString())); // a bigint, not a Codec
```

Proofs that spend an account state also need the account's curve tree path, an `AccountLeafPathAndRoot`, which `AccountLeafPathBuilder` builds from the chain's `confidentialAssets` tree storage (its doc comment lists the queries); settlements need an asset's path, from `AssetLeafPathBuilder`.

After a transaction lands, match its `AccountStateUpdated` events to the state it changed: build a `DecodedAccountStateUpdate` from each event's fields (the action as its SCALE bytes, `event.data.updateAction.toU8a()` with Polkadot.js), then take the last one, or the instant affirmation for a party and leg, and commit it:

```javascript
import { DecodedAccountStateUpdate, instantAccountStateUpdate, lastAccountStateUpdate } from '@polymesh/dart-wasm';

const updates = events
  .filter((event) => event.event.section === 'confidentialAssets' && event.event.method === 'AccountStateUpdated')
  .map(({ data }) => new DecodedAccountStateUpdate(
    BigInt(data.leafIndex.toString()),
    data.accountCommitment.toHex(),
    data.updateAction.toU8a(),
  ));
const updated = instantAccountStateUpdate(updates, 'Sender', legRef) ?? lastAccountStateUpdate(updates);
if (updated !== undefined) {
  accountState.commitPendingState(updated.leafIndex(), updated.commitment());
}
```

The helpers only read the array, so `updates` can be matched again for another party. With the client build, the signer already returns these matches as its transaction results.

### Role Claims

The DART v1 chain only lets an identity create a confidential asset, or be named as its auditor or mediator, if the identity holds the matching claim from a trusted claim issuer. The default claims are `KnowYourCustomer(Custom("DART:AssetCreator"))`, `KnowYourCustomer(Custom("DART:Auditor"))` and `KnowYourCustomer(Custom("DART:Mediator"))`. Without them, asset creation fails with `MissingRequiredClaim`. Each role's required claim and trusted issuers are stored on chain in `confidentialAssets.requiredClaims(role)`, and Root changes them with `setRequiredClaim` and `removeRequiredClaim`. If `requiredClaims(Mediator)` is unset, mediators are checked against `requiredClaims(Auditor)`, so they need the `DART:Auditor` claim.

The trusted issuer adds the claims, signed with its own key: with `PolymeshSigner.addConfidentialRoleClaims(did, roles)`, or the chain's `identity.addClaim` with Polkadot.js. On the development chain, where Alice is the trusted issuer, `PolymeshClient.onboardConfidentialRoles(signer, roles)` has Alice add them to the signer's identity (`["AssetCreator"]` for an issuer, `["Auditor", "Mediator"]` for auditors and mediators). On other chains `onboardConfidentialRoles` fails or adds claims the chain ignores. `onboardConfidentialRoles` and `onboardSigner` exist only in a build with the `dev-helpers` feature (`FEATURES=dev-helpers ./build_with_rust_client.sh`).

## API reference

The generated TypeScript declarations are the reference: every class, method and argument with its doc comment, as an IDE shows it on hover. They are `polymesh_dart_wasm.d.ts` in each build of the installed package (`node_modules/@polymesh/dart-wasm/node/`, `bundler/` and `web/`), and [`api/dart-wasm.d.ts`](https://github.com/PolymeshAssociation/confidential-assets-wasm/blob/main/api/dart-wasm.d.ts) in the repository. This section gives the main types and flows, and the rules that span more than one method.

### Main types

| Type | What it is |
| --- | --- |
| `MasterSeed` | A BIP-39 mnemonic's seed. `deriveAccountKeys(account)` derives an account's keys at `m/44'/595'/{account}'/0/0`; it is the only way to derive new keys. |
| `AccountKeys` | An account's secret keys. Builds the registration proofs (`accountRegistrationProof`, `accountAssetRegistration`) and mediator affirmations, and decrypts legs. |
| `AccountPublicKeys`, `AccountPublicKey`, `EncryptionPublicKey`, `EncryptionKeyPair` | The keys an account shares, and the key pair an auditor or mediator decrypts legs with. |
| `AccountAssetState` | An account's confidential balance for one asset: the only record of it. Builds every proof that spends it, and holds the result as a pending state until the transaction's outcome is known. Persist it with `toBytes()`. |
| `AssetState` | An asset's auditor and mediator keys and frozen flag, from the chain's `confidentialAssets.keys(assetId)` and `assetFrozen(assetId)`. |
| `SettlementBuilder`, `LegBuilder` | Build a settlement of one or more legs into a `SettlementProof`. |
| `SettlementLegEncrypted`, `SettlementLegsEncrypted` | A settlement's encrypted legs, which the parties decrypt and pass to the leg proofs. |
| `AccountLeafPathAndRoot`, `AssetLeafPathAndRoot`, `AccountLeafPathBuilder`, `AssetLeafPathBuilder` | Curve tree paths: the proof that an account state or an asset is in the chain's tree at a given root. |
| `*Proof` classes | One per extrinsic. Each has `toBytes`, `fromBytes`, `toHex` and `fromHex`. |
| `encryptKeyFile`, `decryptKeyFile`, `DecryptedKeyFile` | The password-encrypted key file. |
| `DartWasmError` | Every error the library raises. |

### Flows

- **Onboarding**: `accountRegistrationProof(did)` registers the account keys, once per account. `accountAssetRegistration(assetId, did)` registers the account for an asset and returns its first `AccountAssetState`; set its leaf index (`setLeafIndex`) from the transaction's `AccountStateUpdated` event.
- **Minting**: the asset's issuer builds `state.assetMintingProof(keys, path, did, amount)`.
- **Settlement**: `new SettlementBuilder(memo, p.rootBlock(), p.root())`, one `addAssetPath(assetId, p.path())` per asset and one `addLeg(new LegBuilder(sender, receiver, assetState, amount))` per leg, then `build()`. Take the block, the root and the path from one `AssetLeafPathAndRoot` `p`; for several assets, build every asset's path at the same block, so that they end at the same root.
- **Affirmations**: the sender and the receiver each build their leg proof from their `AccountAssetState` (`senderAffirmationProof`, `receiverAffirmationProof`); a mediator uses `AccountKeys.mediatorAffirmationProof`, or `revealedAssetMediatorAffirmationProof` with its index from `PolymeshClient.getLegMediatorIndex` on a leg whose asset ID is revealed (such a leg holds no mediator entries). The settlement executes once every party has affirmed. An instant affirmation (`instantSenderAffirmationProof`, `instantReceiverAffirmationProof`) is accepted only as the settlement's last pending affirmation, and moves the amount at once.
- **Instant settlement**: a settlement and every leg's affirmations in one transaction, `confidentialAssets.executeInstantSettlement`. Every proof of the bundle is built for the account that signs that transaction, its `submitter` (its SS58 address, such as a Polkadot.js keyring pair's `address` or `PolymeshSigner.accountId()`, or its 32-byte account ID as a `Uint8Array` or hex): the settlement with `build(submitter)`, and each leg's `instantSenderAffirmationProof`, `instantReceiverAffirmationProof` and each mediator's accepting `mediatorAffirmationProof` with `submitter` as their last argument, for `{ settlementRef: settlement.settlementRef(), legId }`. Each party hands its proof to the submitter, whose `InstantSettlementProofBuilder` takes them in any order (`addSenderAffirmation`, `addReceiverAffirmation`, `addMediatorAffirmation`, each placed by its `legRef()`) and bundles them into an `InstantSettlementProof`. The chain refuses a proof built for another account (`InvalidProof`): with the client build, `PolymeshSigner.verifyInstantSettlement(proof)` checks the bundle for that signer, against the chain's tree roots, before it submits it. A proof submitted on its own takes no `submitter`: the chain refuses one built with a `submitter` there too. No claim or counter update follows.
- **Finishing a leg**: after execution, each sender and receiver that affirmed the ordinary way finishes its side: the receiver claims (`receiverClaimProof`) and the sender updates its counter (`senderCounterUpdateProof`). Until then the chain keeps the settlement, and the party's `counter()` stays raised. A revert (`senderRevertAffirmationProof`, `receiverRevertAffirmationProof`) rejects a pending settlement; see [Revert refusals](#revert-refusals).
- **Auditing and mediation**: `SettlementLegsEncrypted.tryDecryptAsMediatorOrAuditor(keys.encryptionKeyPair(), options)` decrypts every leg the key can read. A mediator passes its `affirmationKey` to be identified as `Mediator`; `maxAmount` bounds the decryption time.

Every proof that spends an account state names the update it makes, so a host can find its transaction's `AccountStateUpdated` event or indexer row: `nullifier()`, `updatedCommitment()`, `rootBlock()`, `legRef()` and `updateKind()`.

### Values: bigints, balances and hex

- **Every 64-bit integer is a `bigint`**, in both directions: balances (`balance()`, `SettlementLeg.amount`, `LegBuilder.amount`) and leaf indices (`leafIndex()`, `setLeafIndex`, `commitPendingState`, `getLeafPathAndRoot`, the leaf path builders). A leaf index must be a `bigint` from 0 to 2^64 - 1: nothing is coerced or wrapped, so a `number`, a string, `-1n` or `2n ** 64n` throws `InvalidInput` naming the argument (`Invalid leafIndex: expected a bigint from 0 to 2^64 - 1, not 5`). Write `5n` or `BigInt(value)`; indexer IDs usually arrive as strings, so wrap them with `BigInt(...)`. `bigint` and `number` don't mix in arithmetic, and `JSON.stringify` throws on a `bigint` (use `.toString()`).
- **Balance inputs** (`amount`, `maxAmount` and the `LegBuilder.amount` setter, typed `BalanceLike`) accept a `bigint` from 0 to 2^64 - 1, a `number` that is a non-negative safe integer (up to `Number.MAX_SAFE_INTEGER`), a decimal string, or a `0x`/`0X`-prefixed hex string. Anything else throws `InvalidInput`.
- **32-bit and smaller integers are `number`s**: asset IDs, block numbers, leg IDs, leg and node indices (`index`, `locationIndex`), tree heights, `decimals`, account indices, counters. They must be integers in range (from 0 to 2^32 - 1; to 255 for a leg ID, tree height or `decimals`; to 65535 for a registration `counter`; to 2^31 - 1 for an account index); nothing is coerced, so `"1"`, `1n`, `1.5` or `null` throws `InvalidInput` (an optional one, such as `counter`, is absent when `null` or `undefined`). Convert Polkadot.js values first: a block number is `header.number.toNumber()`, not the Codec. Booleans (`frozen`, `accept`, `finalize`) must be JavaScript `boolean`s: pass `frozen.isSome`, not a Polkadot.js Codec. String arguments (`fromHex`, mnemonics, the key file functions, and the client's `url`, `seed`, `name` and `symbol`) must be strings. An optional field of an options object, like an optional argument, is absent when it is `null` or `undefined`.
- **Hex output** is always `0x` + lowercase hex. **Hex input** (`fromHex`, `BytesLike` arguments such as DIDs and settlement references, keys, leaves and roots) takes a `0x` or `0X` prefix or none, and digits in either case. DIDs and settlement references are exactly 32 bytes: pass a Polkadot.js `IdentityId` as `did.toHex()`. Compare hex strings from other sources (an indexer, Polkadot.js) only after converting them to this form, as the library's own outputs already are.
- **Bytes**: `fromBytes` takes only a `Uint8Array` (wrap a number array in `new Uint8Array(...)`), and it and `fromHex` read the exact SCALE encoding. Data after the value throws `TrailingBytes`, as an `Option`-wrapped Polkadot.js value's `toU8a()` does: pass `codec.unwrap().toU8a()`.
- **Arrays** (`createAsset`'s mediators and auditors, `AssetKeys` lists, `roles`) are real arrays (`Array.isArray`) of at most 65,536 elements; a longer one throws `InvalidInput` before any element is read, and the first element that doesn't parse stops the read.

### Errors

Every error the library raises is a `DartWasmError`: an `Error` with `name` `"DartWasmError"`, a human-readable `message`, and a stable `code`. Match on `code`; the message may change. Async methods reject with the same errors.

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
| `DecryptFailed` | An encrypted leg or escrow couldn't be decrypted with the given keys | The leg proofs of `AccountAssetState`, `mediatorAffirmationProof`, `recoverAccountAssetState` |
| `AssetMismatch` | A leg is for a different asset than expected | The leg proofs, `tryDecryptAsMediatorOrAuditor` with `maxAssetId` |
| `AmountMismatch` | A leg has a different amount than expected | The leg proofs with `amount`, `tryDecryptAsMediatorOrAuditor` with `maxAmount` |
| `NotMediator` | The keys aren't a mediator of the leg | `mediatorAffirmationProof` |
| `NoPendingState` | There is no pending state to commit | `commitPendingState` without a proof built since the last commit or discard, or after a registration (use `setLeafIndex`) |
| `CommitmentMismatch` | An observed update or a recovered state doesn't reproduce its commitment, or a transaction's commitment isn't the pending state's | `applyObservedTransition`, `commitPendingState`, `recoverAccountAssetState` |
| `ProofFailed` | A DART proof couldn't be generated | Proof builders, e.g. a balance below the amount, a revert with `counter()` 0, a settlement without an asset path |
| `UnknownTransitionKind` | A transition kind this library doesn't know | `applyObservedTransition` |
| `Chain` | A chain query failed, or a submitted transaction's outcome is unknown | `PolymeshClient`, `PolymeshSigner` |
| `TransactionRefused` | The chain refused a submitted transaction (a dispatch error, named by the error's `dispatchError`, such as `'ConfidentialAssets.SettlementAlreadyExecuted'`); it changed nothing but the fee | `PolymeshSigner` transactions |
| `InvalidPassword` | A wrong key file password, or a modified key file | `decryptKeyFile` |
| `UnsupportedFormat` | A key file version, encoding or scrypt parameter set this library doesn't support | `decryptKeyFile` |
| `KeyMismatch` | Public keys that don't match their secret keys | `AccountKeys.fromSecretKeyHex`, `decryptKeyFile` |
| `Internal` | A bug, or an unavailable platform facility such as the random number generator | Any call |

Errors from the wasm-bindgen glue are plain `Error`s or `TypeError`s without a `code`, and are programming errors: an object of the wrong class, an object used after `free()` or `clear()`, reentrant use of an object, or a call to the web build before `init()`. The `.d.ts` exports the `DartWasmError` and `DartErrorCode` types.

### Pending state: commit or discard

Every proof that updates an account (`assetMintingProof`, the sender, receiver, revert, counter update, claim and instant proofs of `AccountAssetState`) leaves the new state **pending** in the `AccountAssetState`. Its transaction's outcome decides what happens to it:

- **The transaction succeeded**: call `commitPendingState(leafIndex, commitment)` with the leaf index and the commitment the transaction inserted, from its `ConfidentialAssets.AccountStateUpdated` event. It commits only if the commitment is the pending state's, and throws `CommitmentMismatch` otherwise. Persist the state (`toBytes()`).
- **Nothing changed on chain**: the chain refused the transaction (it is in a block with a dispatch error, and changed nothing but the fee), or it was never submitted. Call `discardPendingState()`.
- **The outcome is unknown**: the submission failed, the connection closed, the client lost track of the transaction before it was in a block (or finalized), or it is in a block without its result event. It may have landed: **keep the pending state.** Look up the proof's `nullifier()` on chain; if the transaction landed, resync with `applyObservedTransition` (see [Recovering state](#recovering-state)), and once you know it didn't, discard.

With `PolymeshSigner`, a `Chain` error is the unknown outcome, and any other code (`TransactionRefused`, with the dispatch error in `dispatchError`, or a code such as `InvalidInput` for a call never submitted) means nothing changed on chain: `if (e.code !== 'Chain') state.discardPendingState()`. Its `AccountStateResult.leafIndex()` and `commitment()` are the event's values. An instant settlement updates every leg's sender and receiver in one transaction, so its outcome decides each party's pending state: on success each commits its own leg's `InstantSettlementResult.senderResult(legId)` or `receiverResult(legId)`.

An outcome in a block is final only once the block is finalized. `PolymeshSigner` waits for finality by default (`finalize`); with `finalize = false`, or a client that acts on a best block, a success or a refusal can still be retracted, and the transaction can then land, or be refused, in another block.

An account registration (`accountAssetRegistration`) has no pending state: call `setLeafIndex(leafIndex)` instead. Build one proof per account at a time, and commit or discard it before building the next. QUICKSTART's [`transact`](QUICKSTART.md#the-transaction-flow) applies the rule to a chain client's outcome, and persists the state after every commit.

### Backing up keys

The mnemonic recovers every account's keys, so it is the user's backup; don't store it in the clear. To keep one account's keys on a device, or move them, store a password-encrypted DART key file ([`docs/KEY_FILE_FORMAT.md`](docs/KEY_FILE_FORMAT.md)) instead of the mnemonic or the secret keys, in `localStorage` or anywhere else:

```javascript
import { MasterSeed, encryptKeyFile, decryptKeyFile } from '@polymesh/dart-wasm';

const seed = MasterSeed.fromMnemonic(mnemonic);
const keys = seed.deriveAccountKeys(0);
seed.clear();

// About two-thirds of a second on a laptop and 128 MiB of memory (scrypt N = 2^17): in a browser,
// run it in a Web Worker.
const json = encryptKeyFile(keys, password, 'Treasury', "m/44'/595'/0'/0/0");
saveFile('treasury.dart.json', json); // safe to store: the keys are encrypted

const file = decryptKeyFile(json, password); // throws InvalidPassword for a wrong password
const restored = file.accountKeys();
console.log(file.name(), file.derivationPath(), new Date(file.created()));
file.free(); // the decrypted file holds a copy of the keys: drop it (its keys are zeroed on drop)
```

polkadot.js `jsonDecrypt` opens the file too (the same scrypt and XSalsa20-Poly1305 encryption). `AccountKeys.toSecretKeyHex()` exports the raw private key; treat it like the mnemonic. In a browser, [docs/BROWSER.md](docs/BROWSER.md#keys-and-proofs-in-a-web-worker) keeps the keys in a Web Worker that opens the key file.

### Memory: free() and clear()

Every object the library returns owns memory inside the WASM instance. The JavaScript garbage collector frees it eventually, but at no predictable time, so in long-running code call `free()` on each object once you're done with it (`using` declarations call it too, through `Symbol.dispose`). Call `clear()` instead on the objects that hold secrets, `MasterSeed`, `AccountKeys` and `EncryptionKeyPair`: it zeroes the secret, then frees the object. A `DecryptedKeyFile` has no `clear()`: `free()` zeroes its copy of the keys. Any call on an object after `free()` or `clear()` throws an `Error` without a `code`.

```javascript
const seed = MasterSeed.fromMnemonic(mnemonic);
const keys = seed.deriveAccountKeys(0);
seed.clear(); // the seed is no longer needed: zero it now

const publicKeys = keys.publicKeys();
// ... use keys and publicKeys ...
publicKeys.free();
keys.clear();
```

### Recovering state

A lost `AccountAssetState` can be rebuilt from the keys and the chain's state updates: `keys.deriveAccountAssetState(assetId, did, counter?)` gives the registration's state, `state.upcomingNullifiers(count)` the nullifiers its next updates will spend, and `state.applyObservedTransition(update)` replays each update found, accepting it only if it reproduces the leaf the chain inserted. [`docs/RECOVERY.md`](docs/RECOVERY.md) walks through the whole loop in JavaScript, including the final checks and the privacy of the nullifier lookups.

### Trustee

An asset can name a trustee: the holder of one encryption secret key (`sk_T`) per asset, usually the asset's issuer or a compliance officer. When an account registers for the asset with the trustee's public key, the registration proof escrows the account state's `rho` and `randomness` to it, so the trustee can rebuild the account's registration state without the account's keys. Pass the key as the last argument of `accountAssetRegistration`; omit it (or pass `null`) for no escrow. Chains that don't store a trustee key for the asset refuse an escrowed registration.

```javascript
const registration = keys.accountAssetRegistration(assetId, did, null, trusteePublicKey);
registration.proof().hasTrusteeEscrow(); // true
```

The trustee recovers the state from the registration proof. The proof is public: it is the argument of the chain's `registerAccountAssets` extrinsic, and `BatchedAccountAssetRegistrationProof.fromHex(hex).proofs()` splits a batched one into single proofs. `recoverAccountAssetState(proof, did)` decrypts the escrow with the trustee pair's secret key and checks that, with the account's DID, it opens the proof's commitment. It doesn't verify the proof: take it from a registration the chain accepted. An escrow to another key throws `DecryptFailed`, a wrong DID `CommitmentMismatch`, and a proof with no escrow `InvalidInput`. The recovered `AccountAssetState` has no leaf index: set it from the registration event, then replay the account's updates as in [Recovering state](#recovering-state). Mint amounts are public. A settlement leg's amount is not: the trustee needs an auditor or a mediator of the leg to decrypt it (`tryDecryptAsMediatorOrAuditor`), as [docs/RECOVERY.md](docs/RECOVERY.md#trustee-recovery) walks through. `recovery.rho()` and `recovery.randomness()` give the escrowed scalars as hex.

```javascript
const recovery = trusteeKeyPair.recoverAccountAssetState(proof, did);
const state = recovery.accountAssetState();
state.setLeafIndex(registrationLeafIndex);
// ... replay with state.upcomingNullifiers(count) and state.applyObservedTransition(update)
```

### Fee accounts

An account can hold a fee account: a confidential balance of the fee asset that pays a relayer to submit its batched proofs. Register it with `feeAccountRegistration(amount, did)`, which returns the proof and the initial `FeeAccountState`:

```javascript
const registration = keys.feeAccountRegistration(1000n, did);
const feeState = registration.feeAccountState();
feeState.setLeafIndex(feeLeafIndex); // from the registration transaction's results
```

Top it up with `feeState.topupProof(keys, path, amount, did)`, which gives a one-proof `BatchedFeeAccountTopupProof`; `BatchedFeeAccountTopupProof.merge([batchA, batchB])` merges batches built from paths at one root block. Commit the pending state as with an account state once the top-up lands.

To pay a relayer for a batch, in this order: take the fee state's `relayerContext()`, build every proof in the batch with it as their `submitter`, collect them with `BatchedProofsBuilder`, then build the payment with `feePaymentProof(keys, path, batch, amount, relayer, context)` (`relayer` is an `AccountIdLike`, or `null` for a broadcast payment anyone can submit). A top-up or payment in between changes the fee state's nullifier and makes `feePaymentProof` refuse the old context: rebuild the batch's proofs with a fresh one. A fee state is recovered like an account state, from `keys.deriveFeeAccountState(amount, did)` and the public top-up and payment amounts: see [docs/RECOVERY.md](docs/RECOVERY.md#fee-accounts).

With a `PolymeshClient`, the signer submits these directly: `registerFeeAccounts(batch)` and `topupFeeAccounts(batch)` return the fee states' results, `submitBatchedProofs(batch)` submits a batch built for the signer's account and returns its account state results, and `relayerSubmitBatchedProofs(payment)` verifies the payment for the relayer signer before submitting it and reports whether the batch landed (`batchSucceeded()`, `batchError()`). `client.estimateRelayerFee(batch, blockNumber)` prices a relayer batch at the fee path's block. See [examples/node-example-fee-relayer.js](examples/node-example-fee-relayer.js).

### Revert refusals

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

`AlreadyRejected` doesn't occur for a revert, although the pallet's documentation lists it: the chain sets a rejected status only on a mediator that rejects a leg, never on the sender or the receiver. With `PolymeshSigner`, each refusal is a `TransactionRefused` error whose `dispatchError` is the name above with its pallet, such as `ConfidentialAssets.SettlementAlreadyExecuted`.

## Troubleshooting

- **`TypeError: Cannot read properties of undefined (reading '...')`** (Firefox: `wasm is undefined`) from the web build: a call before `await init()` resolved. See [Loading the module](#loading-the-module).
- **`Module parse failed`, or a `.wasm` import error, in a bundler**: the bundler needs WebAssembly ES module support. See [Bundlers](#bundlers).
- **`Invalid leafIndex: expected a bigint from 0 to 2^64 - 1, not 5`**, or another `InvalidInput`: an argument of the wrong type. The library coerces nothing: see [Values](#values-bigints-balances-and-hex).
- **`Invalid mnemonic: ...`** (`InvalidInput`): `MasterSeed.fromMnemonic` takes a BIP-39 mnemonic from the English wordlist, of 12, 15, 18, 21 or 24 words with a correct checksum.
- **`ProofFailed`, or a proof the chain refuses with `InvalidProof`**: check that the DID is the one the account registered with (32 bytes), that the `AssetState` comes from the chain's current `confidentialAssets.keys(assetId)`, that the path is the account's current leaf, and that the balance covers the amount. Proofs and encrypted legs from the DART v0.1 release don't verify on a DART v1 chain: regenerate them.
- **`MissingRequiredClaim` when creating an asset**: the issuer, an auditor or a mediator lacks its role claim. See [Role Claims](#role-claims).
- **`PolymeshClient` is not exported**: the npm package doesn't include it. See [Chain clients](#chain-clients).

## Examples

The [`examples/`](https://github.com/PolymeshAssociation/confidential-assets-wasm/tree/main/examples) directory has complete programs. The client examples run against a local development chain, with the `PolymeshClient` build from source; [DEVELOPMENT.md](https://github.com/PolymeshAssociation/confidential-assets-wasm/blob/main/DEVELOPMENT.md#integration-tests-against-a-local-chain) explains how to run them.

- `basic-keys.html` (script in `web/basic-keys.js`) - Key generation and an encrypted key backup in the browser
- `node-example-typescript.ts` - The QUICKSTART TypeScript program, for the Node.js build (no `init`)
- `node-example-keys.js` - Key generation, an encrypted key backup, asset state and registration proofs, no chain needed
- `node-example.js` - Single-leg settlement: mint, affirm, claim, counter update, committing or discarding each pending state
- `node-example-multi-leg.js` - Multi-leg settlement with a mediator, which decrypts the legs with its `affirmationKey` and affirms them
- `node-example-instant-and-revert.js` - Instant sender and receiver affirmations, a receiver revert, a sender counter update, and a refused transaction whose pending state is discarded
- `node-example-instant-settlement.js` - Instant settlements with a mediator, created and settled in one transaction, each checked with `verifyInstantSettlement` first, and a bundle that fails the check because its proofs were built for another submitter
- `node-example-account-leaf-path-and-root.js`, `node-example-asset-leaf-path-and-root.js` - Curve tree leaf paths

[`docs/RECOVERY.md`](docs/RECOVERY.md) walks through recovering a lost account state.

## Building from source

[DEVELOPMENT.md](https://github.com/PolymeshAssociation/confidential-assets-wasm/blob/main/DEVELOPMENT.md) covers building the library, the `PolymeshClient` build, the tests and checks, and the repository layout.

## License

GPL-3.0

## Links

- [Polymesh Website](https://polymesh.network)
- [GitHub Repository](https://github.com/PolymeshAssociation/confidential-assets-wasm)
- [polymesh-dart](https://github.com/PolymeshAssociation/polymesh-dart) (the DART library)
- [P-DART Paper](https://assets.polymesh.network/P-DART-v1.pdf)
