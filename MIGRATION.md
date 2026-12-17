# Upgrading from DART v0.1 to v1

This guide takes an integration of the DART v0.1 build of this library (`polymesh-dart` `main` at `90d4e67`, used as a local package and never published to npm) to `@polymesh/dart-wasm` v1, which builds on [`polymesh-dart` 1.1.0](https://github.com/PolymeshAssociation/polymesh-dart/tree/dart-v1.1.0) (the `dart-v1.1.0` branch; `Cargo.lock` holds the exact commit) and targets a chain running Polymesh [`v8.2.1`](https://github.com/PolymeshAssociation/Polymesh/tree/v8.2.1) (spec `8002010`) and its confidential-assets pallet.

Work through it in order:

1. [Before you upgrade](#before-you-upgrade): what to do while the chain still runs v0.1.
2. [Required code changes](#required-code-changes): the changes almost every integration needs, with before and after code.
3. [Changes by API](#changes-by-api): one row per API, with its v1 name, to check every call you make.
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

`MasterSeed.fromMnemonic(phrase, passphrase?)` takes a BIP-39 mnemonic (English wordlist, checksum validated), and `deriveAccountKeys(account)` takes an account index, a `number` from 0 to 2^31 - 1, deriving at `m/44'/595'/{account}'/0/0`. It is the only way to derive new keys.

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
-  state.commitPendingState(leafIndex);
+  state.commitPendingState(leafIndex, commitment);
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

v1 coerces no argument. v0.1 passed most values through JavaScript's conversions, so `"1"` was 1, `-1` was 4294967295, `null` was 0, `"false"` was `true` and `-1n` wrapped to 2^64 - 1. Now each argument must be of its type, or the call throws `InvalidInput` naming it (`Invalid assetId: ...`), before anything changes. [Values](README.md#values-bigints-balances-and-hex) gives each argument's type and range: leaf indices are `bigint`s, balances `BalanceLike`, 32-bit and smaller integers `number`s, flags `boolean`s, and DIDs and settlement references 32 bytes. An array argument (`createAsset`'s mediators and auditors, `AssetKeys` lists, `roles`) must be a real array of at most 65,536 elements; v0.1 read any length, element by element.

### Registration, commit and discard

A registration has no pending state: set its leaf index with `setLeafIndex`. Every other proof that updates an account leaves a pending state, which `commitPendingState(leafIndex, commitment)` commits and `discardPendingState()` drops, by the transaction's outcome ([Pending state](README.md#pending-state-commit-or-discard)). The [account state rows](#account-state) list what changed in each call.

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

### Leg proofs take a `LegRef` and a check object

The leg proofs are named after the proof type they return, and take the leg as one `LegRef` argument and the values to check as one `LegCheck` object: `(keys, path, legRef, legEnc, check)`, and `(legRef, legEnc, accept, check)` for the mediator. `legRef` is `{ settlementRef, legId }`; a proof's `legRef()` passes back as it is. `check` is `{ assetId, amount?, sender?, receiver? }`: `sender` and `receiver` are encryption public keys, and a field that is left out is not checked. Any other property, such as a misspelled field, throws `InvalidInput`.

```diff
-state.senderAffirmProof(keys, path, settlementRef, legId, legEnc, assetId, amount);
+state.senderAffirmationProof(keys, path, { settlementRef, legId }, legEnc, { assetId, amount });

-keys.mediatorAffirmationProof(settlementRef, legId, legEnc, accept, assetId);
+keys.mediatorAffirmationProof({ settlementRef, legId }, legEnc, accept, { assetId });
```

Every argument is read before the leg is decrypted, so an invalid `amount` throws `InvalidInput` before a `DecryptFailed` or `AssetMismatch`. The [leg proof rows](#leg-proofs) list each builder's v1 name.

### Bytes, hex and keys

These apply to every type:

- **Hex output** is `0x` + lowercase hex. v0.1's `toHex()` returned the digits without a prefix: strip it with `.slice(2)` where a consumer needs bare hex. Every type with a SCALE encoding now has `toHex` and `fromHex` (`AccountAssetState` keeps its own format and has neither), and `fromHex` takes a `0x` or `0X` prefix or none, so stored v0.1 hex still parses as far as its wire format allows.
- **Decoding is exact.** Bytes with data after the value throw `TrailingBytes`, as an `Option`-wrapped Polkadot.js value's `toU8a()` does: pass `codec.unwrap().toU8a()`. v0.1 ignored the extra bytes for the keys, `AssetState`, the proof types, the leaf paths and the tree root.
- **Keys must be valid.** A public key must be a point on the curve other than the identity, or it throws `DecodeFailed` when it is parsed. v0.1 accepted any 32 bytes, which failed only when the key was used; an identity auditor or mediator key leaked the leg amount.
- **Encrypted legs must be valid.** `SettlementLegsEncrypted.fromBytes` and `fromHex` check each leg's payload, as `SettlementLegEncrypted` does, and throw `DecodeFailed` for a malformed leg, prefixed `Leg {index}: `. v0.1 accepted it, and the leg failed only when it was decrypted.
- **Key inputs.** The key constructors also take an instance of their own class (which stays usable), an `ArrayBuffer` and a Polkadot.js `Codec`. A number, boolean or array throws `InvalidInput`, where v0.1 read `new AccountPublicKey(32)` as 32 zero bytes, a valid key.

## Changes by API

One row per API of the published package; the [chain client](#chain-client-builds-from-source) has its own table. A renamed API follows one rule: a builder is named after the type it returns, and a value getter has no `get` prefix. There are no deprecated aliases.

Kinds: `Breaking`, v0.1 calls or stored data fail, or give results incompatible with v0.1. `Behavior`, the same call succeeds with a different result. `TypeScript`, only the `.d.ts` changed. `Additive`, the API also gained something, listed in the note and in [New in v1](#new-in-v1). Every argument is also checked as [Values](README.md#values-bigints-balances-and-hex) says, and every error is a [`DartWasmError`](#errors-are-dartwasmerrors-with-a-code).

### Package and keys

| v0.1 | v1 | Kind | Note |
|---|---|---|---|
| Package `@polymesh/polymesh-dart-wasm` | `@polymesh/dart-wasm`, and `@polymesh/dart-wasm/web` | Breaking | See [Package name](#package-name-and-entry-points). |
| `init()` (named export, every build) | Removed | Breaking | The module sets itself up on load, so there is nothing to call. The web build's default export, the loader, is unchanged. |
| `AccountKeys.fromSeed(seed)`, `new AccountKeys(seedHex)`, `generateRandomSeed()` | `MasterSeed.fromMnemonic(generateMnemonic()).deriveAccountKeys(0)` | Breaking | Removed: keys come only from a `MasterSeed`. See [Keys](#keys-come-from-a-mnemonic). |
| `new MasterSeed(seed)` | `MasterSeed.fromMnemonic(phrase)`, or `MasterSeed.fromBytes(seed)` for raw seed bytes | Breaking | Derives other keys than v0.1. |
| `masterSeed.deriveAccountKeys(path)` | `masterSeed.deriveAccountKeys(account)` | Breaking | Takes an account index, not a path. |
| `new AccountPublicKey`, `new EncryptionPublicKey`, `new AccountPublicKeys` | The same | Breaking, Additive | Strict forms: exact bytes, a point on the curve, no numbers or arrays; empty bytes are `DecodeFailed`. They now also take their own class, an `ArrayBuffer` and a `Codec`, and `AccountPublicKeys` hex. The `AccountPublicKeys` object form `{ accountPublicKey, encryptionPublicKey }` must be a plain object, and a missing field is `InvalidInput` naming it. See [Bytes, hex and keys](#bytes-hex-and-keys). |
| `AccountPublicKey.fromJs(v)`, `EncryptionPublicKey.fromJs(v)`, `AccountPublicKeys.fromJs(v)` | `new AccountPublicKey(v)`, `new EncryptionPublicKey(v)`, `new AccountPublicKeys(v)` | Breaking | Removed. |
| `toJs()`, `toJson()` of `AccountPublicKey` and `EncryptionPublicKey` | `.toHex()` | Breaking | Removed. `toHex()` is the same `0x` hex, and `JSON.stringify(key.toHex())` the JSON-quoted string `toJson()` gave. `AccountPublicKeys.toJs()` and `toJson()` stay, and `toJs()` round-trips through `new AccountPublicKeys(...)`. |
| `AccountPublicKey`, `EncryptionPublicKey`, `AccountPublicKeys` in TypeScript | The same | TypeScript | Each class has a type-only brand, so TypeScript rejects one key class where another is expected. `AccountPublicKeys.toJs()` is typed `{ accountPublicKey: string; encryptionPublicKey: string }`, not `any`. |

### Account state

| v0.1 | v1 | Kind | Note |
|---|---|---|---|
| `AccountState` (`fromBytes`, `balance`, `counter`, ...) | `AccountAssetState` | Breaking | Removed; no method returned one. |
| `AccountAssetState.balance()` | The same | Breaking | Returns a `bigint`. See [Balances](#balances-are-bigint-and-arguments-are-checked-strictly). |
| `AccountAssetState.leafIndex()` | The same | Breaking | `undefined` until a leaf index is set, where v0.1 returned `u64::MAX`. |
| `state.commitPendingState(leafIndex)` | `state.commitPendingState(leafIndex, commitment)` | Breaking | Takes the commitment the transaction inserted (`results.commitment()`), and throws `CommitmentMismatch`, changing nothing, unless it is the pending state's commitment. Throws `NoPendingState` without a pending state, where v0.1 set the leaf index anyway and paired the state with the wrong leaf. |
| `state.commitPendingState(18446744073709551615n)` | `state.discardPendingState()` | Breaking | `u64::MAX` is an ordinary leaf index. |
| A registration's `commitPendingState(leafIndex)` | `state.setLeafIndex(leafIndex)` | Breaking | A registration has no pending state. |
| Proof builders (`assetMintingProof` and the leg proofs) | The same | Behavior | A builder that throws leaves the pending state as it was before the call; v0.1 could leave a new one behind. |
| `AccountAssetState.toBytes`, `fromBytes` | The same | Breaking | Versioned format; v0.1 bytes throw `UnsupportedStateVersion`. See [Persisted data](#persisted-data). |
| `AccountAssetState.toJson()` | The same | Breaking | Public values only: `{ assetId, balance, counter, leafIndex, commitment, nullifier, hasPendingState }`, with `balance` and `leafIndex` decimal strings (`leafIndex` `null` when unset). v0.1 serialized the whole state, secrets included. It can't restore a state: persist `toBytes()`. |

### Registration

| v0.1 | v1 | Kind | Note |
|---|---|---|---|
| `keys.registerAccountProof(did)` | `keys.accountRegistrationProof(did)` | Breaking | Renamed. |
| `keys.registerAccountAssetProof(assetId, did)` | `keys.accountAssetRegistration(assetId, did, counter?)` | Breaking, Additive | Renamed; the optional `counter` is new. |
| `registration.getProof()`, `getBatchedProof()`, `getAccountAssetState()` | `registration.proof()`, `batchedProof()`, `accountAssetState()` | Breaking | Renamed. |
| `registration.getProofBytes()`, `getBatchedProofBytes()` | `registration.proof().toBytes()`, `batchedProof().toBytes()` | Breaking | Removed. |

### Leg proofs

| v0.1 | v1 | Kind | Note |
|---|---|---|---|
| `state.senderAffirmProof(keys, path, settlementRef, legId, legEnc, assetId, amount)` | `state.senderAffirmationProof(keys, path, { settlementRef, legId }, legEnc, { assetId, amount })` | Breaking | See [Leg proofs](#leg-proofs-take-a-legref-and-a-check-object). |
| `state.senderRevertProof(...)` | `state.senderRevertAffirmationProof(...)` | Breaking | The arguments above. |
| `state.receiverAffirmProof(...)` | `state.receiverAffirmationProof(...)` | Breaking | The arguments above. Binds the leg amount, read from the decrypted leg. |
| `state.senderCounterUpdateProof(...)` | The same name | Breaking | The arguments above. Binds the leg amount, read from the decrypted leg. |
| `state.receiverClaimProof(...)` | The same name | Breaking | The arguments above. |
| `keys.mediatorAffirmationProof(settlementRef, legId, legEnc, accept, assetId, amount)` | `keys.mediatorAffirmationProof({ settlementRef, legId }, legEnc, accept, { assetId, amount }, submitter?)` | Breaking, Additive | Finds the mediator by the account's affirmation key. The optional `submitter` is new, for an instant settlement. |
| Every proof type, `SettlementLegEncrypted`, `SettlementLegsEncrypted` | The same | Breaking | DART v1 wire formats: regenerate, don't reuse v0.1 bytes. |

### Encoding

| v0.1 | v1 | Kind | Note |
|---|---|---|---|
| `toHex()` of the v0.1 types that had it (eight proof types, `SettlementLegEncrypted`) | The same | Breaking | `0x`-prefixed. |
| `fromBytes`, `fromHex` of every type with a SCALE encoding | The same | Breaking | Exact decoding (`TrailingBytes`). `fromBytes` takes only a `Uint8Array`, copied from its contents: v0.1 copied any array-like, and a `Uint8Array` whose `length` lied overwrote WASM memory. A non-string `fromHex` (or `SettlementLegEncrypted.fromBareHex`) argument throws `InvalidInput`, where v0.1 could trap the instance. |
| `AccountLeafPathAndRoot.fromBytes` | The same | Behavior | Returns an `AccountLeafPathAndRoot`; v0.1 returned a `FeeAccountLeafPathAndRoot`, which account proofs rejected. |

### Assets and settlements

| v0.1 | v1 | Kind | Note |
|---|---|---|---|
| `new AssetState(assetId, keys)` | `new AssetState(assetId, keys, frozen?)` | Breaking, Additive | `keys` is the v1 `confidentialAssets.keys(assetId)` value (`.unwrap()` it): `{ encKeys, mediators }` (or the chain's `enc_keys`), with `mediators` the mediators' account public keys, where v0.1 mapped each mediator to an encryption-key index. The object form must be a plain object, and a missing field, or both `encKeys` and `enc_keys`, is `InvalidInput`. The bytes forms take the chain's `Keys` value or its `toU8a()`; a number array is rejected. `frozen` is new, default `false`: pass `assetFrozen(assetId).isSome`. |
| `AssetState.toBytes`, `fromBytes` | The same | Breaking | The encoding gains `frozen`; v0.1 bytes fail to decode. |
| `AssetState.toJson()` | The same | Breaking | Gains `frozen`; `keys.mediators` is an array of account public keys, not v0.1's map. |
| `assetState.auditorCount()` | `assetState.encryptionKeyCount()` | Breaking | Renamed: it counts the auditors' and the mediators' encryption keys together, as it always did. |
| `new SettlementBuilder(memo, blockNumber, root)` | The same | Breaking | A string memo is its UTF-8 bytes, never hex: pass a `0x` memo as bytes, `hexToU8a(memo)`. A value that is neither a string nor a `Uint8Array` throws `InvalidInput`. |
| `SettlementBuilder.build()` | `SettlementBuilder.build(submitter?)` | Behavior, Additive | No longer consumes the builder: after a failed build, fix it and build again; free it with `free()`. Takes an optional `submitter` for an instant settlement. |
| `settlementProof.getMemo()` | `settlementProof.memo()`, or `memoText()` | Breaking | `memo()` returns a `Uint8Array`, where v0.1 returned text or `0x` hex; the new `memoText()` returns the text if it is valid UTF-8. |
| `settlementProof.getBlockNumber()`, `getLegCount()`, `getEncryptedLegs()` | `settlementProof.rootBlock()`, `legCount()`, `encryptedLegs()` | Breaking | Renamed. |
| `LegBuilder.amount` setter | The same | Breaking | Read as a `BalanceLike`; a bad value throws `InvalidInput` and leaves the amount unchanged, where v0.1 wrapped it to 64 bits. |
| `LegBuilder.sender`, `receiver`, `asset` setters | The same | Behavior | Copy the assigned object, which stays usable; v0.1 moved it and freed the caller's object. |
| `LegBuilder.toJSON()`, `toString()`; `SettlementLeg.toJSON()`, `toString()` | Removed | Breaking | `toString()` always threw, since `JSON.stringify` can't serialize the `bigint` amount; read the getters instead. |
| `SettlementLeg` fields | The same | Breaking, Additive | Readonly (assigning is ignored, a `TypeError` in strict mode). `role` is typed `LegRole`. New `roleIndex`. `sender` and `receiver` are `undefined` when the leg hides that party from the sender or receiver decrypting it; read them with `?.`. |
| `leg.tryDecrypt(keys)`, on `SettlementLegEncrypted` and `SettlementLegsEncrypted` | The same | Breaking, Behavior | A leg that hides the counterparty decrypts, where v0.1 returned `undefined`. A malformed leg throws `DecodeFailed`, and one the keys are a party to but can't decrypt `DecryptFailed`, where v0.1 returned `undefined`; `undefined` now means only that the keys aren't its sender or receiver. On `SettlementLegsEncrypted` an error on one leg throws for the whole call, prefixed `Leg {index}: `. |
| `leg.tryDecryptAsMediatorOrAuditor(encKeys, maxAssetId)`, on `SettlementLegEncrypted` and `SettlementLegsEncrypted` | `leg.tryDecryptAsMediatorOrAuditor(encKeys, { maxAssetId, affirmationKey, maxAmount })`, every field optional | Breaking, Additive | v1 encrypts every mediator entry to every asset encryption key, so without `affirmationKey` (the mediator's `accountPublicKey()`) every decrypted leg's role is `Auditor`. A leg over `maxAmount` (which bounds the decryption time) throws `AmountMismatch`, and, for a mediator that passes `affirmationKey`, one over `maxAssetId` `AssetMismatch`, where v0.1 returned `undefined`; without `affirmationKey` a leg over `maxAssetId` is `undefined`, as the search can't tell it from another key's leg. On `SettlementLegsEncrypted` an error on one leg throws for the whole call, prefixed `Leg {index}: `; decrypt legs one by one with `getLeg(index)` to keep the others. |
| `SettlementLegs.getLeg`, `SettlementLegsEncrypted.getLeg` | The same | Breaking | `index` must be an integer `number`; v0.1 returned leg 0 for `"0"` and `undefined` for `-1`. |

### Curve tree paths

| v0.1 | v1 | Kind | Note |
|---|---|---|---|
| `builder.getL()`, `getM()`, `getNodeLocations()`, `getLeafIndices()`, `getMinLeafIndex()` (account or asset leaf path builder) | `builder.l()`, `m()`, `nodeLocations()`, `leafIndices()`, `minLeafIndex()` | Breaking | Renamed. |
| `builder.getMaxLeafIndex()` | `builder.maxLeafIndex()` | Breaking | One past the largest index, so `for (let i = min; i < max; i++)` fetches every leaf; v0.1 returned the largest index itself, so that loop missed the group's last leaf and built a wrong path once the tree held more than 63 leaves. |
| `setRoot`, `setLeaf`, `setNodeAtIndex` of the leaf path builders | The same | Breaking, Additive | Take a `BytesLike` (hex is new) and decode at once (`DecodeFailed`, `TrailingBytes`), where v0.1 failed only at the build. |
| `pathAndRoot.getBlockNumber()` (account or asset) | `pathAndRoot.rootBlock()` | Breaking | Renamed. |
| `assetPathAndRoot.getRoot()` | `assetPathAndRoot.root()` | Breaking | Renamed. |

## Persisted data

| Type | v0.1 bytes in v1 |
|---|---|
| `AccountAssetState` | Rejected. `toBytes()` writes a versioned format (the magic `DWAS`, a format version byte, then the state and its leaf index), and `fromBytes()` throws `UnsupportedStateVersion` for bytes without it. A v0.1 state belongs to keys v1 can't re-create, so move its balance out before the upgrade ([Before you upgrade](#before-you-upgrade)). Check `err.code === 'UnsupportedStateVersion'` to tell the user, instead of hiding the balance. |
| `AssetState` | Rejected. Rebuild it from the chain. |
| Proofs, encrypted legs | Rejected. Regenerate them. |

Persist an account's state with `AccountAssetState.toBytes()`, not `toJson()` or the balance, and its keys as an encrypted key file (`encryptKeyFile`), never the mnemonic or `toSecretKeyHex()` in the clear. A lost v1 state can be rebuilt from the keys and the chain ([Recovering state](README.md#recovering-state)).

## Chain client (builds from source)

`PolymeshClient`, `PolymeshSigner`, the curve tree handles and the transaction results exist only in a build with the `polymesh-client` feature (`./build_with_rust_client.sh`), not in the published package. Their async methods reject with the errors described here.

| v0.1 | v1 | Kind | Note |
|---|---|---|---|
| `PolymeshClient.onboardSigner` | The same, in a `dev-helpers` build | Breaking, Additive | Only in a build with the new `dev-helpers` feature (`FEATURES=dev-helpers ./build_with_rust_client.sh`), with the new `onboardConfidentialRoles`. Both are Alice-signed development-chain helpers. On other chains, onboard identities through the chain's CDD provider and add role claims with `addConfidentialRoleClaims`. The identity and the funding (100,000 POLYX, transferred from Alice) go in one `utility.batchAll`, so they land together or not at all: a signer that already has an identity rejects with `TransactionRefused` (`dispatchError` `'Identity.AlreadyLinked'`), where v0.1's `utility.batch` reported success and funded nothing. Call it only when `identity()` is `null`. |
| Every `PolymeshSigner` transaction, `onboardSigner`, `onboardConfidentialRoles` | The same | Breaking | A transaction the chain refuses rejects with the new code `TransactionRefused`, its `dispatchError` naming the error (`'ConfidentialAssets.SettlementAlreadyExecuted'`); it changed nothing but the fee. `Chain` means the outcome is unknown, and `Internal` a call that couldn't be built. Keep a pending state on `Chain`, and discard it on any other code (see [Pending state](README.md#pending-state-commit-or-discard)). |
| `AccountStateResult.leafIndex()` | The same | Breaking | Read from the `AccountStateUpdated` event; a transaction without one rejects with `Chain`, naming the block it was included in, where v0.1 returned `u64::MAX`. With several such events the last one is read. |
| `registerAccount`, `mediatorAffirmation`, `CreateSettlementResult.settlementRef()` | The same | Breaking | Typed `Promise<string>` and `string` (v0.1: `any`), never `null`: a transaction without its expected event rejects with `Chain`, where v0.1 gave `settlementRef()` `null`. |
| `PolymeshSigner.createAsset(name, symbol, decimals, mediators, auditors, data)` | The same | Breaking | `mediators` and `auditors` are read, not consumed, and take any key form. `data`, a `TextOrBytes`, is hex after a `0x` or `0X` prefix and UTF-8 text otherwise; v0.1 read `0X` as text and stripped every leading `0x`. More encryption keys than an asset takes reject with `InvalidInput` before anything is submitted. |
| `PolymeshClient.newSigner(seed)` | The same | Breaking | A `seed` that isn't a string, or doesn't parse as a seed phrase, a private key or a derivation path, throws `InvalidInput`, whose message never quotes the seed; v0.1 threw a string. |
| `PolymeshSigner` calls made concurrently | The same | Behavior | A call made while another on the same signer is pending waits for it, then submits with the next nonce; v0.1 threw `recursive use of an object`. |
| `PolymeshClient.getAssetState` | The same | Behavior | Also reads the frozen flag, and reads it and the keys at one block. A stored key that isn't on the curve rejects with `DecodeFailed`. |
| `PolymeshClient.getSettlementLegs` | The same | Behavior | Reads the leg count and the legs at one block. Legs that don't match the leg count (none, fewer or more, or legs without a count) reject with `Chain`, where v0.1 returned what it read. |
| `getLeafPathAndRoot` of the three curve trees | The same | Behavior | Without a `blockNumber` it reads at the tree's last update, the block `getLastBlockNumber()` gives, which may not be finalized; `rootBlock()` names it. An unknown block number rejects with `Chain` before any tree read, and so does a tree with no root yet when no `blockNumber` is given. |
| `getLastBlockNumber` of the three curve trees | The same | Breaking | Typed `Promise<number \| null>`: `null` for a tree with no root yet (nothing inserted), where v0.1 returned `0`. |
| `assetCurveTree.getRoot(blockNumber)` | `AssetTreeRoot.fromBytes(await client.getAssetTreeRoot(blockNumber))`, or `.root()` of a `getLeafPathAndRoot(leafIndex, blockNumber)` result | Breaking | Removed. |
| `assetCurveTree.getLeafPath(leafIndex, blockNumber)` | `(await assetCurveTree.getLeafPathAndRoot(leafIndex, blockNumber)).path()` | Breaking | Removed: `getLeafPathAndRoot` reads the leaf, path and root at one block. |
| Chain values that don't convert to their DART type | The same | Behavior | Reject with `DecodeFailed`; v0.1 aborted the WASM instance. |
| Return types in the `.d.ts` | The same | TypeScript | `accountId()`, `blockHash()`, `identity()`, `getAccountIdentity()` and the results above are typed (`string`, `Promise<string \| null>`), not `any`. `accountId()` is an SS58 address. |
| Log lines of the client and curve trees | The same | Behavior | Logged at `debug`, not `info`. |

## New in v1

Each is described in the README or in its `.d.ts` doc comment.

- **Keys**: `generateMnemonic`, `MasterSeed.fromMnemonic`, `fromBytes`, `clear()` and `DART_KEY_PATH_TEMPLATE`; `AccountKeys.toSecretKeyHex` and `fromSecretKeyHex`; the encrypted key file, `encryptKeyFile`, `decryptKeyFile` and `DecryptedKeyFile` ([Backing up keys](README.md#backing-up-keys), [docs/KEY_FILE_FORMAT.md](docs/KEY_FILE_FORMAT.md), and the JSON Schema `@polymesh/dart-wasm/schemas/dart-key-file-v1.schema.json`).
- **Account state**: `setLeafIndex`, `discardPendingState`, `commitment()`, `nullifier()`, `pendingCommitment()` and `counter()` ([Pending state](README.md#pending-state-commit-or-discard)).
- **Recovery**: `AccountKeys.deriveAccountAssetState`, the `counter` argument of `accountAssetRegistration`, `AccountAssetState.upcomingNullifiers` and `applyObservedTransition`, and `nullifierPrefix` ([Recovering state](README.md#recovering-state), [docs/RECOVERY.md](docs/RECOVERY.md)).
- **Proofs**: `receiverRevertAffirmationProof`, `instantSenderAffirmationProof` and `instantReceiverAffirmationProof` ([Flows](README.md#flows), [Revert refusals](README.md#revert-refusals)). The instant settlement: `InstantSettlementProofBuilder`, `InstantSettlementProof`, `SettlementProof.settlementRef()`, and the `submitter` argument of `SettlementBuilder.build`, the two instant affirmation proofs and `mediatorAffirmationProof`. `revealedAssetMediatorAffirmationProof` affirms a leg whose asset ID is revealed. Every proof that updates an account state has `nullifier()`, `updatedCommitment()`, `rootBlock()`, `legRef()` and `updateKind()`, to match it to its chain event. `legRef()` is a `LegRef` on the eight leg proofs and on `MediatorAffirmationProof`, so it passes straight back to a leg proof builder, and `undefined` on `AssetMintingProof`.
- **Legs**: `SettlementLegEncrypted.identifyRole` and `mediatorIndex`, `SettlementLeg.roleIndex`, `SettlementProof.memoText()`, and the `affirmationKey` and `maxAmount` decrypt options.
- **Assets and paths**: `AssetState.isFrozen()` and `mediatorIndex`, `AssetLeafPathAndRoot.path()`, `FeeAccountLeafPathAndRoot.rootBlock()`, and `toHex`/`fromHex` on every type with a SCALE encoding.
- **TypeScript**: the exported types `AccountIdLike`, `BalanceLike`, `BytesLike`, `DidLike`, `TextOrBytes`, the key `...Like` types, `AssetKeysLike`, `LegRef`, `LegRefLike`, `LegCheck`, `DecryptOptions`, `ObservedTransition`, `TransitionKind`, `LegRole`, `DartWasmError` and `DartErrorCode`, and camelCase parameter names.
- **Chain client** (builds from source): `PolymeshSigner.addConfidentialRoleClaims`, `receiverRevert`, `instantSenderAffirmation`, `instantReceiverAffirmation`, `executeInstantSettlement` (with `InstantSettlementResult`), `verifyInstantSettlement` and `accountIdBytes`; `PolymeshClient.onboardConfidentialRoles` (`dev-helpers` builds), `getAccountTreeHeight`, `getAssetTreeHeight` and `getLegMediatorIndex`; `AccountStateResult.commitment()`.

## Building from source

The Cargo features changed: the client build generates its chain API from metadata checked into the repository, so it needs no node, and the development-chain helpers (`onboardSigner`, `onboardConfidentialRoles`) need the new `dev-helpers` feature. [DEVELOPMENT.md](https://github.com/PolymeshAssociation/confidential-assets-wasm/blob/main/DEVELOPMENT.md#polymeshclient-feature-optional) describes the features and the build.
