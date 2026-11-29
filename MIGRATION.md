# Upgrading from DART v0.1 to v1

This guide takes an integration of the DART v0.1 build of this library (`polymesh-dart` `main` at `90d4e67`, package version 0.1.0) to `@polymesh/dart-wasm` v1, which builds on [`polymesh-dart` `dart-v1.0.1`](https://github.com/PolymeshAssociation/polymesh-dart/tree/dart-v1.0.1) and targets a chain running Polymesh [`v8.2.1`](https://github.com/PolymeshAssociation/Polymesh/tree/v8.2.1) (spec `8002010`) and its confidential-assets pallet.

Work through it in order:

1. [Before you upgrade](#before-you-upgrade): what to do while the chain still runs v0.1.
2. [Required code changes](#required-code-changes): the changes almost every integration needs, with before and after code.
3. [Breaking changes by API](#breaking-changes-by-api): one line per API, to check every call you make.
4. [Persisted data](#persisted-data), the [chain client](#chain-client-builds-from-source) if you build it from source, and [building from source](#building-from-source).
5. [New in v1](#new-in-v1): what you can adopt afterwards.

The [README](README.md) holds the rules every integration follows, and [QUICKSTART.md](QUICKSTART.md) a first program for v1.

## Before you upgrade

- **Finish or cancel every pending v0.1 settlement before the chain upgrade.** Proofs and encrypted legs from v0.1 don't verify on a DART v1 chain, so v1 can't affirm, claim or revert a v0.1 leg afterwards.
- **Move balances out of every v0.1 account.** v1 creates keys only from a BIP-39 mnemonic, with a new derivation, so keys made by `new AccountKeys(seedHex)`, `AccountKeys.fromSeed(seed)` or `new MasterSeed(seed).deriveAccountKeys(path)` can't be re-created. After the upgrade, create a mnemonic, derive new keys and register them ([Keys](#keys-come-from-a-mnemonic)).
- **Expect saved data to be rejected.** `AccountAssetState`, `AssetState`, proof and encrypted-leg bytes saved by v0.1 don't decode in v1 ([Persisted data](#persisted-data)).
- **Get the role claims.** On the v1 chain an asset's issuer, auditors and mediators need an identity claim from a trusted issuer, or asset creation fails with `MissingRequiredClaim` (see [Role Claims](README.md#role-claims)).

## Required code changes

### Package name and entry points

The package is `@polymesh/dart-wasm` on npm, one package with the Node.js, bundler and web builds. v0.1 was never published: consumers built it and installed it as a local package named `@polymesh/polymesh-dart-wasm` (`"@polymesh/polymesh-dart-wasm": "file:./local_packages/polymesh-dart-wasm"`). Replace that dependency and remove the local package directory:

```bash
npm uninstall @polymesh/polymesh-dart-wasm
npm install @polymesh/dart-wasm
```

```diff
-import { MasterSeed } from '@polymesh/polymesh-dart-wasm';
+import { MasterSeed } from '@polymesh/dart-wasm';
```

- **Node.js and bundlers**: `@polymesh/dart-wasm` resolves to the Node.js build (CommonJS, Node.js 22 or later) or to the bundler build. Neither needs an init call. Rename the package in build configuration too, such as Vite's `optimizeDeps.exclude`; a Vite build still needs `vite-plugin-wasm` (see [Bundlers](README.md#bundlers)).
- **Web build** (no bundler): import it from the subpath, and keep `await init()` before the first call. `@polymesh/dart-wasm` alone is the bundler build, which has no default export.

  ```diff
  -import init, { MasterSeed } from './pkg-web/polymesh_dart_wasm.js';
  +import init, { MasterSeed } from '@polymesh/dart-wasm/web';
   await init();
  ```

- `PolymeshClient` and `PolymeshSigner` aren't in the published package. They exist only in a build from source (see [Chain client](#chain-client-builds-from-source)).

### Keys come from a mnemonic

`MasterSeed.fromMnemonic(phrase, passphrase?)` takes a BIP-39 mnemonic (English wordlist, checksum validated), and `deriveAccountKeys(account)` takes an account index, a `number` from 0 to 2^31 - 1, deriving at `m/44'/595'/{account}'/0/0`. It is the only way to create keys.

Before (v0.1):

```js
const keys = AccountKeys.fromSeed(seed);              // or new AccountKeys(seedHex)
const keys2 = new MasterSeed(seed).deriveAccountKeys("m/0");
```

After:

```js
const mnemonic = generateMnemonic();                   // 24 words: the user's backup
const seed = MasterSeed.fromMnemonic(mnemonic);
const keys = seed.deriveAccountKeys(0);
seed.clear();                                          // zero the seed once the keys are derived
```

To keep one account's keys on a device, store a password-encrypted key file (`encryptKeyFile`), not the mnemonic (see [Backing up keys](README.md#backing-up-keys)).

### Errors are `DartWasmError`s with a code

v0.1 threw strings. v1 throws a `DartWasmError`: an `Error` (so `instanceof Error` holds and the stack is kept) with `name` `"DartWasmError"`, a `message`, and a stable `code` such as `InvalidInput`, `DecodeFailed` or `ProofFailed` (the full list is in [Errors](README.md#errors)). Many messages differ from v0.1's, and messages aren't a contract: match on `code`.

```diff
 try {
   state.commitPendingState(leafIndex);
 } catch (e) {
-  if (String(e).includes('pending')) { /* ... */ }
+  if (e.code === 'NoPendingState') { /* ... */ }
 }
```

Calls that panicked in v0.1, aborting the WASM instance and leaving every object unusable, such as `commitPendingState` and the leaf path builders given a bad index, now throw a `DartWasmError`. So does a value whose getter or `toU8a()` throws, or a revoked `Proxy`: it is `InvalidInput`, and the objects involved stay usable. Errors from the wasm-bindgen glue are still plain `Error`s or `TypeError`s without a `code`: an object of the wrong class, an object used after `free()`, reentrant use. Treat them as programming errors.

### Balances are `bigint`, and arguments are checked strictly

`balance()` returns a `bigint` for every value, typed `bigint`. v0.1 returned a `number`, rounded above 2^53. `bigint` and `number` don't mix in arithmetic, `===` between them is always false, and `JSON.stringify` throws on a `bigint`.

Before (v0.1):

```js
const balance = accountState.balance();          // number
if (balance >= amount) { /* ... */ }             // amount: number
const next = balance + 100;
label.textContent = (balance / 10 ** decimals).toFixed(2);
const payload = JSON.stringify({ balance });
```

After:

```js
const balance = accountState.balance();          // bigint, always
if (balance >= BigInt(amount)) { /* ... */ }
const next = balance + 100n;
label.textContent = formatBalance(balance, decimals); // a bigint-aware formatter: Number(balance) rounds above 2^53
const payload = JSON.stringify({ balance: balance.toString() }); // JSON.stringify throws on a bigint
```

v1 coerces no argument. v0.1 passed most values through JavaScript's conversions, so `"1"` was 1, `-1` was 4294967295, `null` was 0, `"false"` was `true` and `-1n` wrapped to 2^64 - 1. Now each argument must be of its type, or the call throws `InvalidInput` naming it (`Invalid assetId: ...`), before anything changes:

| Argument | Type | Accepted |
|---|---|---|
| Balances: `amount`, `maxAmount`, the `LegBuilder.amount` setter | `BalanceLike` | A `bigint` from 0 to 2^64 - 1, a non-negative safe-integer `number`, a decimal string, or a `0x`/`0X` hex string. `balance()` can be passed straight back. |
| Leaf indices: `leafIndex` of `commitPendingState`, `setLeafIndex`, the leaf path builders and their `setLeaf`, and of the client's leaf reads | `bigint` | 0 to 2^64 - 1. A `number` is rejected: write `5n`, or `BigInt(id)` for an indexer's string ID. |
| `assetId`, `blockNumber`, `index`, `locationIndex`, `legId`, `height`, `decimals` | `number` | An integer from 0 to 2^32 - 1, or to 255 for `legId`, `height` and `decimals`. Convert a Polkadot.js `u32` Codec with `.toNumber()`. |
| `frozen`, `accept`, `finalize` | `boolean` | `true` or `false`: pass `assetFrozen(assetId).isSome`, not the Codec. |
| DIDs and settlement references | `DidLike`, `BytesLike` | Exactly 32 bytes, as a `Uint8Array` or hex. Use `did.toHex()` for a Polkadot.js `IdentityId`. |
| `bytes` of every `fromBytes` | `Uint8Array` | A `Uint8Array` only: wrap a number array in `new Uint8Array(...)`. |
| Strings: `fromHex`, `SettlementLegEncrypted.fromBareHex`, `fromMnemonic`, `fromSecretKeyHex`, the key file functions, the client's `url`, `seed` (`newSigner`), `name`, `symbol` | `string` | A string. |

[Values](README.md#values-bigints-balances-and-hex) has the full rules.

### Registration, commit and discard

The account state's pending-state calls changed meaning. A registration has no pending state, so its leaf index is set with `setLeafIndex`. `commitPendingState` throws `NoPendingState` when there is no pending state, where v0.1 set the leaf index anyway and paired the state with the wrong leaf. Dropping a pending state is `discardPendingState()`; `18446744073709551615n` (`u64::MAX`) is now an ordinary leaf index. `leafIndex()` returns `undefined` until a leaf index is set, where v0.1 returned `u64::MAX`.

Before (v0.1):

```js
const registration = keys.registerAccountAssetProof(assetId, did);
const state = registration.getAccountAssetState();
const result = await signer.registerAccountAsset(registration.getProof());
state.commitPendingState(result.leafIndex());
// ... after a failed transaction:
state.commitPendingState(18446744073709551615n);
if (state.leafIndex() === 18446744073709551615n) { /* not registered */ }
```

After:

```js
const registration = keys.accountAssetRegistration(assetId, did);
const state = registration.accountAssetState();
const result = await signer.registerAccountAsset(registration.proof());
state.setLeafIndex(result.leafIndex());
// ... after the chain refuses a transaction:
state.discardPendingState();
if (state.leafIndex() === undefined) { /* not registered */ }
```

Commit, discard or keep a pending state by the transaction's outcome, as [Pending state](README.md#pending-state-commit-or-discard) describes.

### Leg proofs take a `LegRef` and a check object

The leg proofs are named after the proof type they return, and take the leg as one `LegRef` argument and the values to check as one `LegCheck` object: `(keys, path, legRef, legEnc, check)`, and `(legRef, legEnc, accept, check)` for the mediator. `legRef` is `{ settlementRef, legId }`; a proof's `legRef()` passes back as it is. `check` is `{ assetId, amount? }`, with `amount` optional.

```diff
-state.senderAffirmProof(keys, path, settlementRef, legId, legEnc, assetId, amount);
+state.senderAffirmationProof(keys, path, { settlementRef, legId }, legEnc, { assetId, amount });

-keys.mediatorAffirmationProof(settlementRef, legId, legEnc, accept, assetId);
+keys.mediatorAffirmationProof({ settlementRef, legId }, legEnc, accept, { assetId });
```

Every argument is read before the leg is decrypted, so an invalid `amount` throws `InvalidInput` before a `DecryptFailed` or `AssetMismatch`.

### Decrypting as a mediator or an auditor

`tryDecryptAsMediatorOrAuditor(keys, options?)`, on `SettlementLegEncrypted` and `SettlementLegsEncrypted`, takes one optional `DecryptOptions` object, `{ affirmationKey?, maxAssetId?, maxAmount? }`. v1 encrypts every mediator entry to every asset encryption key, so the encryption key alone no longer identifies a mediator: without `affirmationKey` every decrypted leg's role is `Auditor`. A leg the key decrypts whose asset ID is over `maxAssetId` throws `AssetMismatch`, and one whose amount is over `maxAmount` throws `AmountMismatch`, where v0.1 returned `undefined`. `undefined` now means only that the key isn't a party to the leg.

```diff
-const leg = encryptedLeg.tryDecryptAsMediatorOrAuditor(encKeys, 500);
+const leg = encryptedLeg.tryDecryptAsMediatorOrAuditor(encKeys, {
+  maxAssetId: 500,
+  affirmationKey: keys.publicKeys().accountPublicKey(), // mediators only
+  maxAmount: totalSupply,                               // bounds the decryption time
+});
```

`maxAssetId` checks the leg; it doesn't speed up the search. On `SettlementLegsEncrypted` the options apply to every leg, and an error on one leg throws for the whole call, its message prefixed `Leg {index}: `; decrypt legs one by one with `getLeg(index)` to keep the others.

### Asset state from the chain's v1 keys

`new AssetState(assetId, keys, frozen?)` takes the v1 `confidentialAssets.keys(assetId)` value: `{ encKeys, mediators }` (or the chain's `enc_keys`), with `mediators` the mediators' account public keys. v0.1's shape mapped each mediator to an encryption-key index. The bytes forms take the chain's `Keys` value or its `toU8a()`; a number array is rejected. `frozen` is new, default `false`: pass the chain's `assetFrozen(assetId).isSome`.

```diff
-const assetState = new AssetState(assetId, assetKeys);
+const assetKeys = await api.query.confidentialAssets.keys(assetId);
+const frozen = await api.query.confidentialAssets.assetFrozen(assetId);
+const assetState = new AssetState(assetId, assetKeys.unwrap(), frozen.isSome);
```

`auditorCount()` is renamed `encryptionKeyCount()`: it counts the auditors' and the mediators' encryption keys together, as it always did.

### Bytes, hex and keys

- **Hex output** is `0x` + lowercase hex. v0.1's `toHex()` returned the digits without a prefix: strip it with `.slice(2)` where a consumer needs bare hex. Every type with a SCALE encoding now has `toHex` and `fromHex` (`AccountAssetState` keeps its own format and has neither), and `fromHex` takes a `0x` or `0X` prefix or none, so stored v0.1 hex still parses as far as its wire format allows.
- **Decoding is exact.** Bytes with data after the value throw `TrailingBytes`, as an `Option`-wrapped Polkadot.js value's `toU8a()` does: pass `codec.unwrap().toU8a()`. v0.1 ignored the extra bytes for the keys, `AssetState`, the proof types, the leaf paths and the tree root.
- **Keys must be valid.** A public key must be a point on the curve other than the identity, or it throws `DecodeFailed` when it is parsed. v0.1 accepted any 32 bytes, which failed only when the key was used; an identity auditor or mediator key leaked the leg amount.
- **Key inputs.** The key constructors also take an instance of their own class (which stays usable), an `ArrayBuffer` and a Polkadot.js `Codec`. A number, boolean or array throws `InvalidInput`, where v0.1 read `new AccountPublicKey(32)` as 32 zero bytes, a valid key.
- **Memos are text or bytes.** A string memo given to `new SettlementBuilder` is always its UTF-8 bytes. v0.1 hex-decoded strings that start with `0x`: pass such memos as bytes, `hexToU8a(memo)`. `SettlementProof.memo()` returns a `Uint8Array`, and the new `memoText()` the text if it is valid UTF-8.

### Replacing removed and renamed names

Every rename follows one rule: a builder is named after the type it returns, and a value getter has no `get` prefix. There are no deprecated aliases.

| v0.1 | v1 |
|---|---|
| `AccountKeys.fromSeed(seed)`, `new AccountKeys(seedHex)`, `generateRandomSeed()` | `MasterSeed.fromMnemonic(generateMnemonic()).deriveAccountKeys(0)` (new keys) |
| `new MasterSeed(seed)` | `MasterSeed.fromMnemonic(phrase)`, or `MasterSeed.fromBytes(seed)` for raw seed bytes (new keys) |
| `masterSeed.deriveAccountKeys(path)` | `masterSeed.deriveAccountKeys(account)`, an account index |
| `keys.registerAccountProof(did)` | `keys.accountRegistrationProof(did)` |
| `keys.registerAccountAssetProof(assetId, did)` | `keys.accountAssetRegistration(assetId, did)` |
| `registration.getProof()` | `registration.proof()` |
| `registration.getBatchedProof()` | `registration.batchedProof()` |
| `registration.getAccountAssetState()` | `registration.accountAssetState()` |
| `registration.getProofBytes()` | `registration.proof().toBytes()` |
| `registration.getBatchedProofBytes()` | `registration.batchedProof().toBytes()` |
| `state.senderAffirmProof(keys, path, settlementRef, legId, legEnc, assetId, amount)` | `state.senderAffirmationProof(keys, path, { settlementRef, legId }, legEnc, { assetId, amount })` |
| `state.senderRevertProof(...)` | `state.senderRevertAffirmationProof(...)`, with the arguments above |
| `state.receiverAffirmProof(...)` | `state.receiverAffirmationProof(...)`, with the arguments above |
| `state.senderCounterUpdateProof(...)`, `state.receiverClaimProof(...)` | The same names, with the arguments above |
| `keys.mediatorAffirmationProof(settlementRef, legId, legEnc, accept, assetId, amount)` | `keys.mediatorAffirmationProof({ settlementRef, legId }, legEnc, accept, { assetId, amount })` |
| `leg.tryDecryptAsMediatorOrAuditor(encKeys, maxAssetId)` | `leg.tryDecryptAsMediatorOrAuditor(encKeys, { maxAssetId })` |
| `AccountPublicKey.fromJs(v)`, `EncryptionPublicKey.fromJs(v)`, `AccountPublicKeys.fromJs(v)` | `new AccountPublicKey(v)`, `new EncryptionPublicKey(v)`, `new AccountPublicKeys(v)` |
| `accountPublicKey.toJs()`, `encryptionPublicKey.toJs()` | `.toHex()`, the same `0x` hex |
| `accountPublicKey.toJson()`, `encryptionPublicKey.toJson()` | `.toHex()`, or `JSON.stringify(key.toHex())` for the old JSON-quoted string |
| `AccountState` (`fromBytes`, `balance`, `counter`, ...) | `AccountAssetState`: `balance()`, `counter()`, `assetId()`, `commitment()` |
| `state.commitPendingState(18446744073709551615n)` | `state.discardPendingState()` |
| `assetState.auditorCount()` | `assetState.encryptionKeyCount()` (auditors and mediators) |
| `settlementProof.getMemo()` | `settlementProof.memo()` (a `Uint8Array`), or `memoText()` |
| `settlementProof.getBlockNumber()` | `settlementProof.rootBlock()` |
| `settlementProof.getLegCount()` | `settlementProof.legCount()` |
| `settlementProof.getEncryptedLegs()` | `settlementProof.encryptedLegs()` |
| `pathAndRoot.getBlockNumber()` (account or asset) | `pathAndRoot.rootBlock()` |
| `assetPathAndRoot.getRoot()` | `assetPathAndRoot.root()` |
| `builder.getL()`, `builder.getM()` (account or asset leaf path builder) | `builder.l()`, `builder.m()` |
| `builder.getNodeLocations()`, `builder.getLeafIndices()` | `builder.nodeLocations()`, `builder.leafIndices()` |
| `builder.getMinLeafIndex()`, `builder.getMaxLeafIndex()` | `builder.minLeafIndex()`, `builder.maxLeafIndex()` (now exclusive: see the leaf path builders below) |
| `assetCurveTree.getRoot(blockNumber)` | `AssetTreeRoot.fromBytes(await client.getAssetTreeRoot(blockNumber))`, or `.root()` of a `getLeafPathAndRoot(leafIndex, blockNumber)` result read for a path anyway |
| `assetCurveTree.getLeafPath(leafIndex, blockNumber)` | `(await assetCurveTree.getLeafPathAndRoot(leafIndex, blockNumber)).path()` |

`AccountPublicKeys.toJs()` and `toJson()`, `AssetState.toJson()` and `AccountAssetState.toJson()` stay. `AccountPublicKeys.toJs()` round-trips through `new AccountPublicKeys(...)`.

## Breaking changes by API

One line per API of the published package; the [chain client](#chain-client-builds-from-source) has its own table. `Breaking`: v0.1 calls or stored data fail, or give results incompatible with v0.1. `Behavior`: the same call succeeds with a different result. `TypeScript`: only the `.d.ts` changed. `Additive`: the API also gained something, listed in the row and in [New in v1](#new-in-v1). Every argument is also checked as [the argument table](#balances-are-bigint-and-arguments-are-checked-strictly) says, and every error is a [`DartWasmError`](#errors-are-dartwasmerrors-with-a-code).

| API | Kind | Change |
|---|---|---|
| Package `@polymesh/polymesh-dart-wasm` | Breaking | Renamed `@polymesh/dart-wasm`; the web build is `@polymesh/dart-wasm/web`. See [Package name](#package-name-and-entry-points). |
| `AccountKeys.fromSeed`, `new AccountKeys`, `generateRandomSeed` | Breaking | Removed: keys come only from `MasterSeed`. See [Keys](#keys-come-from-a-mnemonic). |
| `new MasterSeed(seed)`, `MasterSeed.deriveAccountKeys(path)` | Breaking | Replaced by `MasterSeed.fromMnemonic` and `fromBytes`; `deriveAccountKeys` takes an account index and derives other keys than v0.1. |
| `new AccountPublicKey`, `new EncryptionPublicKey`, `new AccountPublicKeys` | Breaking, Additive | Strict forms: exact bytes, a point on the curve, no numbers or arrays; empty bytes are `DecodeFailed`. They now also take their own class, an `ArrayBuffer` and a `Codec`, and `AccountPublicKeys` hex. See [Bytes, hex and keys](#bytes-hex-and-keys). |
| `fromJs` of the three key classes; `toJs`, `toJson` of `AccountPublicKey` and `EncryptionPublicKey` | Breaking | Removed. See [Replacing names](#replacing-removed-and-renamed-names). |
| `AccountPublicKey`, `EncryptionPublicKey`, `AccountPublicKeys` in TypeScript | TypeScript | Each class has a type-only brand, so TypeScript rejects one key class where another is expected. `AccountPublicKeys.toJs()` is typed `{ accountPublicKey: string; encryptionPublicKey: string }`, not `any`. |
| `AccountAssetState.balance()` | Breaking | Returns a `bigint`. |
| `AccountAssetState.leafIndex()` | Breaking | `undefined` until set, not `u64::MAX`. |
| `AccountAssetState.commitPendingState(leafIndex)` | Breaking | Throws `NoPendingState` without a pending state; `u64::MAX` no longer discards. See [Registration, commit and discard](#registration-commit-and-discard). |
| `AccountAssetState.toBytes`, `fromBytes` | Breaking | Versioned format; v0.1 bytes throw `UnsupportedStateVersion`. See [Persisted data](#persisted-data). |
| `AccountAssetState.toJson()` | Breaking | Public values only: `{ assetId, balance, counter, leafIndex, commitment, nullifier, hasPendingState }`, with `balance` and `leafIndex` decimal strings (`leafIndex` `null` when unset). v0.1 serialized the whole state, secrets included. It can't restore a state: persist `toBytes()`. |
| `AccountState` | Breaking | Removed; no method returned one. Use `AccountAssetState`. |
| `AccountKeys.registerAccountProof`, `registerAccountAssetProof` | Breaking, Additive | Renamed `accountRegistrationProof`, `accountAssetRegistration`; the registration gains an optional `counter`. |
| `AccountAssetRegistration` getters | Breaking | `getProof`, `getBatchedProof`, `getAccountAssetState` lose the `get`; `getProofBytes`, `getBatchedProofBytes` are removed. |
| `AccountAssetState` leg proofs (`senderAffirmProof`, `senderRevertProof`, `receiverAffirmProof`, `senderCounterUpdateProof`, `receiverClaimProof`) | Breaking | Named after their proof types; take `(keys, path, legRef, legEnc, check)`. See [Leg proofs](#leg-proofs-take-a-legref-and-a-check-object). `receiverAffirmationProof` and `senderCounterUpdateProof` now bind the leg amount, read from the decrypted leg. |
| `AccountKeys.mediatorAffirmationProof` | Breaking | Takes `(legRef, legEnc, accept, check)`; finds the mediator by the account's affirmation key. |
| Every proof type, `SettlementLegEncrypted`, `SettlementLegsEncrypted` | Breaking | DART v1 wire formats: regenerate, don't reuse v0.1 bytes. |
| `toHex()` of the v0.1 types that had it (eight proof types, `SettlementLegEncrypted`) | Breaking | `0x`-prefixed. |
| `fromBytes`, `fromHex` of every type with a SCALE encoding | Breaking | Exact decoding (`TrailingBytes`). `fromBytes` takes only a `Uint8Array`, copied from its contents: v0.1 copied any array-like, and a `Uint8Array` whose `length` lied overwrote WASM memory. A non-string `fromHex` (or `SettlementLegEncrypted.fromBareHex`) argument throws `InvalidInput`, where v0.1 could trap the instance. |
| `AccountLeafPathAndRoot.fromBytes` | Behavior | Returns an `AccountLeafPathAndRoot`; v0.1 returned a `FeeAccountLeafPathAndRoot`, which account proofs rejected. |
| `new AssetState(assetId, keys, frozen?)` | Breaking, Additive | The v1 keys shape; strict key and bytes forms; new `frozen`. See [Asset state](#asset-state-from-the-chains-v1-keys). |
| `AssetState.toBytes`, `fromBytes` | Breaking | The encoding gains `frozen`; v0.1 bytes fail to decode. |
| `AssetState.toJson()` | Breaking | Gains `frozen`; `keys.mediators` is an array of account public keys, not v0.1's map. |
| `AssetState.auditorCount()` | Breaking | Renamed `encryptionKeyCount()`. |
| `new SettlementBuilder(memo, blockNumber, root)` | Breaking | A string memo is UTF-8, never hex; a value that is neither a string nor a `Uint8Array` throws `InvalidInput`. |
| `SettlementBuilder.build()` | Behavior | No longer consumes the builder: after a failed build, fix it and build again; free it with `free()`. |
| `SettlementProof` getters | Breaking | `getMemo`, `getBlockNumber`, `getLegCount`, `getEncryptedLegs` are `memo`, `rootBlock`, `legCount`, `encryptedLegs`; `memo()` returns a `Uint8Array`, where v0.1 returned text or `0x` hex. |
| `LegBuilder.amount` setter | Breaking | Read as a `BalanceLike`; a bad value throws `InvalidInput` and leaves the amount unchanged, where v0.1 wrapped it to 64 bits. |
| `LegBuilder.sender`, `receiver`, `asset` setters | Behavior | Copy the assigned object, which stays usable; v0.1 moved it and freed the caller's object. |
| `SettlementLeg` fields | Breaking, Additive | Readonly (assigning is ignored, a `TypeError` in strict mode). `role` is typed `LegRole`. New `roleIndex`. `toJSON()` gains `roleIndex` and puts `role` last: `{ amount, assetId, receiver, roleIndex, sender, role }`. |
| `tryDecryptAsMediatorOrAuditor` of `SettlementLegEncrypted` and `SettlementLegsEncrypted` | Breaking, Additive | One `DecryptOptions` object, with the new `affirmationKey` and `maxAmount`; without `affirmationKey` the role is `Auditor`; over-bound legs throw. See [Decrypting](#decrypting-as-a-mediator-or-an-auditor). |
| `SettlementLegs.getLeg`, `SettlementLegsEncrypted.getLeg` | Breaking | `index` must be an integer `number`; v0.1 returned leg 0 for `"0"` and `undefined` for `-1`. |
| `AccountLeafPathBuilder`, `AssetLeafPathBuilder` | Breaking, Additive | Getters lose the `get`. `maxLeafIndex()` is one past the largest index, so `for (let i = min; i < max; i++)` fetches every leaf; v0.1 returned the largest index itself, so that loop missed the group's last leaf and built a wrong path once the tree held more than 63 leaves. `setRoot`, `setLeaf` and `setNodeAtIndex` take a `BytesLike` (hex is new) and decode at once (`DecodeFailed`, `TrailingBytes`), where v0.1 failed only at the build. |
| `AccountLeafPathAndRoot`, `AssetLeafPathAndRoot` getters | Breaking | `getBlockNumber` is `rootBlock`; `getRoot` is `root`. |
| `init()` | Behavior | Idempotent: a second call no longer logs an error. |

## Persisted data

| Type | v0.1 bytes in v1 |
|---|---|
| `AccountAssetState` | Rejected. `toBytes()` writes a versioned format (the magic `DWAS`, a format version byte, then the state and its leaf index), and `fromBytes()` throws `UnsupportedStateVersion` for bytes without it. A v0.1 state belongs to keys v1 can't re-create, so move its balance out before the upgrade ([Before you upgrade](#before-you-upgrade)). Check `err.code === 'UnsupportedStateVersion'` to tell the user, instead of hiding the balance. |
| `AssetState` | Rejected. Rebuild it from the chain. |
| Proofs, encrypted legs | Rejected. Regenerate them. |

Persist an account's state with `AccountAssetState.toBytes()`, not `toJson()` or the balance, and its keys as an encrypted key file (`encryptKeyFile`), never the mnemonic or `toSecretKeyHex()` in the clear. A lost v1 state can be rebuilt from the keys and the chain ([Recovering state](README.md#recovering-state)).

## Chain client (builds from source)

`PolymeshClient`, `PolymeshSigner`, the curve tree handles and the transaction results exist only in a build with the `polymesh-client` feature (`./build_with_rust_client.sh`), not in the published package. Their async methods reject with the errors described here.

| API | Kind | Change |
|---|---|---|
| `PolymeshClient.onboardSigner` | Breaking, Additive | Only in a build with the new `dev-helpers` feature (`FEATURES=dev-helpers ./build_with_rust_client.sh`), with the new `onboardConfidentialRoles`. Both are Alice-signed development-chain helpers. On other chains, onboard identities through the chain's CDD provider and add role claims with `addConfidentialRoleClaims`. The identity and the funding (100,000 POLYX, now transferred from Alice) go in one `utility.batchAll`, so they land together or not at all: a signer that already has an identity rejects with `TransactionRefused` (`dispatchError` `'Identity.AlreadyLinked'`), where v0.1's `utility.batch` reported success and funded nothing. Call it only when `identity()` is `null`. |
| Every `PolymeshSigner` transaction, `onboardSigner`, `onboardConfidentialRoles` | Breaking | A transaction the chain refuses rejects with the new code `TransactionRefused`, its `dispatchError` naming the error (`'ConfidentialAssets.SettlementAlreadyExecuted'`); it changed nothing but the fee. `Chain` now means the outcome is unknown, and `Internal` a call that couldn't be built. Discard a pending state on `TransactionRefused`, and keep it on `Chain` (see [Pending state](README.md#pending-state-commit-or-discard)). |
| `AccountStateResult.leafIndex()` | Breaking | Read from the `AccountStateUpdated` event; a transaction without one rejects with `Chain`, naming the block it was included in, where v0.1 returned `u64::MAX`. With several such events the last one is read. |
| `registerAccount`, `mediatorAffirmation`, `CreateSettlementResult.settlementRef()` | Breaking | Typed `Promise<string>` and `string` (v0.1: `any`), never `null`: a transaction without its expected event rejects with `Chain`, where v0.1 gave `settlementRef()` `null`. |
| `PolymeshSigner.createAsset(name, symbol, decimals, mediators, auditors, data)` | Breaking | `mediators` and `auditors` are read, not consumed, and take any key form. `data`, a `TextOrBytes`, is hex after a `0x` or `0X` prefix and UTF-8 text otherwise; v0.1 read `0X` as text and stripped every leading `0x`. More encryption keys than an asset takes reject with `InvalidInput` before anything is submitted. |
| `PolymeshClient.newSigner(seed)` | Breaking | A `seed` that isn't a string, or doesn't parse as a seed phrase, a private key or a derivation path, throws `InvalidInput` (`Failed to create signer: ...`, never quoting the seed); v0.1 threw a string. |
| `PolymeshSigner` calls made concurrently | Behavior | A call made while another on the same signer is pending waits for it, then submits with the next nonce; v0.1 threw `recursive use of an object`. |
| `PolymeshClient.getAssetState` | Behavior | Also reads the frozen flag, and reads it and the keys at one block. A stored key that isn't on the curve rejects with `DecodeFailed`. |
| `PolymeshClient.getSettlementLegs` | Behavior | Reads the leg count and the legs at one block. Legs that don't match the leg count reject with `Chain` (`settlement legs pruned`, `incomplete`, `exceed the leg count`, `without a leg count`), where v0.1 returned what it read. |
| `getLeafPathAndRoot` of the three curve trees | Behavior | Without a `blockNumber` it reads at the tree's last update, the block `getLastBlockNumber()` gives, which may not be finalized; `rootBlock()` names it. An unknown block number rejects with `Chain` before any tree read, and so does a tree with no root yet when no `blockNumber` is given. |
| `AssetCurveTree.getRoot`, `getLeafPath` | Breaking | Removed: use `getLeafPathAndRoot`, which reads the leaf, path and root at one block. See [Replacing names](#replacing-removed-and-renamed-names). |
| Chain values that don't convert to their DART type | Behavior | Reject with `DecodeFailed`; v0.1 aborted the WASM instance. A value in a transaction's own events, such as `createSettlement`'s settlement reference, rejects with `Chain` instead, naming the block: the transaction has landed, so don't submit it again. |
| Return types in the `.d.ts` | TypeScript | `accountId()`, `blockHash()`, `identity()`, `getAccountIdentity()` and the results above are typed (`string`, `Promise<string \| null>`), not `any`. `accountId()` is an SS58 address. |
| Log lines of the client and curve trees | Behavior | Logged at `debug`, not `info`. |

## New in v1

Each is described in the README or in its `.d.ts` doc comment.

- **Keys**: `generateMnemonic`, `MasterSeed.fromMnemonic`, `fromBytes`, `clear()` and `DART_KEY_PATH_TEMPLATE`; `AccountKeys.toSecretKeyHex` and `fromSecretKeyHex`; the encrypted key file, `encryptKeyFile`, `decryptKeyFile` and `DecryptedKeyFile` ([Backing up keys](README.md#backing-up-keys), [docs/KEY_FILE_FORMAT.md](docs/KEY_FILE_FORMAT.md), and the JSON Schema `@polymesh/dart-wasm/schemas/dart-key-file-v1.schema.json`).
- **Account state**: `setLeafIndex`, `discardPendingState`, `commitment()`, `nullifier()`, `pendingCommitment()` and `counter()` ([Pending state](README.md#pending-state-commit-or-discard)).
- **Recovery**: `AccountKeys.deriveAccountAssetState`, the `counter` argument of `accountAssetRegistration`, `AccountAssetState.upcomingNullifiers` and `applyObservedTransition`, and `nullifierPrefix` ([Recovering state](README.md#recovering-state), [docs/RECOVERY.md](docs/RECOVERY.md)).
- **Proofs**: `receiverRevertAffirmationProof`, `instantSenderAffirmationProof` and `instantReceiverAffirmationProof` ([Flows](README.md#flows), [Revert refusals](README.md#revert-refusals)). Every proof that updates an account state has `nullifier()`, `updatedCommitment()`, `rootBlock()`, `legRef()` and `updateKind()`, to match it to its chain event. `legRef()` is a `LegRef` on the eight leg proofs and on `MediatorAffirmationProof`, so it passes straight back to a leg proof builder, and `undefined` on `AssetMintingProof`.
- **Legs**: `SettlementLegEncrypted.identifyRole` and `mediatorIndex`, `SettlementLeg.roleIndex`, `SettlementProof.memoText()`, and the `affirmationKey` and `maxAmount` decrypt options.
- **Assets and paths**: `AssetState.isFrozen()`, `AssetLeafPathAndRoot.path()`, `FeeAccountLeafPathAndRoot.rootBlock()`, and `toHex`/`fromHex` on every type with a SCALE encoding.
- **TypeScript**: the exported types `BalanceLike`, `BytesLike`, `DidLike`, `TextOrBytes`, the key `...Like` types, `AssetKeysLike`, `LegRef`, `LegRefLike`, `LegCheck`, `DecryptOptions`, `ObservedTransition`, `TransitionKind`, `LegRole`, `DartWasmError` and `DartErrorCode`, and camelCase parameter names.
- **Chain client** (builds from source): `PolymeshSigner.addConfidentialRoleClaims`, `receiverRevert`, `instantSenderAffirmation` and `instantReceiverAffirmation`; `PolymeshClient.onboardConfidentialRoles` (`dev-helpers` builds), `getAccountTreeHeight` and `getAssetTreeHeight`; `AccountStateResult.commitment()`.

## Building from source

`Cargo.toml` points every Polymesh git dependency (`polymesh-dart`, `curve-trees`, `crypto`, `arkworks-algebra`) at the `dart-v1.0.1` tag and depends on `polymesh-dart` `1.0.1`. Changes:

- The `host_proofs` feature of `polymesh-dart` is enabled. v1 gates proof generation and the `curve_tree` module behind it.
- New `[patch.crates-io]` entries: `ark-host-hash-to-curve`, `ark-host-hash-to-curve-impl`, `ark-secp256k1`, `ark-secq256k1`.
- The `polymesh-client` feature no longer implies `download_metadata`: it generates its chain API from the checked-in Polymesh v8.2.1 metadata (`metadata/polymesh-v8.2.1.v14.scale`, described in the repository's `metadata/README.md`), so building it needs no node. The `polymesh-api` dependency is gone; the crate runs polymesh-api's codegen macro itself (`polymesh-api-codegen-macro`), because `polymesh-api`'s `polymesh_v8` feature bundles an older runtime's metadata. To generate the API from a running node, enable `download_metadata` (which implies `polymesh-client`); it reads `POLYMESH_NODE_URL` (default `ws://localhost:9944`).
- New `serde` feature, enabled by `polymesh-client`. It exists for the generated chain API and isn't meant to be enabled on its own.
- New `dev-helpers` feature, which implies `polymesh-client`. It adds `PolymeshClient.onboardSigner` and `onboardConfidentialRoles`. Builds that call them, such as the `examples/` against a development chain, add it: `FEATURES=dev-helpers ./build_with_rust_client.sh` or `--features dev-helpers`. The examples load `pkg-node-client/`, which `npm run build:node:client` builds with `dev-helpers`.
- `package.json` lists `ws` as a devDependency: the Node.js examples load it as their `WebSocket`.
