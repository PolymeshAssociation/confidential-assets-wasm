// The public API of @polymesh/dart-wasm: the generated .d.ts of the Node.js build (pkg-node/,
// default features). Don't edit it: rebuild and run `npm run api:snapshot`. CI fails when the
// build differs from it. A breaking change here needs a MIGRATION.md entry (DEVELOPMENT.md).

/* tslint:disable */
/* eslint-disable */

/** A balance: a `bigint`, a non-negative safe-integer `number`, or a decimal or `0x` hex string. */
export type BalanceLike = bigint | number | string;
/** Bytes: a `Uint8Array`, or a hex string with an optional `0x`/`0X` prefix. */
export type BytesLike = Uint8Array | string;
/** A 32-byte identity (DID), as `BytesLike`. */
export type DidLike = BytesLike;
/** Text or bytes: a `Uint8Array`, or a string, which is UTF-8 text. (`PolymeshSigner.createAsset`'s `data` reads a string starting with `0x`/`0X` as hex; see its docs.) */
export type TextOrBytes = Uint8Array | string;
/** A Polkadot.js `Codec`, or any object whose `toU8a()` returns the SCALE encoding. */
export interface ToU8a { toU8a(): Uint8Array; }
/** An account public key: an `AccountPublicKey`, its 32 bytes (`BytesLike` or an `ArrayBuffer`), or a `Codec` of them. Must be a point on the curve. */
export type AccountPublicKeyLike = AccountPublicKey | BytesLike | ArrayBuffer | ToU8a;
/** An encryption public key: an `EncryptionPublicKey`, its 32 bytes (`BytesLike` or an `ArrayBuffer`), or a `Codec` of them. Must be a point on the curve. */
export type EncryptionPublicKeyLike = EncryptionPublicKey | BytesLike | ArrayBuffer | ToU8a;
/** An account's two public keys: an `AccountPublicKeys`, their 64-byte SCALE encoding (`BytesLike` or an `ArrayBuffer`), a `Codec` of it, or the `toJs()` object. */
export type AccountPublicKeysLike = AccountPublicKeys | BytesLike | ArrayBuffer | ToU8a | { accountPublicKey: AccountPublicKeyLike; encryptionPublicKey: EncryptionPublicKeyLike };
/** An asset's keys, as `new AssetState` takes them: the SCALE encoding of the chain's `confidentialAssets.keys(assetId)` value (`BytesLike`, an `ArrayBuffer`, or a `Codec` such as the `Keys` value itself), or an object of keys: `encKeys` (or the chain's name, `enc_keys`), the auditor and mediator encryption public keys, and `mediators`, the mediator account public keys, each in any form its key class takes. */
export type AssetKeysLike = BytesLike | ArrayBuffer | ToU8a | { encKeys: readonly EncryptionPublicKeyLike[]; mediators: readonly AccountPublicKeyLike[] } | { enc_keys: readonly EncryptionPublicKeyLike[]; mediators: readonly AccountPublicKeyLike[] };
/** A type-only brand: without it the key classes are structurally alike, so TypeScript would accept one for another (an `AccountPublicKeys` or an `EncryptionPublicKey` as an `AccountPublicKeyLike`), which throws `InvalidInput` at runtime. The symbol isn't exported and the property doesn't exist at runtime. */
declare const keyClass: unique symbol;
export interface AccountPublicKey { readonly [keyClass]: 'AccountPublicKey'; }
export interface EncryptionPublicKey { readonly [keyClass]: 'EncryptionPublicKey'; }
export interface AccountPublicKeys { readonly [keyClass]: 'AccountPublicKeys'; }
/** Keeps `keyClass` private: a `.d.ts` module with an `export {}` exports only what is marked `export`. */
export {};
/** Every error raised by the library's own code: an `Error` with `name` `"DartWasmError"` and a `code`. Errors raised by the wasm-bindgen glue are plain `Error`s or `TypeError`s without a `code`: argument-type and object-lifetime errors (an object of the wrong class, an object used after `free()` or `clear()`, or reentrant use of an object), and the generated `toString()` of `LegBuilder` and `SettlementLeg`, which cannot serialize their `bigint` amount. Treat them as programming errors. */
export interface DartWasmError extends Error {
    name: 'DartWasmError';
    code: DartErrorCode;
    /** Set on a `TransactionRefused` only: the chain's name for its dispatch error, `<Pallet>.<Error>` for a pallet's error (such as `'ConfidentialAssets.SettlementAlreadyExecuted'`), or a `DispatchError` variant such as `'BadOrigin'`. */
    dispatchError?: string;
}
/** A settlement leg, as a leg proof's `legRef()` returns it (an account state proof or a `MediatorAffirmationProof`). */
export interface LegRef {
    /** The settlement reference: hex of its 32 bytes, `0x`-prefixed and lowercase. */
    settlementRef: string;
    /** The leg's index in the settlement. */
    legId: number;
}
/** A settlement leg, as the leg proof builders take it: a `LegRef` as a proof's `legRef()` returns it, or the same object with `settlementRef` as any `BytesLike`. It must be a plain object; other properties are ignored. */
export interface LegRefLike {
    /** The 32-byte settlement reference, as a `Uint8Array` or a hex string with an optional `0x`/`0X` prefix. */
    settlementRef: BytesLike;
    /** The leg's index in the settlement, an integer from 0 to 255. */
    legId: number;
}
/** What a leg proof builder checks the decrypted leg against. It must be a plain object; other properties are ignored. */
export interface LegCheck {
    /** The leg's asset, an integer from 0 to 2^32 - 1: a leg of another asset throws `AssetMismatch`. */
    assetId: number;
    /** The leg's amount: a leg with another amount throws `AmountMismatch`. `null`, `undefined` or absent skips the check. */
    amount?: BalanceLike | null;
}
/** The options of `tryDecryptAsMediatorOrAuditor`, on `SettlementLegEncrypted` and `SettlementLegsEncrypted`. It must be a plain object. `null` and `undefined`, for the object or any field, mean the option is absent; other properties are ignored. */
export interface DecryptOptions {
    /** The mediator's account (affirmation) public key. With it a leg the account mediates reports the `Mediator` role and the mediator's index; without it every decrypted leg reports `Auditor`. */
    affirmationKey?: AccountPublicKeyLike | null;
    /** The largest asset ID to accept, an integer from 0 to 2^32 - 1. A leg the key decrypts with a larger asset ID throws `AssetMismatch`. It is a validity bound, not a speed-up: it does not shorten decryption of legs the key can't decrypt, which are searched over every asset ID to tell `AssetMismatch` from not a party. On `SettlementLegsEncrypted` it applies to every leg. */
    maxAssetId?: number | null;
    /** The largest amount to accept. It bounds the amount search, whose time grows with it: pass the asset's total supply. A leg the key decrypts with a larger amount throws `AmountMismatch`. On `SettlementLegsEncrypted` it applies to every leg, whatever its asset: for legs of several assets pass the largest total supply among them, or leave it out. */
    maxAmount?: BalanceLike | null;
}
/** One account state update observed on chain, for `AccountAssetState.applyObservedTransition`. It must be a plain object; other properties are ignored. */
export interface ObservedTransition {
    /** The update's kind. */
    kind: TransitionKind;
    /** The minted amount for `AssetMinting`, otherwise the decrypted leg amount. Leave it out for `ReceiverAffirmation`, `SenderUpdateCounter` and `ReceiverRevertAffirmation` (`null` and `undefined` both mean no amount); every other kind requires it. */
    amount?: BalanceLike | null;
    /** The leaf the update inserted: hex of the 32-byte commitment, as `commitment()` returns it. */
    newCommitment: string;
    /** That leaf's index. */
    leafIndex: bigint;
}


/**
 * A party's role in a settlement leg, as `SettlementLeg.role` names it.
 *
 * - `Sender`: The leg's sender.
 * - `Receiver`: The leg's receiver.
 * - `Mediator`: One of the leg's mediators, which affirms or rejects it.
 * - `Auditor`: An auditor, or a mediator that decrypted without its affirmation key.
 */
export type LegRole = 'Sender' | 'Receiver' | 'Mediator' | 'Auditor';


/**
 * The kind of an observed account state update, as the indexer's `ConfidentialAccountStateUpdateKind` names it (case-sensitive). `AccountAssetRegistration` isn't one: use `AccountKeys.deriveAccountAssetState`.
 *
 * - `AssetMinting`: A mint to the issuer's account: the balance grows by the amount.
 * - `SenderAffirmation`: A sender affirms a leg: the balance falls by the amount, one more leg pending.
 * - `ReceiverAffirmation`: A receiver affirms a leg: one more leg pending.
 * - `SenderUpdateCounter`: A sender clears a finished leg: one less leg pending.
 * - `ReceiverClaim`: A receiver claims a leg: the balance grows by the amount, one less leg pending.
 * - `SenderRevertAffirmation`: A sender reverts its affirmation: the balance grows by the amount, one less leg pending.
 * - `ReceiverRevertAffirmation`: A receiver reverts its affirmation: one less leg pending.
 * - `InstantSenderAffirmation`: A sender affirms a leg of an instant settlement: the balance falls by the amount.
 * - `InstantReceiverAffirmation`: A receiver affirms a leg of an instant settlement: the balance grows by the amount.
 */
export type TransitionKind = 'AssetMinting' | 'SenderAffirmation' | 'ReceiverAffirmation' | 'SenderUpdateCounter' | 'ReceiverClaim' | 'SenderRevertAffirmation' | 'ReceiverRevertAffirmation' | 'InstantSenderAffirmation' | 'InstantReceiverAffirmation';


/**
 * The stable `code` of a `DartWasmError`.
 *
 * - `InvalidInput`: An argument is malformed or out of range.
 * - `DecodeFailed`: Bytes don't decode as the expected type.
 * - `TrailingBytes`: Bytes decode, but data follows the value.
 * - `UnsupportedStateVersion`: A persisted state has a version this library doesn't read.
 * - `DecryptFailed`: An encrypted value couldn't be decrypted with the given key.
 * - `AssetMismatch`: A settlement leg is for a different asset than the state.
 * - `AmountMismatch`: A settlement leg has a different amount than expected.
 * - `NotMediator`: The key isn't a mediator of the leg.
 * - `NoPendingState`: The state has no pending update to commit or roll back.
 * - `CommitmentMismatch`: A commitment doesn't match the state.
 * - `ProofFailed`: Generating or verifying a DART proof failed.
 * - `UnknownTransitionKind`: A state transition kind this library doesn't know.
 * - `Chain`: A chain query failed, or a submitted transaction's outcome is unknown.
 * - `TransactionRefused`: The chain refused a submitted transaction: it changed nothing but the fee.
 * - `InvalidPassword`: The wrong key file password, or a key file whose encrypted data was modified.
 * - `UnsupportedFormat`: A key file version, encoding or scrypt parameter set this library doesn't support.
 * - `KeyMismatch`: Public keys that don't match their secret keys.
 * - `Internal`: A bug or an unavailable platform facility, such as the random number generator.
 */
export type DartErrorCode = 'InvalidInput' | 'DecodeFailed' | 'TrailingBytes' | 'UnsupportedStateVersion' | 'DecryptFailed' | 'AssetMismatch' | 'AmountMismatch' | 'NotMediator' | 'NoPendingState' | 'CommitmentMismatch' | 'ProofFailed' | 'UnknownTransitionKind' | 'Chain' | 'TransactionRefused' | 'InvalidPassword' | 'UnsupportedFormat' | 'KeyMismatch' | 'Internal';



/**
 * Contains both the registration proof and the resulting account asset state when
 * registering an account for a specific confidential asset.
 *
 * This is returned by `AccountKeys.accountAssetRegistration()` and provides everything
 * needed to register the account on-chain and track the resulting state locally.
 *
 * # Example
 * ```javascript
 * const registration = accountKeys.accountAssetRegistration(assetId, did);
 *
 * // Get the proof to submit on-chain
 * const proof = registration.proof();
 * const results = await signer.registerAccountAsset(proof);
 *
 * // Get the state to track locally
 * const accountState = registration.accountAssetState();
 * accountState.setLeafIndex(results.leafIndex());
 * ```
 */
export class AccountAssetRegistration {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Gets the resulting account asset state that should be tracked locally.
     *
     * After submitting the registration proof on-chain, record the leaf index from the
     * transaction results with `setLeafIndex()`. A registration has no pending state to commit.
     *
     * # Returns
     * An `AccountAssetState` object that can be used to track the account's
     * confidential balance and generate future proofs.
     *
     * # Example
     * ```javascript
     * const accountState = registration.accountAssetState();
     *
     * // After submitting the proof
     * const results = await signer.registerAccountAsset(registration.proof());
     * accountState.setLeafIndex(results.leafIndex());
     *
     * // Now you can use the state for future operations
     * console.log('Balance:', accountState.balance());
     * ```
     */
    accountAssetState(): AccountAssetState;
    /**
     * Gets the registration proof as a batched proof (containing a single proof).
     *
     * This is useful if you want to combine multiple registration proofs into a single
     * batched transaction later.
     *
     * # Returns
     * A `BatchedAccountAssetRegistrationProof` containing this single proof.
     *
     * # Example
     * ```javascript
     * const batchedProof = registration.batchedProof();
     * ```
     */
    batchedProof(): BatchedAccountAssetRegistrationProof;
    /**
     * Gets the registration proof that can be submitted to the blockchain.
     *
     * # Returns
     * An `AccountAssetRegistrationProof` object.
     *
     * # Example
     * ```javascript
     * const proof = registration.proof();
     * const results = await signer.registerAccountAsset(proof);
     * ```
     */
    proof(): AccountAssetRegistrationProof;
}

/**
 * A zero-knowledge proof that registers an account for a specific confidential asset.
 *
 * This proof demonstrates that the account holder has the authority to participate
 * in transactions for the specified asset without revealing their identity or other
 * sensitive information. The proof must be submitted via `PolymeshSigner.registerAccountAsset()`.
 *
 * # Example
 * ```javascript
 * // Generated from AccountKeys
 * const registration = accountKeys.accountAssetRegistration(assetId, did);
 * const proof = registration.proof();
 *
 * // Submit to blockchain
 * const results = await signer.registerAccountAsset(proof);
 * ```
 */
export class AccountAssetRegistrationProof {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Deserializes a value from its SCALE encoding, as produced by `toBytes()`.
     *
     * # Errors
     * * `DecodeFailed` if the bytes don't decode.
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): AccountAssetRegistrationProof;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if the string isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): AccountAssetRegistrationProof;
    /**
     * Serializes the value to its SCALE encoding.
     *
     * # Returns
     * A `Uint8Array` containing the SCALE-encoded value.
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
}

/**
 * Manages the confidential account state for a specific asset.
 *
 * This type tracks an account's confidential balance for a particular asset, including
 * pending transaction states. It's used to generate proofs for minting, settlements,
 * and other confidential asset operations. The state must be kept in sync with the
 * on-chain account tree by committing pending states after successful transactions.
 *
 * # Example
 * ```javascript
 * // Get account asset state from registration
 * const registration = issuerKeys.accountAssetRegistration(assetId, issuerDid);
 * const accountState = registration.accountAssetState();
 *
 * // After registering, record the account's leaf index
 * const results = await issuer.registerAccountAsset(registration.proof());
 * accountState.setLeafIndex(results.leafIndex());
 *
 * // After each later transaction, commit the proof's pending state
 * const minted = await issuer.mintAsset(
 *   accountState.assetMintingProof(issuerKeys, path, issuerDid, 1000n),
 * );
 * accountState.commitPendingState(minted.leafIndex());
 *
 * // Check the balance
 * console.log('Balance:', accountState.balance());
 * ```
 */
export class AccountAssetState {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Replays one account state update observed on chain (or in an indexer), and accepts it only
     * if it reproduces the leaf the chain inserted.
     *
     * It applies the transition `kind`, moving `amount`, to this state, and compares the new
     * state's commitment with `newCommitment`. Only an exact match is accepted: then the new
     * state becomes the current state, any pending state is dropped (the chain's update is what
     * happened, whether or not the pending state was the same transaction), and the leaf index
     * is set to `leafIndex`. On any error, nothing changes.
     *
     * What this verifies is the cryptographic state: the balance, the counter and the randomness
     * are accepted only if they reproduce `newCommitment`, so a wrong or malicious indexer can't
     * make the host adopt a wrong state, only stop replay with `CommitmentMismatch`. The leaf
     * index is not verified: `leafIndex` is taken as given and is saved by `toBytes()`. Before
     * persisting the recovered state (step 3 of `docs/RECOVERY.md`), check that the chain's
     * account leaf at `leafIndex()` equals `commitment()`. A wrong leaf index can't move funds:
     * the next proof built from it would fail verification.
     *
     * It also resynchronises a state whose transaction landed but whose `commitPendingState` was
     * never called (say, the tab closed): replay the update, and the pending state is cleared.
     *
     * # Arguments
     * * `transition` - An `ObservedTransition`, a plain object, as the indexer's
     *   `ConfidentialAccountStateUpdate` gives it. Other properties are ignored.
     *   * `kind` - The update's `ConfidentialAccountStateUpdateKind` name, case-sensitive:
     *     `"AssetMinting"`, `"SenderAffirmation"`, `"ReceiverAffirmation"`,
     *     `"SenderUpdateCounter"`, `"ReceiverClaim"`, `"SenderRevertAffirmation"`,
     *     `"ReceiverRevertAffirmation"`, `"InstantSenderAffirmation"` or
     *     `"InstantReceiverAffirmation"`.
     *   * `amount` - A `BalanceLike`: the minted amount for `AssetMinting` (public in the update),
     *     otherwise the leg amount decrypted from the update's leg. Required for the kinds that
     *     move an amount, and must be left out (`undefined` or `null`) for `ReceiverAffirmation`,
     *     `SenderUpdateCounter` and `ReceiverRevertAffirmation`: `null` and `undefined` both
     *     mean no amount.
     *   * `newCommitment` - The leaf the update inserted, as a hex string (32 bytes, with an
     *     optional `0x` or `0X` prefix and digits in either case), as `commitment()` returns it.
     *   * `leafIndex` - That leaf's index, a `bigint`. Indexers usually return IDs as strings:
     *     wrap them with `BigInt(...)`, since a string or a `number` is rejected.
     *
     * # Errors
     * * Throws an `InvalidInput` error if `transition` isn't a plain object (an array or a class
     *   instance isn't), if reading a field throws, if a field has the wrong
     *   type (nothing is coerced: a `number` isn't a leaf index), if
     *   `newCommitment` isn't hex, if `amount` is missing or present against the rules above or
     *   is more than the maximum balance, or if `kind` is `"AccountAssetRegistration"` (that is
     *   the initial state: use `AccountKeys.deriveAccountAssetState`).
     * * Throws an `UnknownTransitionKind` error for any other `kind`.
     * * Throws a `DecodeFailed` error if `newCommitment` is hex of a length other than 32 bytes.
     * * Throws a `CommitmentMismatch` error if the new state's commitment isn't `newCommitment`,
     *   or if the update can't follow this state at all (it would take the balance or the
     *   counter out of range): the update, the amount or this state is wrong. Stop replaying.
     *
     * # Example
     * ```javascript
     * for (const u of updates) { // in nullifier order, from state.upcomingNullifiers(...)
     *   const amount = u.kind === 'AssetMinting' ? u.amount : decryptedLegAmount(u.leg);
     *   state.applyObservedTransition({
     *     kind: u.kind,
     *     amount, // leave out for ReceiverAffirmation, SenderUpdateCounter, ReceiverRevertAffirmation
     *     newCommitment: u.leaf.value,
     *     leafIndex: BigInt(u.leaf.leafIndex),
     *   });
     * }
     * ```
     */
    applyObservedTransition(transition: ObservedTransition): void;
    /**
     * Gets the asset ID associated with this account state.
     *
     * # Returns
     * The numeric asset ID (as a number).
     *
     * # Example
     * ```javascript
     * const assetId = accountState.assetId();
     * console.log('Asset ID:', assetId);
     * ```
     */
    assetId(): number;
    /**
     * Generates a zero-knowledge proof for minting new assets to this account.
     *
     * This proof demonstrates that the account holder has the authority to mint
     * assets without revealing the amount or account details. The proof must be
     * submitted via `PolymeshSigner.mintAsset()`.
     *
     * # Arguments
     * * `keys` - The account keys proving ownership of this account.
     * * `path` - The curve tree path from the account leaf to the tree root, obtained
     *   from `AccountCurveTree.getLeafPathAndRoot()`.
     * * `did` - The identity ID (DID) of the account holder. Accepts:
     *   - Hex string with or without "0x" prefix (e.g., "0x1234...")
     *   - 32-byte `Uint8Array`
     * * `amount` - The amount to mint. Accepts:
     *   - JavaScript number (e.g., `1000`)
     *   - JavaScript BigInt (e.g., `1000n`)
     *   - Decimal string (e.g., `"1000"`)
     *   - Hex string with 0x prefix (e.g., `"0x3e8"`)
     *
     * # Returns
     * An `AssetMintingProof` that can be submitted to the blockchain.
     *
     * # Errors
     * * Throws `ProofFailed` if the proof generation fails.
     * * Throws `InvalidInput` if the amount isn't a valid `BalanceLike`, or the DID isn't 32 bytes.
     *
     * # Example
     * ```javascript
     * const leafIndex = issuerAccountState.leafIndex();
     * const path = await accountCurveTree.getLeafPathAndRoot(leafIndex);
     * const mintAmount = 1000000n;
     *
     * const mintingProof = issuerAccountState.assetMintingProof(
     *   issuerKeys,
     *   path,
     *   issuerDid,
     *   mintAmount
     * );
     *
     * const results = await issuer.mintAsset(mintingProof);
     * issuerAccountState.commitPendingState(results.leafIndex());
     * ```
     */
    assetMintingProof(keys: AccountKeys, path: AccountLeafPathAndRoot, did: DidLike, amount: BalanceLike): AssetMintingProof;
    /**
     * Gets the current confidential balance for this account asset.
     *
     * # Returns
     * The balance, as a `bigint`.
     *
     * # Example
     * ```javascript
     * const balance = accountState.balance();
     * console.log('Current balance:', balance);
     * ```
     */
    balance(): bigint;
    /**
     * Commits the pending state change to the current state and sets the leaf index.
     *
     * After a successful transaction that modifies the account state (e.g., minting,
     * affirming a settlement), call this method with the new leaf index from the
     * transaction results. This updates the local state to match the on-chain state.
     *
     * # Arguments
     * * `leafIndex` - The new leaf index from the transaction results. Every value,
     *   including `2n ** 64n - 1n`, is an ordinary leaf index.
     *
     * # Errors
     * * Throws `InvalidInput` if `leafIndex` isn't a `bigint` from 0 to 2^64 - 1 (nothing is
     *   coerced or wrapped: `-1n`, `2n ** 64n`, `7` and `"7"` all throw).
     * * Throws `NoPendingState` if there is no pending state (no proof was built since the
     *   last commit or discard, or the state was just registered: use `setLeafIndex()` for
     *   that).
     *
     * On either error the state, the pending state and the leaf index are left unchanged.
     *
     * # Example
     * ```javascript
     * // Generate and submit a minting proof
     * const mintingProof = accountState.assetMintingProof(keys, path, did, 1000n);
     * const results = await signer.mintAsset(mintingProof);
     *
     * // Commit the pending state with the new leaf index
     * accountState.commitPendingState(results.leafIndex());
     * ```
     */
    commitPendingState(leafIndex: bigint): void;
    /**
     * Gets the commitment of the current state: the leaf the chain stores in the account curve
     * tree for it.
     *
     * Compare it with the chain's account tree leaf to detect stale local state.
     *
     * # Returns
     * `0x` + the lowercase hex of the SCALE-encoded `AccountStateCommitment` (32 bytes, a
     * compressed curve point), the encoding the chain stores.
     *
     * # Errors
     * * Throws `Internal` if the state is corrupted and has no valid commitment.
     *
     * # Example
     * ```javascript
     * const commitment = accountState.commitment(); // '0x…' (64 hex digits)
     * ```
     */
    commitment(): string;
    /**
     * Gets the pending-transaction counter of the current state: the number of settlement legs
     * this account has affirmed, as sender or receiver, that are not finished for it yet. A
     * sender or receiver affirmation adds one; a claim, a sender counter update, a sender revert
     * or a receiver revert takes one away. Instant affirmations leave it unchanged.
     *
     * # Returns
     * The counter, as a `number`.
     *
     * # Errors
     * * Throws `Internal` if the counter does not fit in 32 bits (only a corrupted state can
     *   have such a counter).
     *
     * # Example
     * ```javascript
     * const counter = accountState.counter();
     * ```
     */
    counter(): number;
    /**
     * Drops the pending state change, keeping the current state and the leaf index.
     *
     * Use it when the transaction a proof was built for failed or was never submitted, and after
     * a proof builder throws: DART sets the pending state before generating the proof, so a
     * build that fails partway may still leave one.
     *
     * # Returns
     * `true` if a pending state was dropped, `false` if there was none.
     *
     * # Example
     * ```javascript
     * try {
     *   const results = await signer.mintAsset(mintingProof);
     *   accountState.commitPendingState(results.leafIndex());
     * } catch (e) {
     *   // The chain refused the transaction, so nothing changed on chain. If the outcome is
     *   // unknown instead (a client-side failure after the transaction may have landed), keep
     *   // the pending state: look up `mintingProof.nullifier()` on chain, and resync with
     *   // `applyObservedTransition` if it landed, or discard once you know it didn't.
     *   accountState.discardPendingState();
     *   throw e;
     * }
     * ```
     */
    discardPendingState(): boolean;
    /**
     * Deserializes account asset state written by `toBytes()`.
     *
     * # Arguments
     * * `bytes` - A `Uint8Array` from `toBytes()`.
     *
     * # Returns
     * The deserialized `AccountAssetState` object.
     *
     * # Errors
     * * `UnsupportedStateVersion` if the bytes were saved by a pre-v1 build (message "state saved
     *   by a pre-v1 build; run recovery") or carry an unknown format version. Run state recovery
     *   (with an indexer: `AccountKeys.deriveAccountAssetState` and `upcomingNullifiers`, then
     *   `applyObservedTransition` to replay the account's updates) or use a new account;
     *   re-registering the same account for the asset is rejected by the chain
     *   (`AccountAssetAlreadyRegistered`). Check
     *   `err.code === 'UnsupportedStateVersion'` to offer recovery instead of hiding the balance.
     * * `DecodeFailed` if the bytes are corrupted or truncated.
     * * `TrailingBytes` if data follows the state.
     *
     * # Example
     * ```javascript
     * const storedBytes = JSON.parse(localStorage.getItem('accountState'));
     * const accountState = AccountAssetState.fromBytes(new Uint8Array(storedBytes));
     * ```
     */
    static fromBytes(bytes: Uint8Array): AccountAssetState;
    /**
     * Checks if there is a pending state change that hasn't been committed yet.
     *
     * A pending state exists after generating a proof but before committing the
     * transaction results. This is useful to prevent generating multiple proofs
     * before committing the first one.
     *
     * # Returns
     * `true` if there's a pending state change, `false` otherwise.
     *
     * # Example
     * ```javascript
     * if (accountState.hasPendingState()) {
     *   console.log('Warning: Pending state exists. Commit or discard before generating new proofs.');
     * }
     * ```
     */
    hasPendingState(): boolean;
    /**
     * Generates a zero-knowledge proof for the receiver to affirm a settlement leg and receive
     * its amount at once.
     *
     * The balance goes up by the leg amount when the proof's pending state is committed, and
     * `counter()` is unchanged: unlike `receiverAffirmationProof()`, no `receiverClaimProof()`
     * follows.
     *
     * The chain (`confidentialAssets.instantReceiverAffirmation`) accepts it only as the
     * settlement's **last pending affirmation**, and executes the settlement in the same
     * transaction:
     * * Every other party of every leg of the settlement, mediators included, must have
     *   affirmed already, with an ordinary affirmation. So only one party of a settlement can
     *   affirm instantly with this call. To settle a whole settlement in one transaction
     *   instead, build every party's affirmation with the submitting signer's account as
     *   `submitter`, bundle them with `InstantSettlementProofBuilder`, and submit the bundle
     *   with `executeInstantSettlement`.
     * * The chain first checks that the settlement has exactly one pending affirmation left,
     *   and otherwise refuses with `NotLastPendingAffirmation`. That is the usual refusal, also
     *   for a settlement that is unknown, executed or rejected: the chain drops the count when
     *   the settlement executes or is rejected. So `SettlementNotPending`, `AlreadyRejected`
     *   and `AlreadyFinalized`, which the pallet also has, don't occur here in practice.
     * * With one affirmation left, `InvalidAffirmationStatusTransition` means this account has
     *   already affirmed this leg (the one left is someone else's), and `LegNotFound` means the
     *   settlement has no leg `legId`.
     * * Then this leg is finished for this account at once, and the settlement executes. The
     *   parties that affirmed the ordinary way still finish their own legs (receivers claim
     *   with `receiverClaimProof()`, senders update their counter with
     *   `senderCounterUpdateProof()`); the settlement is finalized once they all have.
     *
     * A refused instant affirmation still pays the transaction fee: the chain refuses it once
     * the transaction is included. So check before building, as the example does:
     * `api.query.confidentialAssets.settlementPendingAffirmations(settlementRef)` must be `1`,
     * and `api.query.confidentialAssets.legAffirmationStatus(settlementRef, legId, 'Receiver')`
     * must be `Pending`. The check is a snapshot: another party can still reject the settlement
     * (by reverting its affirmation) before the transaction is included, and then the chain
     * refuses this one with `NotLastPendingAffirmation`.
     *
     * This method can't see the settlement on chain. A refused affirmation still builds a proof
     * and leaves a pending state, and the refused transaction changes nothing on chain: if the
     * chain refuses it, call `discardPendingState()`.
     *
     * Submit the proof with `PolymeshSigner.instantReceiverAffirmation()`, or as the
     * `confidentialAssets.instantReceiverAffirmation` extrinsic with Polkadot.js
     * (`proof.toHex()`).
     *
     * It takes the same arguments as `receiverAffirmationProof()`, and checks them in the same order,
     * with the same errors.
     *
     * # Arguments
     * * `keys` - The account keys proving ownership of this account.
     * * `path` - The curve tree path from the account leaf to the tree root.
     * * `legRef` - The leg, `{ settlementRef, legId }`: a `LegRef` as a proof's `legRef()` returns
     *   it. `settlementRef` is the 32-byte settlement reference, as a `Uint8Array` or a hex string
     *   with an optional `0x`/`0X` prefix, and `legId` the leg's index in the settlement, an
     *   integer from 0 to 255.
     * * `legEnc` - The encrypted settlement leg.
     * * `check` - What the decrypted leg must hold, `{ assetId, amount? }`: `assetId`, an integer
     *   from 0 to 2^32 - 1, must be the leg's asset, and `amount`, a `BalanceLike`, if given (not
     *   `null` or `undefined`), the leg's amount.
     *
     * # Returns
     * An `InstantReceiverAffirmationProof` that can be submitted via
     * `PolymeshSigner.instantReceiverAffirmation()`.
     *
     * # Errors
     * * Throws `InvalidInput` if `legRef` or `check` isn't a plain object, or one of their fields
     *   is invalid. The arguments are checked before the leg is decrypted.
     * * Throws `DecryptFailed` if the keys can't decrypt the leg as its receiver.
     * * Throws `AssetMismatch` if the leg's asset isn't `check.assetId`.
     * * Throws `AmountMismatch` if `check.amount` is given and isn't the leg's amount.
     * * Throws `ProofFailed` if proof generation fails.
     *
     * # Example
     * ```javascript
     * // Before building: is this the settlement's last pending affirmation? (A snapshot.)
     * const pending = await api.query.confidentialAssets.settlementPendingAffirmations(
     *   settlementRef
     * );
     * const status = await api.query.confidentialAssets.legAffirmationStatus(
     *   settlementRef, 0, 'Receiver'
     * );
     * if (pending.toNumber() !== 1 || status.isNone || !status.unwrap().isPending) {
     *   // The settlement isn't pending, other parties have yet to affirm (affirm with
     *   // `receiverAffirmationProof()` instead), or this account has already affirmed the leg.
     *   throw new Error(
     *     "An instant affirmation would be refused: not the settlement's last pending " +
     *     'affirmation for this receiver'
     *   );
     * }
     *
     * const proof = receiverAccountState.instantReceiverAffirmationProof(
     *   receiverKeys,
     *   path,
     *   { settlementRef, legId: 0 },
     *   encryptedLeg,
     *   { assetId }, // no amount: take the leg's
     * );
     *
     * try {
     *   const results = await receiver.instantReceiverAffirmation(proof);
     *   receiverAccountState.commitPendingState(results.leafIndex());
     * } catch (err) {
     *   // Refused by the chain (`TransactionRefused`, `err.dispatchError` such as
     *   // `'ConfidentialAssets.NotLastPendingAffirmation'`): nothing changed on chain, so
     *   // drop the pending state. A `Chain` error is an unknown outcome (the transaction may
     *   // have landed): keep it, look up `proof.nullifier()` and resync with
     *   // `applyObservedTransition` if it landed, or call `discardPendingState()` once you
     *   // know it didn't.
     *   if (err.code === 'TransactionRefused') {
     *     receiverAccountState.discardPendingState();
     *   }
     *   throw err;
     * }
     * ```
     */
    instantReceiverAffirmationProof(keys: AccountKeys, path: AccountLeafPathAndRoot, legRef: LegRefLike, legEnc: SettlementLegEncrypted, check: LegCheck, submitter?: BytesLike | null): InstantReceiverAffirmationProof;
    /**
     * Generates a zero-knowledge proof for the sender to affirm a settlement leg and send its
     * amount at once.
     *
     * The balance goes down by the leg amount when the proof's pending state is committed, and
     * `counter()` is unchanged: unlike `senderAffirmationProof()`, no `senderCounterUpdateProof()`
     * follows.
     *
     * The chain (`confidentialAssets.instantSenderAffirmation`) accepts it only as the
     * settlement's **last pending affirmation**, and executes the settlement in the same
     * transaction:
     * * Every other party of every leg of the settlement, mediators included, must have
     *   affirmed already, with an ordinary affirmation. So only one party of a settlement can
     *   affirm instantly with this call. To settle a whole settlement in one transaction
     *   instead, build every party's affirmation with the submitting signer's account as
     *   `submitter`, bundle them with `InstantSettlementProofBuilder`, and submit the bundle
     *   with `executeInstantSettlement`.
     * * The chain first checks that the settlement has exactly one pending affirmation left,
     *   and otherwise refuses with `NotLastPendingAffirmation`. That is the usual refusal, also
     *   for a settlement that is unknown, executed or rejected: the chain drops the count when
     *   the settlement executes or is rejected. So `SettlementNotPending`, `AlreadyRejected`
     *   and `AlreadyFinalized`, which the pallet also has, don't occur here in practice.
     * * With one affirmation left, `InvalidAffirmationStatusTransition` means this account has
     *   already affirmed this leg (the one left is someone else's), and `LegNotFound` means the
     *   settlement has no leg `legId`.
     * * Then this leg is finished for this account at once, and the settlement executes. The
     *   parties that affirmed the ordinary way still finish their own legs (receivers claim
     *   with `receiverClaimProof()`, senders update their counter with
     *   `senderCounterUpdateProof()`); the settlement is finalized once they all have.
     *
     * A refused instant affirmation still pays the transaction fee: the chain refuses it once
     * the transaction is included. So check before building, as the example does:
     * `api.query.confidentialAssets.settlementPendingAffirmations(settlementRef)` must be `1`,
     * and `api.query.confidentialAssets.legAffirmationStatus(settlementRef, legId, 'Sender')`
     * must be `Pending`. The check is a snapshot: another party can still reject the settlement
     * (by reverting its affirmation) before the transaction is included, and then the chain
     * refuses this one with `NotLastPendingAffirmation`.
     *
     * This method can't see the settlement on chain. A refused affirmation still builds a proof
     * and leaves a pending state, and the refused transaction changes nothing on chain: if the
     * chain refuses it, call `discardPendingState()`.
     *
     * Submit the proof with `PolymeshSigner.instantSenderAffirmation()`, or as the
     * `confidentialAssets.instantSenderAffirmation` extrinsic with Polkadot.js (`proof.toHex()`).
     *
     * It takes the same arguments as `senderAffirmationProof()`, and checks them in the same order,
     * with the same errors.
     *
     * # Arguments
     * * `keys` - The account keys proving ownership of this account.
     * * `path` - The curve tree path from the account leaf to the tree root.
     * * `legRef` - The leg, `{ settlementRef, legId }`: a `LegRef` as a proof's `legRef()` returns
     *   it. `settlementRef` is the 32-byte settlement reference, as a `Uint8Array` or a hex string
     *   with an optional `0x`/`0X` prefix, and `legId` the leg's index in the settlement, an
     *   integer from 0 to 255.
     * * `legEnc` - The encrypted settlement leg.
     * * `check` - What the decrypted leg must hold, `{ assetId, amount? }`: `assetId`, an integer
     *   from 0 to 2^32 - 1, must be the leg's asset, and `amount`, a `BalanceLike`, if given (not
     *   `null` or `undefined`), the leg's amount.
     *
     * # Returns
     * An `InstantSenderAffirmationProof` that can be submitted via
     * `PolymeshSigner.instantSenderAffirmation()`.
     *
     * # Errors
     * * Throws `InvalidInput` if `legRef` or `check` isn't a plain object, or one of their fields
     *   is invalid. The arguments are checked before the leg is decrypted.
     * * Throws `DecryptFailed` if the keys can't decrypt the leg as its sender.
     * * Throws `AssetMismatch` if the leg's asset isn't `check.assetId`.
     * * Throws `AmountMismatch` if `check.amount` is given and isn't the leg's amount.
     * * Throws `ProofFailed` if proof generation fails, for example when the balance is below
     *   the leg amount.
     *
     * # Example
     * ```javascript
     * // Before building: is this the settlement's last pending affirmation? (A snapshot.)
     * const pending = await api.query.confidentialAssets.settlementPendingAffirmations(
     *   settlementRef
     * );
     * const status = await api.query.confidentialAssets.legAffirmationStatus(
     *   settlementRef, 0, 'Sender'
     * );
     * if (pending.toNumber() !== 1 || status.isNone || !status.unwrap().isPending) {
     *   // The settlement isn't pending, other parties have yet to affirm (affirm with
     *   // `senderAffirmationProof()` instead), or this account has already affirmed the leg.
     *   throw new Error(
     *     "An instant affirmation would be refused: not the settlement's last pending " +
     *     'affirmation for this sender'
     *   );
     * }
     *
     * const proof = senderAccountState.instantSenderAffirmationProof(
     *   senderKeys,
     *   path,
     *   { settlementRef, legId: 0 },
     *   encryptedLeg,
     *   { assetId }, // no amount: take the leg's
     * );
     *
     * try {
     *   const results = await sender.instantSenderAffirmation(proof);
     *   senderAccountState.commitPendingState(results.leafIndex());
     * } catch (err) {
     *   // Refused by the chain (`TransactionRefused`, `err.dispatchError` such as
     *   // `'ConfidentialAssets.NotLastPendingAffirmation'`): nothing changed on chain, so
     *   // drop the pending state. A `Chain` error is an unknown outcome (the transaction may
     *   // have landed): keep it, look up `proof.nullifier()` and resync with
     *   // `applyObservedTransition` if it landed, or call `discardPendingState()` once you
     *   // know it didn't.
     *   if (err.code === 'TransactionRefused') {
     *     senderAccountState.discardPendingState();
     *   }
     *   throw err;
     * }
     * ```
     */
    instantSenderAffirmationProof(keys: AccountKeys, path: AccountLeafPathAndRoot, legRef: LegRefLike, legEnc: SettlementLegEncrypted, check: LegCheck, submitter?: BytesLike | null): InstantSenderAffirmationProof;
    /**
     * Gets the leaf index of this account in the account curve tree.
     *
     * The leaf index is the position of the account's current state commitment in the account
     * curve tree, needed to fetch the tree path for the next proof. It is set by
     * `setLeafIndex()` after registration and by `commitPendingState()` after each later
     * transaction.
     *
     * # Returns
     * The leaf index as a `bigint`, or `undefined` if it has not been set yet.
     *
     * # Example
     * ```javascript
     * const leafIndex = accountState.leafIndex();
     * if (leafIndex === undefined) throw new Error('account not registered yet');
     * const path = await accountCurveTree.getLeafPathAndRoot(leafIndex);
     * ```
     */
    leafIndex(): bigint | undefined;
    /**
     * Gets the nullifier of the current state: the value the chain records when a proof spends
     * this state.
     *
     * If the chain has recorded it, this state was already spent, and the local state is stale.
     *
     * # Returns
     * `0x` + the lowercase hex of the SCALE-encoded `AccountStateNullifier` (32 bytes, a
     * compressed curve point).
     *
     * # Errors
     * * Throws `Internal` if the state is corrupted and has no valid nullifier.
     *
     * # Example
     * ```javascript
     * const nullifier = accountState.nullifier();
     * ```
     */
    nullifier(): string;
    /**
     * Gets the commitment of the pending state: the leaf the chain will insert if the last
     * proof's transaction succeeds.
     *
     * A proof builder that throws partway may still leave a pending state (DART sets it before
     * generating the proof), so call `discardPendingState()` after a failed build.
     *
     * # Returns
     * The commitment, encoded as by `commitment()`, or `undefined` if there is no pending state.
     *
     * # Errors
     * * Throws `Internal` if the pending state is corrupted and has no valid commitment.
     *
     * # Example
     * ```javascript
     * const proof = accountState.assetMintingProof(keys, path, did, 1000n);
     * const next = accountState.pendingCommitment(); // the leaf the mint will insert
     * ```
     */
    pendingCommitment(): string | undefined;
    /**
     * Generates a zero-knowledge proof for the receiver to affirm their participation
     * in a settlement leg.
     *
     * As the receiver in a confidential asset transfer, you must affirm the settlement leg
     * by proving you can receive the assets. This doesn't immediately credit your balance;
     * you must call `receiverClaimProof()` after both parties have affirmed to actually
     * claim the transferred assets.
     *
     * # Arguments
     * * `keys` - The account keys proving ownership of this account.
     * * `path` - The curve tree path from the account leaf to the tree root.
     * * `legRef` - The leg, `{ settlementRef, legId }`: a `LegRef` as a proof's `legRef()` returns
     *   it. `settlementRef` is the 32-byte settlement reference, as a `Uint8Array` or a hex string
     *   with an optional `0x`/`0X` prefix, and `legId` the leg's index in the settlement, an
     *   integer from 0 to 255.
     * * `legEnc` - The encrypted settlement leg.
     * * `check` - What the decrypted leg must hold, `{ assetId, amount? }`: `assetId`, an integer
     *   from 0 to 2^32 - 1, must be the leg's asset, and `amount`, a `BalanceLike`, if given (not
     *   `null` or `undefined`), the leg's amount.
     *
     * # Returns
     * A `ReceiverAffirmationProof` that can be submitted via `PolymeshSigner.receiverAffirmation()`.
     *
     * # Errors
     * * Throws `InvalidInput` if `legRef` or `check` isn't a plain object, or one of their fields
     *   is invalid. The arguments are checked before the leg is decrypted.
     * * Throws `DecryptFailed` if the keys can't decrypt the leg as its receiver.
     * * Throws `AssetMismatch` if the leg's asset isn't `check.assetId`.
     * * Throws `AmountMismatch` if `check.amount` is given and isn't the leg's amount.
     * * Throws `ProofFailed` if proof generation fails.
     *
     * # Example
     * ```javascript
     * const settlementLegs = await client.getSettlementLegs(settlementRef);
     * const encryptedLeg = settlementLegs.getLeg(0);
     * const leafIndex = receiverAccountState.leafIndex();
     * const path = await accountCurveTree.getLeafPathAndRoot(leafIndex);
     *
     * const receiverProof = receiverAccountState.receiverAffirmationProof(
     *   receiverKeys,
     *   path,
     *   { settlementRef, legId: 0 },
     *   encryptedLeg,
     *   { assetId }, // no amount: take the leg's
     * );
     *
     * const results = await receiver.receiverAffirmation(receiverProof);
     * receiverAccountState.commitPendingState(results.leafIndex());
     * ```
     */
    receiverAffirmationProof(keys: AccountKeys, path: AccountLeafPathAndRoot, legRef: LegRefLike, legEnc: SettlementLegEncrypted, check: LegCheck): ReceiverAffirmationProof;
    /**
     * Generates a zero-knowledge proof for the receiver to claim assets from an affirmed
     * settlement leg.
     *
     * After both the sender and receiver have affirmed a settlement leg, the receiver must
     * generate and submit a claim proof to actually receive the transferred assets into their
     * confidential balance. This is the final step in a confidential asset transfer.
     *
     * # Arguments
     * * `keys` - The account keys proving ownership of this account.
     * * `path` - The curve tree path from the account leaf to the tree root.
     * * `legRef` - The leg, `{ settlementRef, legId }`: a `LegRef` as a proof's `legRef()` returns
     *   it. `settlementRef` is the 32-byte settlement reference, as a `Uint8Array` or a hex string
     *   with an optional `0x`/`0X` prefix, and `legId` the leg's index in the settlement, an
     *   integer from 0 to 255.
     * * `legEnc` - The encrypted settlement leg.
     * * `check` - What the decrypted leg must hold, `{ assetId, amount? }`: `assetId`, an integer
     *   from 0 to 2^32 - 1, must be the leg's asset, and `amount`, a `BalanceLike`, if given (not
     *   `null` or `undefined`), the leg's amount.
     *
     * # Returns
     * A `ReceiverClaimProof` that can be submitted via `PolymeshSigner.receiverClaim()`.
     *
     * # Errors
     * * Throws `InvalidInput` if `legRef` or `check` isn't a plain object, or one of their fields
     *   is invalid. The arguments are checked before the leg is decrypted.
     * * Throws `DecryptFailed` if the keys can't decrypt the leg as its receiver.
     * * Throws `AssetMismatch` if the leg's asset isn't `check.assetId`.
     * * Throws `AmountMismatch` if `check.amount` is given and isn't the leg's amount.
     * * Throws `ProofFailed` if proof generation fails.
     *
     * # Example
     * ```javascript
     * // After both parties have affirmed, the receiver can claim
     * const settlementLegs = await client.getSettlementLegs(settlementRef);
     * const encryptedLeg = settlementLegs.getLeg(0);
     * const leafIndex = receiverAccountState.leafIndex();
     * const path = await accountCurveTree.getLeafPathAndRoot(leafIndex);
     *
     * const claimProof = receiverAccountState.receiverClaimProof(
     *   receiverKeys,
     *   path,
     *   { settlementRef, legId: 0 },
     *   encryptedLeg,
     *   { assetId }, // no amount: take the leg's
     * );
     *
     * const results = await receiver.receiverClaim(claimProof);
     * receiverAccountState.commitPendingState(results.leafIndex());
     *
     * // The receiver's balance is now updated with the transferred amount
     * console.log('New balance:', receiverAccountState.balance());
     * ```
     */
    receiverClaimProof(keys: AccountKeys, path: AccountLeafPathAndRoot, legRef: LegRefLike, legEnc: SettlementLegEncrypted, check: LegCheck): ReceiverClaimProof;
    /**
     * Generates a zero-knowledge proof for the receiver to revert their affirmation of a
     * settlement leg.
     *
     * The balance is unchanged: the proof takes away the pending transaction counter that the
     * affirmation added (see `counter()`).
     *
     * The chain accepts the revert only if this account has affirmed this leg as receiver, and
     * only while the settlement is pending or after it was rejected:
     * * On a pending settlement, the revert **rejects the whole settlement**, and this leg's
     *   receiver status becomes final, so it can't be affirmed again. It is not a harmless undo.
     * * On a rejected settlement, it releases the receiver's affirmation (and finalizes the
     *   settlement once every party has).
     * * Once the settlement has executed, the chain refuses the revert
     *   (`SettlementAlreadyExecuted`): claim the leg with `receiverClaimProof()` instead. If this
     *   account hasn't affirmed the leg, it fails with `InvalidAffirmationStatusTransition`.
     *
     * This method checks only that `counter()` is above 0; it can't see the settlement's or the
     * leg's status on chain. A revert the chain refuses still builds a proof and leaves a pending
     * state: if the transaction fails, call `discardPendingState()`.
     *
     * Submit the proof with `PolymeshSigner.receiverRevert()`, or as the
     * `confidentialAssets.receiverRevertAffirmation` extrinsic with Polkadot.js
     * (`proof.toHex()`).
     *
     * It takes the same arguments as `receiverAffirmationProof()`, and checks them in the same order.
     *
     * The chain's refusals (dispatch errors, Polymesh v8.2.1), for the receiver:
     * * `SettlementAlreadyExecuted` - the settlement is neither pending nor rejected: it has
     *   executed, or it was rejected and has since been finalized.
     * * `AlreadyFinalized` - this account already reverted the leg, or affirmed it with an
     *   instant affirmation.
     * * `InvalidAffirmationStatusTransition` - this account never affirmed the leg.
     * * `LegNotFound` - the settlement has no leg `legId`.
     * * `SettlementNotFound`, `NullifierAlreadyUsed` (the state was already spent: resync it),
     *   `CurveTreeRootNotFound` (the path's root expired: rebuild with a fresh path) and
     *   `InvalidProof`.
     *
     * `AlreadyRejected` doesn't occur, although the pallet's documentation lists it: the chain
     * sets a rejected status only on a mediator that rejects the leg, never on the receiver.
     *
     * # Arguments
     * * `keys` - The account keys proving ownership of this account.
     * * `path` - The curve tree path from the account leaf to the tree root.
     * * `legRef` - The leg, `{ settlementRef, legId }`: a `LegRef` as a proof's `legRef()` returns
     *   it. `settlementRef` is the 32-byte settlement reference, as a `Uint8Array` or a hex string
     *   with an optional `0x`/`0X` prefix, and `legId` the leg's index in the settlement, an
     *   integer from 0 to 255.
     * * `legEnc` - The encrypted settlement leg.
     * * `check` - What the decrypted leg must hold, `{ assetId, amount? }`: `assetId`, an integer
     *   from 0 to 2^32 - 1, must be the leg's asset, and `amount`, a `BalanceLike`, if given (not
     *   `null` or `undefined`), the leg's amount.
     *
     * # Returns
     * A `ReceiverRevertAffirmationProof` that can be submitted via
     * `PolymeshSigner.receiverRevert()`.
     *
     * # Errors
     * * Throws `InvalidInput` if `legRef` or `check` isn't a plain object, or one of their fields
     *   is invalid. The arguments are checked before the leg is decrypted.
     * * Throws `DecryptFailed` if the keys can't decrypt the leg as its receiver.
     * * Throws `AssetMismatch` if the leg's asset isn't `check.assetId`.
     * * Throws `AmountMismatch` if `check.amount` is given and isn't the leg's amount.
     * * Throws `ProofFailed` if proof generation fails, for example when `counter()` is 0, so
     *   there is no affirmation to revert.
     *
     * # Example
     * ```javascript
     * const revertProof = receiverAccountState.receiverRevertAffirmationProof(
     *   receiverKeys,
     *   path,
     *   { settlementRef, legId: 0 },
     *   encryptedLeg,
     *   { assetId }, // no amount: take the leg's
     * );
     *
     * try {
     *   const results = await receiver.receiverRevert(revertProof);
     *   receiverAccountState.commitPendingState(results.leafIndex());
     * } catch (err) {
     *   // Refused by the chain (`TransactionRefused`, `err.dispatchError` such as
     *   // `'ConfidentialAssets.SettlementAlreadyExecuted'`): nothing changed on chain, so
     *   // drop the pending state. A `Chain` error is an unknown outcome (the transaction may
     *   // have landed): keep it, look up `revertProof.nullifier()` and resync with
     *   // `applyObservedTransition` if it landed, or call `discardPendingState()` once you
     *   // know it didn't.
     *   if (err.code === 'TransactionRefused') {
     *     receiverAccountState.discardPendingState();
     *   }
     *   throw err;
     * }
     * ```
     */
    receiverRevertAffirmationProof(keys: AccountKeys, path: AccountLeafPathAndRoot, legRef: LegRefLike, legEnc: SettlementLegEncrypted, check: LegCheck): ReceiverRevertAffirmationProof;
    /**
     * Generates a zero-knowledge proof for the sender to affirm their participation in a settlement leg.
     *
     * As the sender in a confidential asset transfer, you must affirm the settlement leg
     * by proving you have sufficient balance without revealing the amount. This proof
     * decrements your balance by the transfer amount and locks it for the settlement.
     *
     * # Arguments
     * * `keys` - The account keys proving ownership of this account.
     * * `path` - The curve tree path from the account leaf to the tree root.
     * * `legRef` - The leg, `{ settlementRef, legId }`: a `LegRef` as a proof's `legRef()` returns
     *   it. `settlementRef` is the 32-byte settlement reference, as a `Uint8Array` or a hex string
     *   with an optional `0x`/`0X` prefix, and `legId` the leg's index in the settlement, an
     *   integer from 0 to 255.
     * * `legEnc` - The encrypted settlement leg.
     * * `check` - What the decrypted leg must hold, `{ assetId, amount? }`: `assetId`, an integer
     *   from 0 to 2^32 - 1, must be the leg's asset, and `amount`, a `BalanceLike`, if given (not
     *   `null` or `undefined`), the leg's amount.
     *
     * # Returns
     * A `SenderAffirmationProof` that can be submitted via `PolymeshSigner.senderAffirmation()`.
     *
     * # Errors
     * * Throws `InvalidInput` if `legRef` or `check` isn't a plain object, or one of their fields
     *   is invalid. The arguments are checked before the leg is decrypted.
     * * Throws `DecryptFailed` if the keys can't decrypt the leg as its sender.
     * * Throws `AssetMismatch` if the leg's asset isn't `check.assetId`.
     * * Throws `AmountMismatch` if `check.amount` is given and isn't the leg's amount.
     * * Throws `ProofFailed` if proof generation fails.
     *
     * # Example
     * ```javascript
     * const settlementLegs = await client.getSettlementLegs(settlementRef);
     * const encryptedLeg = settlementLegs.getLeg(0);
     * const leafIndex = senderAccountState.leafIndex();
     * const path = await accountCurveTree.getLeafPathAndRoot(leafIndex);
     *
     * const senderProof = senderAccountState.senderAffirmationProof(
     *   senderKeys,
     *   path,
     *   { settlementRef, legId: 0 },
     *   encryptedLeg,
     *   { assetId }, // no amount: take the leg's
     * );
     *
     * const results = await sender.senderAffirmation(senderProof);
     * senderAccountState.commitPendingState(results.leafIndex());
     * ```
     */
    senderAffirmationProof(keys: AccountKeys, path: AccountLeafPathAndRoot, legRef: LegRefLike, legEnc: SettlementLegEncrypted, check: LegCheck): SenderAffirmationProof;
    /**
     * Generates a zero-knowledge proof for the sender to update their transaction counter
     * without transferring assets.
     *
     * This is used to increment the sender's transaction counter for a settlement leg
     * without actually transferring the locked assets. This can be useful in certain
     * settlement workflows where the counter needs to be updated separately.
     *
     * # Arguments
     * * `keys` - The account keys proving ownership of this account.
     * * `path` - The curve tree path from the account leaf to the tree root.
     * * `legRef` - The leg, `{ settlementRef, legId }`: a `LegRef` as a proof's `legRef()` returns
     *   it. `settlementRef` is the 32-byte settlement reference, as a `Uint8Array` or a hex string
     *   with an optional `0x`/`0X` prefix, and `legId` the leg's index in the settlement, an
     *   integer from 0 to 255.
     * * `legEnc` - The encrypted settlement leg.
     * * `check` - What the decrypted leg must hold, `{ assetId, amount? }`: `assetId`, an integer
     *   from 0 to 2^32 - 1, must be the leg's asset, and `amount`, a `BalanceLike`, if given (not
     *   `null` or `undefined`), the leg's amount.
     *
     * # Returns
     * A `SenderCounterUpdateProof` that can be submitted to the blockchain.
     *
     * # Errors
     * * Throws `InvalidInput` if `legRef` or `check` isn't a plain object, or one of their fields
     *   is invalid. The arguments are checked before the leg is decrypted.
     * * Throws `DecryptFailed` if the keys can't decrypt the leg as its sender.
     * * Throws `AssetMismatch` if the leg's asset isn't `check.assetId`.
     * * Throws `AmountMismatch` if `check.amount` is given and isn't the leg's amount.
     * * Throws `ProofFailed` if proof generation fails.
     *
     * # Example
     * ```javascript
     * const proof = accountState.senderCounterUpdateProof(
     *   keys,
     *   path,
     *   { settlementRef, legId: 0 },
     *   encryptedLeg,
     *   { assetId }, // no amount: take the leg's
     * );
     * ```
     */
    senderCounterUpdateProof(keys: AccountKeys, path: AccountLeafPathAndRoot, legRef: LegRefLike, legEnc: SettlementLegEncrypted, check: LegCheck): SenderCounterUpdateProof;
    /**
     * Generates a zero-knowledge proof for the sender to revert their affirmation of a
     * settlement leg.
     *
     * The proof takes back the leg amount that the sender's affirmation took from the balance,
     * and takes away the pending transaction counter that the affirmation added (see
     * `counter()`).
     *
     * The chain accepts the revert only if this account has affirmed this leg as sender, and
     * only while the settlement is pending or after it was rejected:
     * * On a pending settlement, the revert **rejects the whole settlement**, and this leg's
     *   sender status becomes final, so it can't be affirmed again. It is not a harmless undo.
     * * On a rejected settlement, it takes the amount back (and finalizes the settlement once
     *   every party has finished).
     * * Once the settlement has executed, the chain refuses the revert
     *   (`SettlementAlreadyExecuted`): update the counter with `senderCounterUpdateProof()`
     *   instead. If this account hasn't affirmed the leg, it fails with
     *   `InvalidAffirmationStatusTransition`.
     *
     * This method can't see the settlement's or the leg's status on chain. A revert the chain
     * refuses still builds a proof and leaves a pending state: if the transaction fails, call
     * `discardPendingState()`.
     *
     * The chain's refusals (dispatch errors, Polymesh v8.2.1), for the sender:
     * * `SettlementAlreadyExecuted` - the settlement is neither pending nor rejected: it has
     *   executed, or it was rejected and has since been finalized.
     * * `AlreadyFinalized` - this account already reverted the leg, or affirmed it with an
     *   instant affirmation.
     * * `InvalidAffirmationStatusTransition` - this account never affirmed the leg.
     * * `LegNotFound` - the settlement has no leg `legId`.
     * * `SettlementNotFound`, `NullifierAlreadyUsed` (the state was already spent: resync it),
     *   `CurveTreeRootNotFound` (the path's root expired: rebuild with a fresh path) and
     *   `InvalidProof`.
     *
     * `AlreadyRejected` doesn't occur, although the pallet's documentation lists it: the chain
     * sets a rejected status only on a mediator that rejects the leg, never on the sender.
     *
     * # Arguments
     * * `keys` - The account keys proving ownership of this account.
     * * `path` - The curve tree path from the account leaf to the tree root.
     * * `legRef` - The leg, `{ settlementRef, legId }`: a `LegRef` as a proof's `legRef()` returns
     *   it. `settlementRef` is the 32-byte settlement reference, as a `Uint8Array` or a hex string
     *   with an optional `0x`/`0X` prefix, and `legId` the leg's index in the settlement, an
     *   integer from 0 to 255.
     * * `legEnc` - The encrypted settlement leg.
     * * `check` - What the decrypted leg must hold, `{ assetId, amount? }`: `assetId`, an integer
     *   from 0 to 2^32 - 1, must be the leg's asset, and `amount`, a `BalanceLike`, if given (not
     *   `null` or `undefined`), the leg's amount.
     *
     * # Returns
     * A `SenderRevertAffirmationProof` that can be submitted to the blockchain.
     *
     * # Errors
     * * Throws `InvalidInput` if `legRef` or `check` isn't a plain object, or one of their fields
     *   is invalid. The arguments are checked before the leg is decrypted.
     * * Throws `DecryptFailed` if the keys can't decrypt the leg as its sender.
     * * Throws `AssetMismatch` if the leg's asset isn't `check.assetId`.
     * * Throws `AmountMismatch` if `check.amount` is given and isn't the leg's amount.
     * * Throws `ProofFailed` if proof generation fails.
     *
     * # Example
     * ```javascript
     * const revertProof = senderAccountState.senderRevertAffirmationProof(
     *   senderKeys,
     *   path,
     *   { settlementRef, legId: 0 },
     *   encryptedLeg,
     *   { assetId }, // no amount: take the leg's
     * );
     *
     * try {
     *   const results = await sender.senderRevert(revertProof);
     *   senderAccountState.commitPendingState(results.leafIndex());
     * } catch (err) {
     *   // Refused by the chain (`TransactionRefused`, `err.dispatchError` such as
     *   // `'ConfidentialAssets.SettlementAlreadyExecuted'`): nothing changed on chain, so
     *   // drop the pending state. A `Chain` error is an unknown outcome (the transaction may
     *   // have landed): keep it, look up `revertProof.nullifier()` and resync with
     *   // `applyObservedTransition` if it landed, or call `discardPendingState()` once you
     *   // know it didn't.
     *   if (err.code === 'TransactionRefused') {
     *     senderAccountState.discardPendingState();
     *   }
     *   throw err;
     * }
     * ```
     */
    senderRevertAffirmationProof(keys: AccountKeys, path: AccountLeafPathAndRoot, legRef: LegRefLike, legEnc: SettlementLegEncrypted, check: LegCheck): SenderRevertAffirmationProof;
    /**
     * Sets the leaf index without touching the pending state.
     *
     * Use it after registering the account for the asset: a registration state has no pending
     * state to commit, so `commitPendingState()` would throw.
     *
     * # Arguments
     * * `leafIndex` - The leaf index from the transaction results, a `bigint` from 0 to
     *   2^64 - 1.
     *
     * # Errors
     * * Throws `InvalidInput` if `leafIndex` isn't a `bigint` from 0 to 2^64 - 1 (nothing is
     *   coerced or wrapped: `-1n`, `2n ** 64n`, `7` and `"7"` all throw). The leaf index is
     *   left unchanged.
     *
     * # Example
     * ```javascript
     * const registration = accountKeys.accountAssetRegistration(assetId, myDid);
     * const results = await signer.registerAccountAsset(registration.proof());
     * const accountState = registration.accountAssetState();
     * accountState.setLeafIndex(results.leafIndex());
     * ```
     */
    setLeafIndex(leafIndex: bigint): void;
    /**
     * Serializes the account asset state, so it can be stored off-chain and restored later with
     * `fromBytes()`.
     *
     * The bytes are versioned: the 4-byte magic `DWAS`, a 1-byte format version (currently 1),
     * then the SCALE-encoded state and leaf index.
     *
     * # Returns
     * A `Uint8Array` containing the versioned state.
     *
     * # Example
     * ```javascript
     * const bytes = accountState.toBytes();
     * // Store bytes in local storage or a database
     * localStorage.setItem('accountState', JSON.stringify(Array.from(bytes)));
     * ```
     */
    toBytes(): Uint8Array;
    /**
     * Exports the public values of the account asset state as a JSON string, for logging and
     * debugging.
     *
     * The JSON holds no secrets: the state's `rho`, randomness and identity are left out. It
     * contains no key material, but links the account to its on-chain leaf and its next
     * transaction's nullifier, and shows the confidential balance; don't send it to telemetry or
     * logs. Its fields, in this order:
     * * `assetId` - the asset ID, a number.
     * * `balance` - the current balance, a decimal string (a balance can exceed
     *   `Number.MAX_SAFE_INTEGER`).
     * * `counter` - the pending-transaction counter, a number (as `counter()`).
     * * `leafIndex` - the leaf index, a decimal string, or `null` if it is not set.
     * * `commitment` - the current state's commitment (as `commitment()`).
     * * `nullifier` - the current state's nullifier (as `nullifier()`).
     * * `hasPendingState` - whether there is a pending state, a boolean.
     *
     * # Returns
     * A JSON string, such as
     * `{"assetId":1,"balance":"1000","counter":0,"leafIndex":"7","commitment":"0x…","nullifier":"0x…","hasPendingState":false}`.
     *
     * # Errors
     * * Throws `Internal` if the state is corrupted (no valid commitment or nullifier, or a
     *   counter wider than 32 bits).
     *
     * # Example
     * ```javascript
     * console.log('Account State:', accountState.toJson());
     * ```
     */
    toJson(): string;
    /**
     * Computes the nullifiers of this state and of the states after it: entry `i` is the
     * nullifier of the state after `i` more state changes, which the `(i+1)`-th change publishes
     * (entry 0 is `nullifier()`, which the next change publishes).
     *
     * The sequence depends only on the keys and the registration, not on the transactions'
     * types, amounts or the balance, so a recovering host computes it from
     * `deriveAccountAssetState`, looks the chain's state updates up by nullifier (or by
     * `nullifierPrefix`, for privacy), and replays them in order. A pending state is ignored:
     * the list starts at the current state.
     *
     * Looking nullifiers up exactly in an indexer or RPC node you don't run links them, and the
     * account's future transactions, to you; see `nullifierPrefix`.
     *
     * # Arguments
     * * `count` - How many nullifiers to compute: a number that is an integer from 1 to 256.
     *
     * # Returns
     * The nullifiers, each `0x` + the lowercase hex of its 32-byte SCALE encoding, as
     * `nullifier()` returns it.
     *
     * # Errors
     * * Throws an `InvalidInput` error if `count` isn't a number that is an integer from 1 to
     *   256. Nothing is coerced: `"5"`, `null`, `true` and `5.5` are rejected.
     *
     * # Example
     * ```javascript
     * const state = keys.deriveAccountAssetState(assetId, myDid);
     * const upcoming = state.upcomingNullifiers(32); // upcoming[0] === state.nullifier()
     * ```
     */
    upcomingNullifiers(count: number): string[];
}

/**
 * Contains the secret keys for a confidential account.
 *
 * This type holds both the account secret key (used for generating zero-knowledge proofs)
 * and the encryption secret key (used for decrypting settlement leg information). These keys
 * are essential for all confidential asset operations including registration, minting,
 * and settlements.
 *
 * **Security Warning:** These keys should be kept secure and never shared. Loss of these
 * keys means permanent loss of access to the confidential account.
 *
 * # Example
 * ```javascript
 * // Derive from a BIP-39 mnemonic
 * const keys = MasterSeed.fromMnemonic(mnemonic).deriveAccountKeys(0);
 *
 * // Get public keys for sharing
 * const publicKeys = keys.publicKeys();
 * ```
 */
export class AccountKeys {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Generates a zero-knowledge proof for registering this account for a specific asset.
     *
     * This proof allows the account to participate in confidential transactions for the
     * specified asset. After registration, the account can mint, transfer, and receive
     * the asset while maintaining confidentiality.
     *
     * # Arguments
     * * `assetId` - The numeric identifier of the confidential asset.
     * * `did` - The identity ID (DID) of the account holder. Accepts:
     *   - Hex string with or without "0x" prefix (e.g., "0x1234...")
     *   - 32-byte `Uint8Array`
     * * `counter` - The nullifier counter, an integer from 0 to 65535. Defaults to 0 when
     *   omitted. `deriveAccountAssetState(assetId, did, counter)` re-derives the same initial
     *   state from the keys, so a host that registers with a counter other than 0 must keep it
     *   to recover the state.
     *
     * # Returns
     * An `AccountAssetRegistration` containing both the proof and the initial account state.
     *
     * # Errors
     * * Throws `InvalidInput` if the DID isn't 32 bytes as a `Uint8Array` or hex.
     * * Throws an `InvalidInput` error if `counter` isn't `undefined` or a number that is an
     *   integer from 0 to 65535. Nothing is coerced.
     * * Throws `ProofFailed` if proof generation fails.
     *
     * # Example
     * ```javascript
     * const registration = keys.accountAssetRegistration(assetId, myDid);
     * const proof = registration.proof();
     * const result = await signer.registerAccountAsset(proof);
     *
     * // Track the account state
     * const accountState = registration.accountAssetState();
     * accountState.setLeafIndex(result.leafIndex());
     * ```
     */
    accountAssetRegistration(assetId: number, did: DidLike, counter?: number): AccountAssetRegistration;
    /**
     * Generates a zero-knowledge proof for registering this account on-chain.
     *
     * This proof demonstrates that the account holder possesses the secret keys
     * corresponding to the public keys being registered, without revealing the secret keys.
     *
     * # Arguments
     * * `did` - The identity ID (DID) to link this account to. Accepts:
     *   - Hex string with or without "0x" prefix (e.g., "0x1234...")
     *   - 32-byte `Uint8Array`
     *
     * # Returns
     * An `AccountRegistrationProof` that can be submitted to the blockchain.
     *
     * # Errors
     * * Throws `InvalidInput` if the DID isn't 32 bytes as a `Uint8Array` or hex.
     * * Throws `ProofFailed` if proof generation fails.
     *
     * # Example
     * ```javascript
     * const proof = keys.accountRegistrationProof(myDid);
     * const result = await signer.registerAccount(proof);
     * ```
     */
    accountRegistrationProof(did: DidLike): AccountRegistrationProof;
    /**
     * Checks that both secret keys are non-zero and match their public keys.
     *
     * # Errors
     * * Throws a `KeyMismatch` error naming the inconsistent key pair.
     *
     * # Example
     * ```javascript
     * keys.checkConsistency();
     * ```
     */
    checkConsistency(): void;
    /**
     * Clears the secret keys from memory by zeroing them out.
     *
     * The `AccountKeys` instance can't be used after calling this method.
     */
    clear(): void;
    /**
     * Derives the account asset state that registering this account for an asset created,
     * from the keys alone: the first step of recovering a lost state.
     *
     * The result is the state `accountAssetRegistration(assetId, did, counter)` returns, without
     * generating a proof. It has no pending state and no leaf index: find the registration on
     * chain (its account tree leaf is `commitment()`), then call `setLeafIndex`.
     *
     * # Arguments
     * * `assetId` - The numeric identifier of the confidential asset.
     * * `did` - The identity ID (DID) the account was registered with: a `0x` hex string or a
     *   32-byte `Uint8Array`.
     * * `counter` - The nullifier counter the registration used, an integer from 0 to 65535.
     *   Defaults to 0 (the counter `accountAssetRegistration` uses by default) when omitted.
     *
     * # Errors
     * * Throws an `InvalidInput` error if the DID is invalid, or if `counter` isn't `undefined`
     *   or a number that is an integer from 0 to 65535. Nothing is coerced.
     *
     * # Example
     * ```javascript
     * const state = keys.deriveAccountAssetState(assetId, myDid);
     * // Look up state.commitment() on chain to find the registration's leaf index.
     * state.setLeafIndex(leafIndex);
     * ```
     */
    deriveAccountAssetState(assetId: number, did: DidLike, counter?: number): AccountAssetState;
    /**
     * Extracts the encryption key pair from these account keys.
     *
     * The encryption key pair is used to decrypt settlement leg information and
     * encrypted transaction data.
     *
     * # Returns
     * An `EncryptionKeyPair` object containing the encryption secret key.
     *
     * # Example
     * ```javascript
     * const encryptionKeys = keys.encryptionKeyPair();
     * // Use for decrypting settlement legs
     * const decrypted = settlementLegs.tryDecryptAsMediatorOrAuditor(encryptionKeys);
     * ```
     */
    encryptionKeyPair(): EncryptionKeyPair;
    /**
     * Restores account keys from the private key returned by `toSecretKeyHex()`.
     *
     * # Arguments
     * * `hex` - The private key hex, with or without a `0x` prefix.
     *
     * # Errors
     * * Throws an error if the hex is invalid, or isn't exactly one SCALE-encoded `AccountKeys`
     *   (trailing bytes are rejected).
     * * Throws an error if the keys aren't consistent: a public key that isn't a valid point, a
     *   zero secret key, or a public key that doesn't match its secret key.
     */
    static fromSecretKeyHex(hex: string): AccountKeys;
    /**
     * Generates a mediator's affirmation, or rejection, of a settlement leg.
     *
     * # Arguments
     * * `legRef` - The leg, `{ settlementRef, legId }`: a `LegRef` as a proof's `legRef()`
     *   returns it. `settlementRef` is the 32-byte settlement reference, as a `Uint8Array` or a
     *   hex string with an optional `0x`/`0X` prefix, and `legId` the leg's index in the
     *   settlement, an integer from 0 to 255.
     * * `legEnc` - The encrypted settlement leg.
     * * `accept` - `true` to accept the leg, `false` to reject it. Only a boolean: `"true"`,
     *   `1` or a Codec throws `InvalidInput`.
     * * `check` - What the decrypted leg must hold, `{ assetId, amount? }`: `assetId`, an integer
     *   from 0 to 2^32 - 1, must be the leg's asset, and `amount`, a `BalanceLike`, if given (not
     *   `null` or `undefined`), the leg's amount.
     * * `submitter` - Optional account ID of the signer that submits the proof inside an
     *   `InstantSettlementProof`, as 32 bytes (hex string or `Uint8Array`, e.g.
     *   `PolymeshSigner.accountIdBytes()`). Omit it for a standalone transaction.
     *
     * # Returns
     * A `MediatorAffirmationProof` that can be submitted to the blockchain.
     *
     * # Errors
     * * Throws `InvalidInput` if `legRef` or `check` isn't a plain object, if one of their fields
     *   is invalid, or if `accept` is not a boolean. The arguments are checked in order, before
     *   the leg is decrypted.
     * * Throws `DecryptFailed` if decryption fails.
     * * Throws `AssetMismatch` or `AmountMismatch` if the asset ID or amount does not match.
     * * Throws `NotMediator` if the account is not a mediator for the leg.
     *
     * # Example
     * ```javascript
     * const proof = mediatorKeys.mediatorAffirmationProof(
     *   { settlementRef, legId: 0 },
     *   encryptedLeg,
     *   true, // accept
     *   { assetId },
     * );
     * ```
     */
    mediatorAffirmationProof(legRef: LegRefLike, legEnc: SettlementLegEncrypted, accept: boolean, check: LegCheck, submitter?: BytesLike | null): MediatorAffirmationProof;
    /**
     * Extracts the public keys from these account keys.
     *
     * Public keys can be safely shared and are used for account registration,
     * receiving settlements, and encryption.
     *
     * # Returns
     * An `AccountPublicKeys` object containing both the account public key and encryption public key.
     *
     * # Example
     * ```javascript
     * const publicKeys = keys.publicKeys();
     * console.log('Account key:', publicKeys.accountPublicKey().toHex());
     * console.log('Encryption key:', publicKeys.encryptionPublicKey().toHex());
     * ```
     */
    publicKeys(): AccountPublicKeys;
    /**
     * Returns the private key: `0x` + the SCALE encoding of these `AccountKeys`.
     *
     * **Treat it like a seed.** Anyone holding it controls the account.
     *
     * # Example
     * ```javascript
     * const secret = keys.toSecretKeyHex();
     * const sameKeys = AccountKeys.fromSecretKeyHex(secret);
     * ```
     */
    toSecretKeyHex(): string;
}

/**
 * Account leaf path and root.
 *
 * Contains both the curve tree path from an account leaf to the root and the root value itself
 * at a specific block number. Used for generating zero-knowledge proofs about account states
 * (e.g., proving balance sufficiency during settlement affirmations).
 */
export class AccountLeafPathAndRoot {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Deserializes a value from its SCALE encoding, as produced by `toBytes()`.
     *
     * # Errors
     * * `DecodeFailed` if the bytes don't decode.
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): AccountLeafPathAndRoot;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if the string isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): AccountLeafPathAndRoot;
    /**
     * The block of the account tree root this path ends at, read from the path (no request to the
     * node). A proof built from it names the same block as its `rootBlock()`.
     *
     * # Returns
     * The block number, a `number`.
     *
     * # Example
     * ```javascript
     * const pathAndRoot = await accountCurveTree.getLeafPathAndRoot(leafIndex);
     * console.log(`Root at block ${pathAndRoot.rootBlock()}`);
     * ```
     */
    rootBlock(): number;
    /**
     * Serializes the value to its SCALE encoding.
     *
     * # Returns
     * A `Uint8Array` containing the SCALE-encoded value.
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
}

/**
 * Account leaf path builder.
 *
 * A utility for incrementally building curve tree paths for accounts in the account curve tree.
 * This builder helps you construct paths by querying on-chain data (leaves, inner nodes, and roots)
 * and assembling them into a complete path structure.
 *
 * The workflow is identical to `AssetLeafPathBuilder` but operates on the account tree instead of the asset tree.
 * Account paths are used when generating proofs related to account states (balance commitments, etc.).
 *
 * # Workflow
 * 1. Create a new builder with the target leaf index, tree height, and block number
 * 2. Get the list of node locations needed from `nodeLocations()`
 * 3. Query the blockchain for inner nodes at those locations
 * 4. Get the range of leaf indices needed from `minLeafIndex()` / `maxLeafIndex()`
 * 5. Query the blockchain for those leaves
 * 6. Query the blockchain for the tree root at the block number
 * 7. Set all the data using `setLeaf()`, `setNodeAtIndex()`, and `setRoot()`
 * 8. Build the final path with `buildLeafPathWithRoot()`
 *
 * # Example
 * ```javascript
 * const accountCurveTree = await client.getAccountCurveTree();
 * const blockNumber = await accountCurveTree.getLastBlockNumber();
 * const leafIndex = accountState.leafIndex();
 *
 * // Create the builder
 * const height = await client.getAccountTreeHeight(blockNumber);
 * const builder = new AccountLeafPathBuilder(leafIndex, height, blockNumber);
 *
 * // Query and set leaves
 * const minLeaf = builder.minLeafIndex();
 * const maxLeaf = builder.maxLeafIndex();
 * for (let i = minLeaf; i < maxLeaf; i++) {
 *   const leaf = await client.getAccountLeaf(i, blockNumber);
 *   builder.setLeaf(i, leaf);
 * }
 *
 * // Query and set inner nodes
 * const nodeLocations = builder.nodeLocations();
 * for (let i = 0; i < nodeLocations.length; i++) {
 *   const node = await client.getAccountInnerNode(nodeLocations[i], blockNumber);
 *   builder.setNodeAtIndex(i, node);
 * }
 *
 * // Query and set root
 * const root = await client.getAccountTreeRoot(blockNumber);
 * builder.setRoot(root);
 *
 * // Build the path
 * const pathAndRoot = builder.buildLeafPathWithRoot();
 * ```
 */
export class AccountLeafPathBuilder {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Builds the account leaf path with the root included.
     *
     * Constructs the complete curve tree path from the target leaf to the root, including the root value.
     * This is used when generating zero-knowledge proofs about account states.
     *
     * # Returns
     * An `AccountLeafPathAndRoot` instance containing both the curve tree path and the root.
     *
     * # Errors
     * * Throws an error if required leaves, nodes, or root have not been set.
     * * Throws an error if the path cannot be constructed.
     *
     * # Example
     * ```javascript
     * const builder = new AccountLeafPathBuilder(leafIndex, height, blockNumber);
     *
     * // Set all leaves
     * const minLeaf = builder.minLeafIndex();
     * const maxLeaf = builder.maxLeafIndex();
     * for (let i = minLeaf; i < maxLeaf; i++) {
     *   const leaf = await client.getAccountLeaf(i, blockNumber);
     *   builder.setLeaf(i, leaf);
     * }
     *
     * // Set all inner nodes
     * const nodeLocations = builder.nodeLocations();
     * for (let i = 0; i < nodeLocations.length; i++) {
     *   const node = await client.getAccountInnerNode(nodeLocations[i], blockNumber);
     *   builder.setNodeAtIndex(i, node);
     * }
     *
     * // Set the root
     * const root = await client.getAccountTreeRoot(blockNumber);
     * builder.setRoot(root);
     *
     * // Build the complete path with root
     * const pathAndRoot = builder.buildLeafPathWithRoot();
     * ```
     */
    buildLeafPathWithRoot(): AccountLeafPathAndRoot;
    /**
     * Returns the `L` parameter of the account tree.
     *
     * This represents the branching factor (arity) of the tree - how many children each node has.
     *
     * # Returns
     * The tree arity as a number: 64 for the account tree in DART v1.
     *
     * # Example
     * ```javascript
     * const builder = new AccountLeafPathBuilder(leafIndex, height, blockNumber);
     * console.log(`Tree arity: ${builder.l()}`); // 64
     * ```
     */
    l(): number;
    /**
     * Gets the list of leaf indices that need to be queried from the blockchain.
     *
     * Returns all sibling leaf indices along the path to the target leaf.
     *
     * # Returns
     * An array of leaf indices (as numbers).
     *
     * # Example
     * ```javascript
     * const builder = new AccountLeafPathBuilder(leafIndex, height, blockNumber);
     * const leafIndices = builder.leafIndices();
     * for (const index of leafIndices) {
     *   const leaf = await client.getAccountLeaf(index, blockNumber);
     *   builder.setLeaf(index, leaf);
     * }
     * ```
     */
    leafIndices(): BigUint64Array;
    /**
     * Returns the `M` parameter of the account tree.
     *
     * This represents the maximum number of children stored in each compressed inner node.
     *
     * # Returns
     * The compression parameter as a number: 1 in DART v1.
     *
     * # Example
     * ```javascript
     * const builder = new AccountLeafPathBuilder(leafIndex, height, blockNumber);
     * console.log(`Compression parameter: ${builder.m()}`);
     * ```
     */
    m(): number;
    /**
     * Gets the maximum leaf index that needs to be queried.
     *
     * Combined with `minLeafIndex()`, this defines a range of leaves to query.
     *
     * # Returns
     * The maximum leaf index as a number (exclusive - use `i < maxLeaf` in loops).
     *
     * # Example
     * ```javascript
     * const builder = new AccountLeafPathBuilder(leafIndex, height, blockNumber);
     * const minLeaf = builder.minLeafIndex();
     * const maxLeaf = builder.maxLeafIndex();
     * for (let i = minLeaf; i < maxLeaf; i++) {
     *   const leaf = await client.getAccountLeaf(i, blockNumber);
     *   builder.setLeaf(i, leaf);
     * }
     * ```
     */
    maxLeafIndex(): bigint;
    /**
     * Gets the minimum leaf index that needs to be queried.
     *
     * Combined with `maxLeafIndex()`, this defines a range of leaves to query.
     *
     * # Returns
     * The minimum leaf index as a number.
     *
     * # Example
     * ```javascript
     * const builder = new AccountLeafPathBuilder(leafIndex, height, blockNumber);
     * const minLeaf = builder.minLeafIndex();
     * const maxLeaf = builder.maxLeafIndex();
     * for (let i = minLeaf; i < maxLeaf; i++) {
     *   const leaf = await client.getAccountLeaf(i, blockNumber);
     *   builder.setLeaf(i, leaf);
     * }
     * ```
     */
    minLeafIndex(): bigint;
    /**
     * Creates a new account leaf path builder.
     *
     * # Arguments
     * * `leafIndex` - The index of the target leaf in the tree, a `bigint` (typically from account state)
     * * `height` - The height of the tree at `block_number`: read it with
     *   `PolymeshClient.getAccountTreeHeight(blockNumber)`. The chain grows the tree as it fills (a Polymesh
     *   v8.2.1 chain starts at 1), so don't hard-code it.
     * * `blockNumber` - The block number at which to build the path
     *
     * # Returns
     * A new `AccountLeafPathBuilder` instance ready to collect tree data.
     *
     * # Errors
     * * `InvalidInput` if `leaf_index` isn't a `bigint` from 0 to 2^64 - 1 (nothing is coerced
     *   or wrapped: `-1n`, `0` and `"0"` all throw), or if `height` or `block_number` isn't an
     *   integer `number` in range.
     *
     * # Example
     * ```javascript
     * const accountCurveTree = await client.getAccountCurveTree();
     * const blockNumber = await accountCurveTree.getLastBlockNumber();
     * const leafIndex = accountState.leafIndex();
     * const builder = new AccountLeafPathBuilder(leafIndex, height, blockNumber);
     * ```
     */
    constructor(leafIndex: bigint, height: number, blockNumber: number);
    /**
     * Gets the list of inner node locations that need to be queried from the blockchain.
     *
     * Returns an array of SCALE-encoded node locations. These should be used to query
     * the on-chain storage for inner nodes.
     *
     * # Returns
     * An array of `Uint8Array` values, each representing a SCALE-encoded node location.
     *
     * # Example
     * ```javascript
     * const builder = new AccountLeafPathBuilder(leafIndex, height, blockNumber);
     * const nodeLocations = builder.nodeLocations();
     * for (let i = 0; i < nodeLocations.length; i++) {
     *   const node = await client.getAccountInnerNode(nodeLocations[i], blockNumber);
     *   builder.setNodeAtIndex(i, node);
     * }
     * ```
     */
    nodeLocations(): Uint8Array[];
    /**
     * Sets a leaf value at the specified index.
     *
     * # Arguments
     * * `leafIndex` - The index of the leaf in the tree, a `bigint` from 0 to 2^64 - 1
     * * `leaf` - The SCALE-encoded leaf value, as a `Uint8Array` or a hex string (`0x`, `0X` or no
     *   prefix), or `null`/`undefined` to remove it
     *
     * # Errors
     * * `InvalidInput` if `leaf_index` isn't a `bigint` from 0 to 2^64 - 1 (nothing is coerced
     *   or wrapped: `-1n`, `0` and `"0"` all throw).
     * * `InvalidInput` if the leaf is not a `Uint8Array`, a hex string, `null` or `undefined`
     *   (a number or an array is not coerced).
     * * `DecodeFailed` if the leaf data cannot be decoded, or `TrailingBytes` if data follows it.
     *
     * # Example
     * ```javascript
     * const builder = new AccountLeafPathBuilder(leafIndex, height, blockNumber);
     * const leaf = await client.getAccountLeaf(0n, blockNumber);
     * builder.setLeaf(0n, leaf);
     * ```
     */
    setLeaf(leafIndex: bigint, leaf?: BytesLike | null): void;
    /**
     * Sets an inner node at the specified location index.
     *
     * The location index corresponds to the position in the array returned by `nodeLocations()`.
     *
     * # Arguments
     * * `locationIndex` - The index in the node locations array
     * * `node` - The SCALE-encoded inner node, as a `Uint8Array` or a hex string (`0x`, `0X` or no
     *   prefix), or `null`/`undefined` to remove it
     *
     * # Errors
     * * Throws an error if the location index is out of bounds.
     * * `InvalidInput` if the node is not a `Uint8Array`, a hex string, `null` or `undefined`
     *   (a number or an array is not coerced).
     * * `DecodeFailed` if the node data cannot be decoded, or `TrailingBytes` if data follows it.
     *
     * # Example
     * ```javascript
     * const builder = new AccountLeafPathBuilder(leafIndex, height, blockNumber);
     * const nodeLocations = builder.nodeLocations();
     * for (let i = 0; i < nodeLocations.length; i++) {
     *   const node = await client.getAccountInnerNode(nodeLocations[i], blockNumber);
     *   builder.setNodeAtIndex(i, node);
     * }
     * ```
     */
    setNodeAtIndex(locationIndex: number, node?: BytesLike | null): void;
    /**
     * Sets the tree root value.
     *
     * # Arguments
     * * `root` - The SCALE-encoded tree root, as a `Uint8Array` or a hex string (`0x`, `0X` or
     *   no prefix)
     *
     * # Errors
     * * `InvalidInput` if the root is not a `Uint8Array` or a hex string (a number or an array
     *   is not coerced).
     * * `DecodeFailed` if the root doesn't decode, or `TrailingBytes` if data follows it. The
     *   root is checked here, when it is set, and the builder is unchanged by a failed call.
     *
     * # Example
     * ```javascript
     * const builder = new AccountLeafPathBuilder(leafIndex, height, blockNumber);
     * const root = await client.getAccountTreeRoot(blockNumber);
     * builder.setRoot(root);
     * ```
     */
    setRoot(root: BytesLike): void;
}

/**
 * The public key component used for account identification in the account curve tree.
 *
 * This key is derived from the account secret key and is used to create account
 * commitments and verify zero-knowledge proofs. It can be safely shared publicly.
 *
 * # Example
 * ```javascript
 * // From AccountPublicKeys
 * const accountKey = publicKeys.accountPublicKey();
 *
 * // From hex string or bytes
 * const accountKey = new AccountPublicKey("0x1234...");
 * const accountKey = new AccountPublicKey(uint8Array);
 * ```
 */
export class AccountPublicKey {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Deserializes a value from its SCALE encoding, as produced by `toBytes()`.
     *
     * # Errors
     * * `DecodeFailed` if the bytes don't decode.
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): AccountPublicKey;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if the string isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): AccountPublicKey;
    /**
     * Creates a new account public key from various input formats.
     *
     * # Arguments
     * * `value` - Can be any of:
     *   - An `AccountPublicKey` (it is not consumed)
     *   - A hex string with an optional `0x`/`0X` prefix (e.g., "0x1234...")
     *   - A 32-byte `Uint8Array` or `ArrayBuffer`
     *   - A Polkadot.js `Codec` object whose `.toU8a()` returns a 32-byte `Uint8Array`
     *
     * # Returns
     * A new `AccountPublicKey` object.
     *
     * # Errors
     * * `InvalidInput` if the input is none of these forms: a number, an array, an
     *   `EncryptionPublicKey` or `AccountPublicKeys`, an object whose getter or `toU8a()`
     *   throws, or a string that isn't hex.
     * * `DecodeFailed` if the bytes are not one key or not a point on the curve, and
     *   `TrailingBytes` if data follows the key.
     *
     * # Example
     * ```javascript
     * // From hex string
     * const key1 = new AccountPublicKey("0x1234...");
     *
     * // From Uint8Array
     * const key2 = new AccountPublicKey(new Uint8Array(32));
     *
     * // From Polkadot.js Codec
     * const assetKeys = (await api.query.confidentialAssets.keys(assetId)).unwrap();
     * const mediator = [...assetKeys.mediators][0]; // Mediator key from chain storage
     * const key4 = new AccountPublicKey(mediator); // Automatically calls toU8a()
     * ```
     */
    constructor(value: AccountPublicKeyLike);
    /**
     * Serializes the value to its SCALE encoding.
     *
     * # Returns
     * A `Uint8Array` containing the SCALE-encoded value.
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
}

/**
 * Contains both the account public key and encryption public key for a confidential account.
 *
 * This type combines the two public keys needed for confidential asset operations:
 * - The account public key identifies the account in the account curve tree
 * - The encryption public key allows others to encrypt data for this account
 *
 * These keys can be safely shared publicly and are required for others to send
 * confidential assets to this account.
 *
 * # Example
 * ```javascript
 * const publicKeys = accountKeys.publicKeys();
 *
 * // Access individual keys
 * const accountKey = publicKeys.accountPublicKey();
 * const encryptionKey = publicKeys.encryptionPublicKey();
 *
 * // Use in settlement legs
 * const leg = new LegBuilder(senderKeys, publicKeys, assetState, amount);
 * ```
 */
export class AccountPublicKeys {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Extracts the account public key component.
     *
     * # Returns
     * The `AccountPublicKey` used for account identification in the curve tree.
     *
     * # Example
     * ```javascript
     * const accountKey = publicKeys.accountPublicKey();
     * ```
     */
    accountPublicKey(): AccountPublicKey;
    /**
     * Extracts the encryption public key component.
     *
     * # Returns
     * The `EncryptionPublicKey` used for encrypting data to this account.
     *
     * # Example
     * ```javascript
     * const encryptionKey = publicKeys.encryptionPublicKey();
     * ```
     */
    encryptionPublicKey(): EncryptionPublicKey;
    /**
     * Deserializes a value from its SCALE encoding, as produced by `toBytes()`.
     *
     * # Errors
     * * `DecodeFailed` if the bytes don't decode.
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): AccountPublicKeys;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if the string isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): AccountPublicKeys;
    /**
     * Creates `AccountPublicKeys` from various input formats.
     *
     * # Arguments
     * * `keys` - Can be any of:
     *   - An `AccountPublicKeys` (it is not consumed)
     *   - The 64-byte SCALE encoding (the encryption key, then the account key), as a
     *     `Uint8Array`, an `ArrayBuffer`, or a hex string with an optional `0x`/`0X` prefix
     *   - A Polkadot.js `Codec` whose `toU8a()` returns that encoding
     *   - An object `{ accountPublicKey, encryptionPublicKey }`, each field in any form the
     *     `AccountPublicKey` and `EncryptionPublicKey` constructors accept (the `toJs()` form)
     *
     * # Returns
     * A new `AccountPublicKeys` object.
     *
     * # Errors
     * * `InvalidInput` if the input is none of these forms (a number, an array, another key
     *   class, an object whose getter or `toU8a()` throws), or a hex string isn't hex.
     * * `DecodeFailed` if the bytes don't decode as the two keys or a key is not a point on the
     *   curve, and `TrailingBytes` if data follows them.
     *
     * # Example
     * ```javascript
     * // From Uint8Array
     * const publicKeys = new AccountPublicKeys(uint8Array);
     *
     * // From JS object
     * const publicKeys = new AccountPublicKeys({
     *   accountPublicKey: "0x1234...",
     *   encryptionPublicKey: "0x5678..."
     * });
     *
     * // Use in settlement legs
     * const leg = new LegBuilder(senderKeys, publicKeys, assetState, amount);
     * ```
     */
    constructor(keys: AccountPublicKeysLike);
    /**
     * Serializes the value to its SCALE encoding.
     *
     * # Returns
     * A `Uint8Array` containing the SCALE-encoded value.
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
    /**
     * Exports the public keys as a JsValue for interoperability.
     */
    toJs(): { accountPublicKey: string; encryptionPublicKey: string };
    /**
     * Exports the public keys as a JSON string for debugging purposes.
     *
     * # Returns
     * A JSON string representation of the public keys.
     *
     * # Errors
     * * Throws an error if serialization to JSON fails.
     *
     * # Example
     * ```javascript
     * console.log('Public Keys:', publicKeys.toJson());
     * ```
     */
    toJson(): string;
}

/**
 * A zero-knowledge proof for registering a confidential account on-chain.
 *
 * This proof demonstrates ownership of the account keys without revealing the secret keys.
 * It must be submitted via `PolymeshSigner.registerAccount()` to create the account on-chain.
 *
 * # Example
 * ```javascript
 * const proof = accountKeys.accountRegistrationProof(myDid);
 * const result = await signer.registerAccount(proof);
 * console.log('Account registered with leaf index:', result.leafIndex());
 * ```
 */
export class AccountRegistrationProof {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Deserializes a value from its SCALE encoding, as produced by `toBytes()`.
     *
     * # Errors
     * * `DecodeFailed` if the bytes don't decode.
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): AccountRegistrationProof;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if the string isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): AccountRegistrationProof;
    /**
     * Serializes the value to its SCALE encoding.
     *
     * # Returns
     * A `Uint8Array` containing the SCALE-encoded value.
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
}

/**
 * Asset leaf path.
 *
 * Contains the curve tree path from an asset leaf to the root (without the root value itself).
 * Used when you only need the path structure without the specific root commitment.
 */
export class AssetLeafPath {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Deserializes a value from its SCALE encoding, as produced by `toBytes()`.
     *
     * # Errors
     * * `DecodeFailed` if the bytes don't decode.
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): AssetLeafPath;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if the string isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): AssetLeafPath;
    /**
     * Serializes the value to its SCALE encoding.
     *
     * # Returns
     * A `Uint8Array` containing the SCALE-encoded value.
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
}

/**
 * Asset leaf path and root.
 *
 * Contains both the curve tree path from an asset leaf to the root and the root value itself
 * at a specific block number. Assets are stored in their own curve tree separate from accounts.
 * This structure is used when building settlement proofs to prove asset states.
 */
export class AssetLeafPathAndRoot {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Deserializes a value from its SCALE encoding, as produced by `toBytes()`.
     *
     * # Errors
     * * `DecodeFailed` if the bytes don't decode.
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): AssetLeafPathAndRoot;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if the string isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): AssetLeafPathAndRoot;
    /**
     * The asset's curve tree path, without the root: what `SettlementBuilder.addAssetPath`
     * takes. With `root()` and `rootBlock()` it builds a settlement from one
     * `getLeafPathAndRoot` read, so the path, the root and the block all come from one block.
     *
     * # Returns
     * An `AssetLeafPath`.
     *
     * # Example
     * ```javascript
     * const pathAndRoot = await assetCurveTree.getLeafPathAndRoot(assetState.leafIndex());
     * const builder = new SettlementBuilder("memo", pathAndRoot.rootBlock(), pathAndRoot.root());
     * builder.addAssetPath(assetId, pathAndRoot.path());
     * ```
     */
    path(): AssetLeafPath;
    /**
     * Extracts the asset tree root from the path and root.
     *
     * The root represents the commitment to all asset states in the tree at a specific block.
     *
     * # Returns
     * An `AssetTreeRoot` instance.
     *
     * # Errors
     * * Throws an error if the root cannot be extracted from the path.
     *
     * # Example
     * ```javascript
     * const assetCurveTree = await client.getAssetCurveTree();
     * const pathAndRoot = await assetCurveTree.getLeafPathAndRoot(assetState.leafIndex());
     * const root = pathAndRoot.root();
     * ```
     */
    root(): AssetTreeRoot;
    /**
     * The block of the asset tree root this path ends at, read from the path (no request to the
     * node). It is the block a `SettlementBuilder` built with this path's `root()` takes, and the
     * block the settlement proof names (`SettlementProof.rootBlock()`).
     *
     * # Returns
     * The block number, a `number`.
     *
     * # Example
     * ```javascript
     * const pathAndRoot = await assetCurveTree.getLeafPathAndRoot(leafIndex);
     * console.log(`Root at block ${pathAndRoot.rootBlock()}`);
     * ```
     */
    rootBlock(): number;
    /**
     * Serializes the value to its SCALE encoding.
     *
     * # Returns
     * A `Uint8Array` containing the SCALE-encoded value.
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
}

/**
 * Asset leaf path builder.
 *
 * A utility for incrementally building curve tree paths for assets in the asset curve tree.
 * This builder helps you construct paths by querying on-chain data (leaves, inner nodes, and roots)
 * and assembling them into a complete path structure.
 *
 * # Workflow
 * 1. Create a new builder with the target leaf index, tree height, and block number
 * 2. Get the list of node locations needed from `nodeLocations()`
 * 3. Query the blockchain for inner nodes at those locations
 * 4. Get the range of leaf indices needed from `minLeafIndex()` / `maxLeafIndex()`
 * 5. Query the blockchain for those leaves
 * 6. Query the blockchain for the tree root at the block number
 * 7. Set all the data using `setLeaf()`, `setNodeAtIndex()`, and `setRoot()`
 * 8. Build the final path with `buildLeafPath()` or `buildLeafPathWithRoot()`
 *
 * # Example
 * ```javascript
 * const assetCurveTree = await client.getAssetCurveTree();
 * const blockNumber = await assetCurveTree.getLastBlockNumber();
 * const leafIndex = assetState.leafIndex();
 *
 * // Create the builder
 * const height = await client.getAssetTreeHeight(blockNumber);
 * const builder = new AssetLeafPathBuilder(leafIndex, height, blockNumber);
 *
 * // Query and set leaves
 * const minLeaf = builder.minLeafIndex();
 * const maxLeaf = builder.maxLeafIndex();
 * for (let i = minLeaf; i < maxLeaf; i++) {
 *   const leaf = await client.getAssetLeaf(i, blockNumber);
 *   builder.setLeaf(i, leaf);
 * }
 *
 * // Query and set inner nodes
 * const nodeLocations = builder.nodeLocations();
 * for (let i = 0; i < nodeLocations.length; i++) {
 *   const node = await client.getAssetInnerNode(nodeLocations[i], blockNumber);
 *   builder.setNodeAtIndex(i, node);
 * }
 *
 * // Query and set root
 * const root = await client.getAssetTreeRoot(blockNumber);
 * builder.setRoot(root);
 *
 * // Build the path
 * const pathAndRoot = builder.buildLeafPathWithRoot();
 * ```
 */
export class AssetLeafPathBuilder {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Builds the asset leaf path (without the root).
     *
     * Constructs the curve tree path from the target leaf to the root using the leaves and nodes
     * that have been set. The root itself is not included in the result.
     *
     * # Returns
     * An `AssetLeafPath` instance containing the curve tree path.
     *
     * # Errors
     * * Throws an error if required leaves or nodes have not been set.
     * * Throws an error if the path cannot be constructed.
     *
     * # Example
     * ```javascript
     * const builder = new AssetLeafPathBuilder(leafIndex, height, blockNumber);
     * // ... set all leaves and nodes ...
     * const path = builder.buildLeafPath();
     * ```
     */
    buildLeafPath(): AssetLeafPath;
    /**
     * Builds the asset leaf path with the root included.
     *
     * Constructs the complete curve tree path from the target leaf to the root, including the root value.
     * This is the most common method used as proofs typically require both the path and the root.
     *
     * # Returns
     * An `AssetLeafPathAndRoot` instance containing both the curve tree path and the root.
     *
     * # Errors
     * * Throws an error if required leaves, nodes, or root have not been set.
     * * Throws an error if the path cannot be constructed.
     *
     * # Example
     * ```javascript
     * const builder = new AssetLeafPathBuilder(leafIndex, height, blockNumber);
     *
     * // Set all leaves
     * const minLeaf = builder.minLeafIndex();
     * const maxLeaf = builder.maxLeafIndex();
     * for (let i = minLeaf; i < maxLeaf; i++) {
     *   const leaf = await client.getAssetLeaf(i, blockNumber);
     *   builder.setLeaf(i, leaf);
     * }
     *
     * // Set all inner nodes
     * const nodeLocations = builder.nodeLocations();
     * for (let i = 0; i < nodeLocations.length; i++) {
     *   const node = await client.getAssetInnerNode(nodeLocations[i], blockNumber);
     *   builder.setNodeAtIndex(i, node);
     * }
     *
     * // Set the root
     * const root = await client.getAssetTreeRoot(blockNumber);
     * builder.setRoot(root);
     *
     * // Build the complete path with root
     * const pathAndRoot = builder.buildLeafPathWithRoot();
     * ```
     */
    buildLeafPathWithRoot(): AssetLeafPathAndRoot;
    /**
     * Returns the `L` parameter of the asset tree.
     *
     * This represents the branching factor (arity) of the tree - how many children each node has.
     *
     * # Returns
     * The tree arity as a number: 64 for the asset tree in DART v1.
     *
     * # Example
     * ```javascript
     * const builder = new AssetLeafPathBuilder(leafIndex, height, blockNumber);
     * console.log(`Tree arity: ${builder.l()}`); // 64
     * ```
     */
    l(): number;
    /**
     * Gets the list of leaf indices that need to be queried from the blockchain.
     *
     * Returns all sibling leaf indices along the path to the target leaf.
     *
     * # Returns
     * An array of leaf indices (as numbers).
     *
     * # Example
     * ```javascript
     * const builder = new AssetLeafPathBuilder(leafIndex, height, blockNumber);
     * const leafIndices = builder.leafIndices();
     * for (const index of leafIndices) {
     *   const leaf = await client.getAssetLeaf(index, blockNumber);
     *   builder.setLeaf(index, leaf);
     * }
     * ```
     */
    leafIndices(): BigUint64Array;
    /**
     * Returns the `M` parameter of the asset tree.
     *
     * This represents the maximum number of children stored in each compressed inner node.
     *
     * # Returns
     * The compression parameter as a number: 1 in DART v1.
     *
     * # Example
     * ```javascript
     * const builder = new AssetLeafPathBuilder(leafIndex, height, blockNumber);
     * console.log(`Compression parameter: ${builder.m()}`);
     * ```
     */
    m(): number;
    /**
     * Gets the maximum leaf index that needs to be queried.
     *
     * Combined with `minLeafIndex()`, this defines a range of leaves to query.
     *
     * # Returns
     * The maximum leaf index as a number (exclusive - use `i < maxLeaf` in loops).
     *
     * # Example
     * ```javascript
     * const builder = new AssetLeafPathBuilder(leafIndex, height, blockNumber);
     * const minLeaf = builder.minLeafIndex();
     * const maxLeaf = builder.maxLeafIndex();
     * for (let i = minLeaf; i < maxLeaf; i++) {
     *   const leaf = await client.getAssetLeaf(i, blockNumber);
     *   builder.setLeaf(i, leaf);
     * }
     * ```
     */
    maxLeafIndex(): bigint;
    /**
     * Gets the minimum leaf index that needs to be queried.
     *
     * Combined with `maxLeafIndex()`, this defines a range of leaves to query.
     *
     * # Returns
     * The minimum leaf index as a number.
     *
     * # Example
     * ```javascript
     * const builder = new AssetLeafPathBuilder(leafIndex, height, blockNumber);
     * const minLeaf = builder.minLeafIndex();
     * const maxLeaf = builder.maxLeafIndex();
     * for (let i = minLeaf; i < maxLeaf; i++) {
     *   const leaf = await client.getAssetLeaf(i, blockNumber);
     *   builder.setLeaf(i, leaf);
     * }
     * ```
     */
    minLeafIndex(): bigint;
    /**
     * Creates a new asset leaf path builder.
     *
     * # Arguments
     * * `leafIndex` - The index of the target leaf in the tree, a `bigint` (typically from `assetState.leafIndex()`)
     * * `height` - The height of the tree at `block_number`: read it with
     *   `PolymeshClient.getAssetTreeHeight(blockNumber)`. The chain grows the tree as it fills (a Polymesh
     *   v8.2.1 chain starts at 1), so don't hard-code it.
     * * `blockNumber` - The block number at which to build the path
     *
     * # Returns
     * A new `AssetLeafPathBuilder` instance ready to collect tree data.
     *
     * # Errors
     * * `InvalidInput` if `leaf_index` isn't a `bigint` from 0 to 2^64 - 1 (nothing is coerced
     *   or wrapped: `-1n`, `0` and `"0"` all throw), or if `height` or `block_number` isn't an
     *   integer `number` in range.
     *
     * # Example
     * ```javascript
     * const assetCurveTree = await client.getAssetCurveTree();
     * const blockNumber = await assetCurveTree.getLastBlockNumber();
     * const leafIndex = assetState.leafIndex();
     * const builder = new AssetLeafPathBuilder(leafIndex, height, blockNumber);
     * ```
     */
    constructor(leafIndex: bigint, height: number, blockNumber: number);
    /**
     * Gets the list of inner node locations that need to be queried from the blockchain.
     *
     * Returns an array of SCALE-encoded node locations. These should be used to query
     * the on-chain storage for inner nodes.
     *
     * # Returns
     * An array of `Uint8Array` values, each representing a SCALE-encoded node location.
     *
     * # Example
     * ```javascript
     * const builder = new AssetLeafPathBuilder(leafIndex, height, blockNumber);
     * const nodeLocations = builder.nodeLocations();
     * for (let i = 0; i < nodeLocations.length; i++) {
     *   const node = await client.getAssetInnerNode(nodeLocations[i], blockNumber);
     *   builder.setNodeAtIndex(i, node);
     * }
     * ```
     */
    nodeLocations(): Uint8Array[];
    /**
     * Sets a leaf value at the specified index.
     *
     * # Arguments
     * * `leafIndex` - The index of the leaf in the tree, a `bigint` from 0 to 2^64 - 1
     * * `leaf` - The SCALE-encoded leaf value, as a `Uint8Array` or a hex string (`0x`, `0X` or no
     *   prefix), or `null`/`undefined` to remove it
     *
     * # Errors
     * * `InvalidInput` if `leaf_index` isn't a `bigint` from 0 to 2^64 - 1 (nothing is coerced
     *   or wrapped: `-1n`, `0` and `"0"` all throw).
     * * `InvalidInput` if the leaf is not a `Uint8Array`, a hex string, `null` or `undefined`
     *   (a number or an array is not coerced).
     * * `DecodeFailed` if the leaf data cannot be decoded, or `TrailingBytes` if data follows it.
     *
     * # Example
     * ```javascript
     * const builder = new AssetLeafPathBuilder(leafIndex, height, blockNumber);
     * const leaf = await client.getAssetLeaf(0n, blockNumber);
     * builder.setLeaf(0n, leaf);
     * ```
     */
    setLeaf(leafIndex: bigint, leaf?: BytesLike | null): void;
    /**
     * Sets an inner node at the specified location index.
     *
     * The location index corresponds to the position in the array returned by `nodeLocations()`.
     *
     * # Arguments
     * * `locationIndex` - The index in the node locations array
     * * `node` - The SCALE-encoded inner node, as a `Uint8Array` or a hex string (`0x`, `0X` or no
     *   prefix), or `null`/`undefined` to remove it
     *
     * # Errors
     * * Throws an error if the location index is out of bounds.
     * * `InvalidInput` if the node is not a `Uint8Array`, a hex string, `null` or `undefined`
     *   (a number or an array is not coerced).
     * * `DecodeFailed` if the node data cannot be decoded, or `TrailingBytes` if data follows it.
     *
     * # Example
     * ```javascript
     * const builder = new AssetLeafPathBuilder(leafIndex, height, blockNumber);
     * const nodeLocations = builder.nodeLocations();
     * for (let i = 0; i < nodeLocations.length; i++) {
     *   const node = await client.getAssetInnerNode(nodeLocations[i], blockNumber);
     *   builder.setNodeAtIndex(i, node);
     * }
     * ```
     */
    setNodeAtIndex(locationIndex: number, node?: BytesLike | null): void;
    /**
     * Sets the tree root value.
     *
     * # Arguments
     * * `root` - The SCALE-encoded tree root, as a `Uint8Array` or a hex string (`0x`, `0X` or
     *   no prefix)
     *
     * # Errors
     * * `InvalidInput` if the root is not a `Uint8Array` or a hex string (a number or an array
     *   is not coerced).
     * * `DecodeFailed` if the root doesn't decode, or `TrailingBytes` if data follows it. The
     *   root is checked here, when it is set, and the builder is unchanged by a failed call.
     *
     * # Example
     * ```javascript
     * const builder = new AssetLeafPathBuilder(leafIndex, height, blockNumber);
     * const root = await client.getAssetTreeRoot(blockNumber);
     * builder.setRoot(root);
     * ```
     */
    setRoot(root: BytesLike): void;
}

/**
 * A zero-knowledge proof that allows minting new confidential assets.
 *
 * This proof demonstrates that the account holder has the authority to mint assets
 * without revealing the amount being minted or the account details. Only authorized
 * issuers can generate valid minting proofs for their assets.
 *
 * # Example
 * ```javascript
 * const mintingProof = accountState.assetMintingProof(keys, path, 1000000n);
 * const results = await issuer.mintAsset(mintingProof);
 * accountState.commitPendingState(results.leafIndex());
 * ```
 */
export class AssetMintingProof {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Deserializes a value from its SCALE encoding, as produced by `toBytes()`.
     *
     * # Errors
     * * `DecodeFailed` if the bytes don't decode.
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): AssetMintingProof;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if the string isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): AssetMintingProof;
    /**
     * Gets the settlement leg this proof is for, which is none: `undefined`, since a
     * minting proof is for no leg. The leg proofs' `legRef()` returns a `LegRef`
     * `{ settlementRef, legId }`.
     *
     * # Errors
     * * `Internal` if the object can't be built.
     */
    legRef(): LegRef | undefined;
    /**
     * Gets the nullifier of the account state this proof spends: `0x` + the lowercase
     * hex of its SCALE encoding, the string `AccountAssetState.nullifier()` returned
     * before the proof was built. The chain's `AccountStateUpdated` event carries it.
     */
    nullifier(): string;
    /**
     * Gets the block number of the account curve tree root the proof was built against.
     */
    rootBlock(): number;
    /**
     * Serializes the value to its SCALE encoding.
     *
     * # Returns
     * A `Uint8Array` containing the SCALE-encoded value.
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
    /**
     * Gets the kind of account state update this proof makes, as the indexer's
     * `ConfidentialAccountStateUpdateKind` names it, the `kind` that
     * `AccountAssetState.applyObservedTransition` takes.
     *
     * # Errors
     * * `Internal` if the proof's update is not a transition, which no proof type with
     *   this method makes.
     */
    updateKind(): TransitionKind;
    /**
     * Gets the commitment of the account state this proof creates: the leaf the chain
     * inserts if the transaction succeeds, as `0x` + the lowercase hex of its SCALE
     * encoding. It is the string `AccountAssetState.pendingCommitment()` returns after
     * the proof was built.
     */
    updatedCommitment(): string;
}

/**
 * Represents the confidential asset state stored in the asset curve tree.
 *
 * This type contains the asset's unique identifier and the encryption public keys
 * of all mediators and auditors associated with the asset. This information is needed
 * to encrypt settlement legs so that mediators and auditors can decrypt and verify
 * confidential transactions.
 *
 * # Examples
 * ```javascript
 * // From Polkadot.js chain data (recommended)
 * const assetKeys = await api.query.confidentialAssets.keys(assetId);
 * const assetState = new AssetState(assetId, assetKeys.unwrap());
 *
 * // From keys (each in any form its key class takes, such as hex)
 * const assetState = new AssetState(assetId, {
 *     encKeys: ["0x5678...", "0xabcd..."], // auditor and mediator encryption public keys
 *     mediators: ["0x1234..."],            // mediator account public keys
 * });
 *
 * // Use in settlement legs
 * const leg = new LegBuilder(senderKeys, receiverKeys, assetState, amount);
 * ```
 */
export class AssetState {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Gets the unique asset identifier.
     *
     * # Returns
     * The asset ID as a number.
     *
     * # Example
     * ```javascript
     * const assetId = assetState.assetId();
     * console.log('Asset ID:', assetId);
     * ```
     */
    assetId(): number;
    /**
     * Gets the number of distinct encryption keys the asset's legs are encrypted to: its
     * auditors' and its mediators' encryption keys together (the chain's `enc_keys`, a set). The
     * chain keeps no separate auditor list, so the number of auditors can't be read from the
     * state; `mediatorCount()` counts the mediators' account keys.
     *
     * # Example
     * ```javascript
     * console.log('Encryption keys (auditors and mediators):', assetState.encryptionKeyCount());
     * ```
     */
    encryptionKeyCount(): number;
    /**
     * Deserializes a value from its SCALE encoding, as produced by `toBytes()`.
     *
     * # Errors
     * * `DecodeFailed` if the bytes don't decode.
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): AssetState;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if the string isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): AssetState;
    /**
     * Returns `true` if the asset is frozen. The chain rejects new settlements for a frozen asset.
     *
     * # Example
     * ```javascript
     * const assetState = await client.getAssetState(assetId);
     * if (assetState.isFrozen()) {
     *     console.log('Asset is frozen');
     * }
     * ```
     */
    isFrozen(): boolean;
    /**
     * Gets the leaf index of this asset in the asset curve tree.
     *
     * The leaf index is used to retrieve the asset's curve tree path for settlement proofs.
     * Currently this is the same as the asset ID, but may change in future versions.
     *
     * # Returns
     * The leaf index as a `bigint` (u64).
     *
     * # Example
     * ```javascript
     * const leafIndex = assetState.leafIndex();
     * const pathAndRoot = await assetCurveTree.getLeafPathAndRoot(leafIndex, blockNumber);
     * settlementBuilder.addAssetPath(assetId, pathAndRoot.path());
     * ```
     */
    leafIndex(): bigint;
    /**
     * Gets the number of mediators associated with this asset.
     *
     * # Returns
     * The count of mediators as a number.
     *
     * # Example
     * ```javascript
     * console.log('Mediators:', assetState.mediatorCount());
     * ```
     */
    mediatorCount(): number;
    /**
     * Creates a new asset state from the chain's `confidentialAssets.keys(assetId)` and
     * `confidentialAssets.assetFrozen(assetId)` values.
     *
     * # Arguments
     * * `assetId` - The unique identifier for this confidential asset (as a number).
     * * `assetKeys` - An `AssetKeysLike`: the SCALE-encoded `AssetKeys` as a hex string, a
     *   `Uint8Array`, an `ArrayBuffer` or a Polkadot.js `Codec` (the chain's `Keys` value, such
     *   as `keys.unwrap()`), or an object `{ encKeys, mediators }` (or `enc_keys`, the chain's
     *   name) where `encKeys` are the auditor and mediator encryption public keys
     *   (`EncryptionPublicKeyLike`) and `mediators` the mediator account public keys
     *   (`AccountPublicKeyLike`). A number array is not bytes: it is `InvalidInput`.
     * * `frozen` - Whether the asset is frozen: `true` or `false`. `null` or `undefined` means
     *   `false`. Pass a boolean, such as the chain's `assetFrozen(assetId).isSome`, not the
     *   Codec itself.
     *
     * # Returns
     * A new `AssetState` object.
     *
     * # Errors
     * * `DecodeFailed` if the bytes don't decode, or any key isn't a point on the curve or is the
     *   identity, and `TrailingBytes` if the bytes have data after the keys.
     * * In the object form, a key that doesn't parse throws what it throws on its own (same
     *   code), its message prefixed `Failed to decode asset keys from object: encKeys[0]: `; a
     *   missing or duplicated field is `DecodeFailed` (``… missing field `mediators` ``), and a
     *   field that isn't an array `InvalidInput`.
     * * `InvalidInput` if `assetKeys` is none of these forms (a number, an array, `null`), its
     *   hex isn't hex, or a getter, `Proxy` trap or `toU8a()` throws.
     * * `InvalidInput` if `frozen` is not a boolean, `null` or `undefined` (`"false"`, `1` or a
     *   Codec is not coerced).
     *
     * # Examples
     * ```javascript
     * // From Polkadot.js chain data (recommended)
     * const assetKeys = await api.query.confidentialAssets.keys(assetId);
     * const frozen = await api.query.confidentialAssets.assetFrozen(assetId);
     * const assetState = new AssetState(assetId, assetKeys.unwrap(), frozen.isSome);
     *
     * // Use in settlement legs
     * const leg = new LegBuilder(senderKeys, receiverKeys, assetState, amount);
     * ```
     */
    constructor(assetId: number, assetKeys: AssetKeysLike, frozen?: boolean | null);
    /**
     * Serializes the value to its SCALE encoding.
     *
     * # Returns
     * A `Uint8Array` containing the SCALE-encoded value.
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
    /**
     * Exports the asset state as a JSON string for debugging purposes.
     *
     * # Returns
     * A JSON string representation of the asset state.
     *
     * # Errors
     * * Throws an error if serialization to JSON fails.
     *
     * # Example
     * ```javascript
     * console.log('Asset State:', assetState.toJson());
     * ```
     */
    toJson(): string;
}

/**
 * Asset tree root.
 *
 * Represents the root commitment of the asset curve tree at a specific point in time.
 * This root is used in settlement proofs to verify that asset states are valid.
 */
export class AssetTreeRoot {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Deserializes a value from its SCALE encoding, as produced by `toBytes()`.
     *
     * # Errors
     * * `DecodeFailed` if the bytes don't decode.
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): AssetTreeRoot;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if the string isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): AssetTreeRoot;
    /**
     * Serializes the value to its SCALE encoding.
     *
     * # Returns
     * A `Uint8Array` containing the SCALE-encoded value.
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
}

/**
 * A batched collection of account asset registration proofs for multiple accounts.
 *
 * This allows registering multiple accounts for an asset in a single transaction,
 * which is more efficient than registering each account individually.
 *
 * # Example
 * ```javascript
 * // Typically created from individual registration proofs
 * const batchedProof = registration.batchedProof();
 * const bytes = batchedProof.toBytes();
 * ```
 */
export class BatchedAccountAssetRegistrationProof {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Deserializes a value from its SCALE encoding, as produced by `toBytes()`.
     *
     * # Errors
     * * `DecodeFailed` if the bytes don't decode.
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): BatchedAccountAssetRegistrationProof;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if the string isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): BatchedAccountAssetRegistrationProof;
    /**
     * Serializes the value to its SCALE encoding.
     *
     * # Returns
     * A `Uint8Array` containing the SCALE-encoded value.
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
}

/**
 * The contents of a key file opened by `decryptKeyFile`.
 *
 * `name` and `derivationPath` aren't authenticated by the encryption; don't base security
 * decisions on them.
 */
export class DecryptedKeyFile {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * The account keys.
     */
    accountKeys(): AccountKeys;
    /**
     * When the file was written (`meta.created`), in Unix milliseconds. Informational only: a
     * host that re-encrypts the keys, for example to change the password, can keep it.
     *
     * Always an integer from 0 to 2^53 - 1, so it is exact as a JavaScript number.
     */
    created(): number;
    /**
     * The path the keys were derived at, if the file records it. Informational only.
     */
    derivationPath(): string | undefined;
    /**
     * The account's label. May be empty.
     */
    name(): string;
}

/**
 * Contains the encryption secret key for decrypting confidential transaction data.
 *
 * This type is used by mediators and auditors to decrypt settlement leg information.
 * It can also be extracted from `AccountKeys` for accounts to decrypt their own
 * transaction details.
 *
 * # Example
 * ```javascript
 * // Extract from account keys
 * const encKeyPair = accountKeys.encryptionKeyPair();
 *
 * // Decrypt settlement legs as mediator/auditor
 * const decryptedLegs = settlementLegs.tryDecryptAsMediatorOrAuditor(encKeyPair);
 * ```
 */
export class EncryptionKeyPair {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Clears the encryption secret key from memory by zeroing it out.
     *
     * The `EncryptionKeyPair` instance can't be used after calling this method.
     */
    clear(): void;
}

/**
 * The public key used for encrypting confidential transaction data.
 *
 * This key allows others to encrypt settlement leg information and transaction
 * details that only the holder of the corresponding secret key can decrypt.
 * It's essential for maintaining confidentiality in settlements.
 *
 * # Example
 * ```javascript
 * // From AccountPublicKeys
 * const encKey = publicKeys.encryptionPublicKey();
 *
 * // From hex string or bytes
 * const encKey = new EncryptionPublicKey("0x1234...");
 * const encKey = new EncryptionPublicKey(uint8Array);
 *
 * // Use in AssetState
 * const assetState = new AssetState(assetId, {
 *     encKeys: [auditorEncKey.toHex(), mediatorEncKey.toHex()],
 *     mediators: [mediatorAccountKey.toHex()],
 * });
 * ```
 */
export class EncryptionPublicKey {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Deserializes a value from its SCALE encoding, as produced by `toBytes()`.
     *
     * # Errors
     * * `DecodeFailed` if the bytes don't decode.
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): EncryptionPublicKey;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if the string isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): EncryptionPublicKey;
    /**
     * Creates a new encryption public key from various input formats.
     *
     * # Arguments
     * * `value` - Can be any of:
     *   - An `EncryptionPublicKey` (it is not consumed)
     *   - A hex string with an optional `0x`/`0X` prefix (e.g., "0x1234...")
     *   - A 32-byte `Uint8Array` or `ArrayBuffer`
     *   - A Polkadot.js `Codec` object whose `.toU8a()` returns a 32-byte `Uint8Array`
     *
     * # Returns
     * A new `EncryptionPublicKey` object.
     *
     * # Errors
     * * `InvalidInput` if the input is none of these forms: a number, an array, an
     *   `AccountPublicKey` or `AccountPublicKeys`, an object whose getter or `toU8a()` throws,
     *   or a string that isn't hex.
     * * `DecodeFailed` if the bytes are not one key or not a point on the curve, and
     *   `TrailingBytes` if data follows the key.
     *
     * # Example
     * ```javascript
     * // From hex string
     * const key1 = new EncryptionPublicKey("0x1234...");
     *
     * // From Uint8Array
     * const key2 = new EncryptionPublicKey(new Uint8Array(32));
     *
     * // From Polkadot.js Codec
     * const assetKeys = (await api.query.confidentialAssets.keys(assetId)).unwrap();
     * const encKey = [...assetKeys.encKeys][0]; // Auditor or mediator key from chain storage
     * const key4 = new EncryptionPublicKey(encKey); // Automatically calls toU8a()
     * ```
     */
    constructor(value: EncryptionPublicKeyLike);
    /**
     * Serializes the value to its SCALE encoding.
     *
     * # Returns
     * A `Uint8Array` containing the SCALE-encoded value.
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
}

/**
 * Fee account leaf path and root.
 *
 * Contains both the curve tree path from a fee account leaf to the root and the root value itself
 * at a specific block number. Used for generating zero-knowledge proofs about fee account states.
 */
export class FeeAccountLeafPathAndRoot {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Deserializes a value from its SCALE encoding, as produced by `toBytes()`.
     *
     * # Errors
     * * `DecodeFailed` if the bytes don't decode.
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): FeeAccountLeafPathAndRoot;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if the string isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): FeeAccountLeafPathAndRoot;
    /**
     * The block of the fee account tree root this path ends at, read from the path (no request to the
     * node). A proof built from it is against this block's root.
     *
     * # Returns
     * The block number, a `number`.
     *
     * # Example
     * ```javascript
     * const pathAndRoot = await feeAccountCurveTree.getLeafPathAndRoot(leafIndex);
     * console.log(`Root at block ${pathAndRoot.rootBlock()}`);
     * ```
     */
    rootBlock(): number;
    /**
     * Serializes the value to its SCALE encoding.
     *
     * # Returns
     * A `Uint8Array` containing the SCALE-encoded value.
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
}

/**
 * Zero-knowledge proof that the receiver affirms a settlement leg and receives its amount at
 * once.
 *
 * Built by `AccountAssetState.instantReceiverAffirmationProof()`. The receiver's balance goes up by
 * the leg amount and its pending transaction counter is unchanged: no `receiverClaimProof()`
 * follows.
 *
 * The chain accepts it only as the settlement's **last pending affirmation**: every other party
 * of every leg, mediators included, must have affirmed already, or it fails with
 * `NotLastPendingAffirmation` (also the error for an unknown, executed or rejected settlement).
 * The settlement then executes in the same transaction. If this account already affirmed the
 * leg, it fails with `InvalidAffirmationStatusTransition`, and for a wrong `legId` with
 * `LegNotFound`. A refused affirmation still pays the transaction fee, so check before building:
 * `api.query.confidentialAssets.settlementPendingAffirmations(settlementRef)` must be `1`, and
 * `legAffirmationStatus(settlementRef, legId, 'Receiver')` must be `Pending`. The check is a
 * snapshot: another party can still reject the settlement before the transaction is included.
 * The library can't see the settlement, so a refused affirmation still builds a proof: if the
 * chain refuses it, call `discardPendingState()`. See
 * `AccountAssetState.instantReceiverAffirmationProof()`.
 *
 * Submit it with `PolymeshSigner.instantReceiverAffirmation()`, or as the
 * `confidentialAssets.instantReceiverAffirmation` extrinsic with Polkadot.js (`proof.toHex()`).
 *
 * # Example
 * ```javascript
 * const proof = investorAccountState.instantReceiverAffirmationProof(
 *   investorKeys,
 *   accountPath,
 *   { settlementRef, legId },
 *   encryptedLeg,
 *   { assetId, amount },
 * );
 *
 * // Submit the affirmation
 * const result = await investor.instantReceiverAffirmation(proof);
 * ```
 */
export class InstantReceiverAffirmationProof {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Deserializes a value from its SCALE encoding, as produced by `toBytes()`.
     *
     * # Errors
     * * `DecodeFailed` if the bytes don't decode.
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): InstantReceiverAffirmationProof;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if the string isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): InstantReceiverAffirmationProof;
    /**
     * Gets the settlement leg this proof is for, `{ settlementRef, legId }`, in the form
     * the leg proof builders take as their `legRef`: `settlementRef` is `0x` + the
     * lowercase hex of the 32-byte settlement reference, and `legId` the leg's index in
     * the settlement. It is never `undefined`: a leg proof is always for a leg.
     *
     * # Errors
     * * `Internal` if the object can't be built, or if the proof's update is for no leg,
     *   which no leg proof's is.
     */
    legRef(): LegRef;
    /**
     * Gets the nullifier of the account state this proof spends: `0x` + the lowercase
     * hex of its SCALE encoding, the string `AccountAssetState.nullifier()` returned
     * before the proof was built. The chain's `AccountStateUpdated` event carries it.
     */
    nullifier(): string;
    /**
     * Gets the block number of the account curve tree root the proof was built against.
     */
    rootBlock(): number;
    /**
     * Serializes the value to its SCALE encoding.
     *
     * # Returns
     * A `Uint8Array` containing the SCALE-encoded value.
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
    /**
     * Gets the kind of account state update this proof makes, as the indexer's
     * `ConfidentialAccountStateUpdateKind` names it, the `kind` that
     * `AccountAssetState.applyObservedTransition` takes.
     *
     * # Errors
     * * `Internal` if the proof's update is not a transition, which no proof type with
     *   this method makes.
     */
    updateKind(): TransitionKind;
    /**
     * Gets the commitment of the account state this proof creates: the leaf the chain
     * inserts if the transaction succeeds, as `0x` + the lowercase hex of its SCALE
     * encoding. It is the string `AccountAssetState.pendingCommitment()` returns after
     * the proof was built.
     */
    updatedCommitment(): string;
}

/**
 * Zero-knowledge proof that the sender affirms a settlement leg and sends its amount at once.
 *
 * Built by `AccountAssetState.instantSenderAffirmationProof()`. The sender's balance goes down by the
 * leg amount and its pending transaction counter is unchanged: no `senderCounterUpdateProof()`
 * follows.
 *
 * The chain accepts it only as the settlement's **last pending affirmation**: every other party
 * of every leg, mediators included, must have affirmed already, or it fails with
 * `NotLastPendingAffirmation` (also the error for an unknown, executed or rejected settlement).
 * The settlement then executes in the same transaction. If this account already affirmed the
 * leg, it fails with `InvalidAffirmationStatusTransition`, and for a wrong `legId` with
 * `LegNotFound`. A refused affirmation still pays the transaction fee, so check before building:
 * `api.query.confidentialAssets.settlementPendingAffirmations(settlementRef)` must be `1`, and
 * `legAffirmationStatus(settlementRef, legId, 'Sender')` must be `Pending`. The check is a
 * snapshot: another party can still reject the settlement before the transaction is included.
 * The library can't see the settlement, so a refused affirmation still builds a proof: if the
 * chain refuses it, call `discardPendingState()`. See
 * `AccountAssetState.instantSenderAffirmationProof()`.
 *
 * Submit it with `PolymeshSigner.instantSenderAffirmation()`, or as the
 * `confidentialAssets.instantSenderAffirmation` extrinsic with Polkadot.js (`proof.toHex()`).
 *
 * # Example
 * ```javascript
 * const proof = issuerAccountState.instantSenderAffirmationProof(
 *   issuerKeys,
 *   accountPath,
 *   { settlementRef, legId },
 *   encryptedLeg,
 *   { assetId, amount },
 * );
 *
 * // Submit the affirmation
 * const result = await issuer.instantSenderAffirmation(proof);
 * ```
 */
export class InstantSenderAffirmationProof {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Deserializes a value from its SCALE encoding, as produced by `toBytes()`.
     *
     * # Errors
     * * `DecodeFailed` if the bytes don't decode.
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): InstantSenderAffirmationProof;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if the string isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): InstantSenderAffirmationProof;
    /**
     * Gets the settlement leg this proof is for, `{ settlementRef, legId }`, in the form
     * the leg proof builders take as their `legRef`: `settlementRef` is `0x` + the
     * lowercase hex of the 32-byte settlement reference, and `legId` the leg's index in
     * the settlement. It is never `undefined`: a leg proof is always for a leg.
     *
     * # Errors
     * * `Internal` if the object can't be built, or if the proof's update is for no leg,
     *   which no leg proof's is.
     */
    legRef(): LegRef;
    /**
     * Gets the nullifier of the account state this proof spends: `0x` + the lowercase
     * hex of its SCALE encoding, the string `AccountAssetState.nullifier()` returned
     * before the proof was built. The chain's `AccountStateUpdated` event carries it.
     */
    nullifier(): string;
    /**
     * Gets the block number of the account curve tree root the proof was built against.
     */
    rootBlock(): number;
    /**
     * Serializes the value to its SCALE encoding.
     *
     * # Returns
     * A `Uint8Array` containing the SCALE-encoded value.
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
    /**
     * Gets the kind of account state update this proof makes, as the indexer's
     * `ConfidentialAccountStateUpdateKind` names it, the `kind` that
     * `AccountAssetState.applyObservedTransition` takes.
     *
     * # Errors
     * * `Internal` if the proof's update is not a transition, which no proof type with
     *   this method makes.
     */
    updateKind(): TransitionKind;
    /**
     * Gets the commitment of the account state this proof creates: the leaf the chain
     * inserts if the transaction succeeds, as `0x` + the lowercase hex of its SCALE
     * encoding. It is the string `AccountAssetState.pendingCommitment()` returns after
     * the proof was built.
     */
    updatedCommitment(): string;
}

/**
 * A settlement bundled with every leg's affirmations, for the `executeInstantSettlement`
 * transaction. Built with `InstantSettlementProofBuilder`.
 */
export class InstantSettlementProof {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Deserializes a value from its SCALE encoding, as produced by `toBytes()`.
     *
     * # Errors
     * * `DecodeFailed` if the bytes don't decode.
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): InstantSettlementProof;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if the string isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): InstantSettlementProof;
    /**
     * Gets the number of legs.
     */
    legCount(): number;
    /**
     * Gets the settlement reference, as a "0x"-prefixed hex string.
     */
    settlementRef(): any;
    /**
     * Serializes the value to its SCALE encoding.
     *
     * # Returns
     * A `Uint8Array` containing the SCALE-encoded value.
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
}

/**
 * Bundles a `SettlementProof` with every leg's sender, receiver and mediator affirmations into
 * an `InstantSettlementProof`, which creates and settles the settlement in one transaction.
 *
 * Legs are added in order, each with its own leg ID, and every mediator of a leg must accept.
 * The chain verifies every proof in the bundle against the submitting signer's account, so the
 * settlement and every affirmation are generated with the same `submitter`.
 *
 * # Example
 * ```javascript
 * const submitter = issuer.accountIdBytes();
 * const settlement = settlementBuilder.build(submitter);
 * const settlementRef = settlement.settlementRef();
 * const legs = settlement.getEncryptedLegs();
 * const legRef = { settlementRef, legId: 0 };
 * const check = { assetId, amount };
 * const sender = senderState.instantSenderAffirmationProof(
 *   senderKeys, senderPath, legRef, legs.getLeg(0), check, submitter);
 * const receiver = receiverState.instantReceiverAffirmationProof(
 *   receiverKeys, receiverPath, legRef, legs.getLeg(0), check, submitter);
 *
 * const builder = new InstantSettlementProofBuilder(settlement);
 * builder.addLeg(sender, receiver);
 * builder.addMediatorAffirmation(0, mediatorKeys.mediatorAffirmationProof(
 *   legRef, legs.getLeg(0), true, check, submitter));
 * const proof = builder.build();
 * await issuer.executeInstantSettlement(proof);
 * ```
 */
export class InstantSettlementProofBuilder {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Adds the sender and receiver affirmations of the next leg, whose leg ID is the number of
     * legs added so far.
     *
     * # Errors
     * * Throws an `InvalidInput` error if every leg of the settlement is already added, or if
     *   either proof is for a different leg.
     */
    addLeg(sender: InstantSenderAffirmationProof, receiver: InstantReceiverAffirmationProof): void;
    /**
     * Adds a mediator's affirmation to leg `leg_id`.
     *
     * # Errors
     * * Throws an `InvalidInput` error if `leg_id` is not an integer from 0 to 255, if leg
     *   `leg_id` is not added yet, if the proof is for a
     *   different leg or rejects the leg, or if the leg already has an affirmation from the same
     *   mediator.
     */
    addMediatorAffirmation(legId: number, proof: MediatorAffirmationProof): void;
    /**
     * Builds the `InstantSettlementProof`.
     *
     * # Errors
     * * Throws an `InvalidInput` error if a leg of the settlement has no affirmations, if a leg
     *   with a hidden asset ID lacks an affirmation from one of its mediators (a leg with a
     *   revealed asset ID takes its mediators from the asset, so the chain checks that count), or
     *   if a leg has more mediators than the chain allows.
     */
    build(): InstantSettlementProof;
    /**
     * Starts a bundle for `settlement`.
     */
    constructor(settlement: SettlementProof);
}

/**
 * Holds the information needed for a single transfer leg in a settlement.
 *
 * A leg represents a confidential transfer of a specific amount of an asset from one
 * account to another. The leg builder contains all the public information needed to
 * encrypt the leg details and generate the settlement proof.
 *
 * # Example
 * ```javascript
 * // Create a leg to transfer 1000 units from sender to receiver
 * const leg = new LegBuilder(
 *     senderPublicKeys,
 *     receiverPublicKeys,
 *     assetState,
 *     1000n  // amount as BigInt
 * );
 *
 * // Add to settlement
 * settlementBuilder.addLeg(leg);
 * ```
 */
export class LegBuilder {
    /**
     ** Return copy of self without private attributes.
     */
    toJSON(): Object;
    /**
     * Return stringified version of self.
     */
    toString(): string;
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Creates a new transfer leg for a settlement.
     *
     * # Arguments
     * * `sender` - The sender's account public keys (`AccountPublicKeys`).
     * * `receiver` - The receiver's account public keys (`AccountPublicKeys`).
     * * `asset` - The asset state containing mediator and auditor encryption keys (`AssetState`).
     * * `amount` - The amount to transfer. Accepts:
     *   - JavaScript number (e.g., `1000`)
     *   - JavaScript BigInt (e.g., `1000n`)
     *   - Decimal string (e.g., `"1000"`)
     *   - Hex string with 0x prefix (e.g., `"0x3e8"`)
     *
     * # Returns
     * A new `LegBuilder` instance.
     *
     * # Errors
     * * Throws `InvalidInput` if the amount isn't a valid `BalanceLike`.
     *
     * # On-chain Data
     * All the required information can be queried from on-chain:
     * - `confidentialAssets.accountEncryptionKey(accountPublicKey)` - Get encryption keys
     * - `confidentialAssets.keys(assetId)` - Get asset auditor/mediator keys
     *
     * # Example
     * ```javascript
     * const leg = new LegBuilder(
     *     issuerPublicKeys,
     *     investorPublicKeys,
     *     assetState,
     *     250n  // Transfer 250 units
     * );
     * settlementBuilder.addLeg(leg);
     * ```
     */
    constructor(sender: AccountPublicKeys, receiver: AccountPublicKeys, asset: AssetState, amount: BalanceLike);
    /**
     * The amount to transfer, as a `bigint`.
     */
    get amount(): bigint;
    /**
     * Sets the amount to transfer, a `BalanceLike` read as the constructor reads its `amount`.
     *
     * # Errors
     * * Throws `InvalidInput` if the amount isn't a valid `BalanceLike` (nothing is coerced or
     *   wrapped: `-1n`, `2n ** 64n`, `true` and `1.5` all throw). The amount is left unchanged.
     */
    set amount(value: BalanceLike);
    /**
     * The asset state (a copy).
     */
    asset: AssetState;
    /**
     * The receiver's account public keys (a copy).
     */
    receiver: AccountPublicKeys;
    /**
     * The sender's account public keys (a copy).
     */
    sender: AccountPublicKeys;
}

/**
 * The seed that all of a wallet's DART account keys are derived from.
 *
 * Create it from a BIP-39 mnemonic with `MasterSeed.fromMnemonic`, then derive each account's
 * keys with `deriveAccountKeys(account)`. Call `clear()` when it's no longer needed.
 *
 * # Example
 * ```javascript
 * const mnemonic = generateMnemonic();
 * const masterSeed = MasterSeed.fromMnemonic(mnemonic);
 * const keys = masterSeed.deriveAccountKeys(0);
 * masterSeed.clear();
 * ```
 */
export class MasterSeed {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Clears the seed from memory by zeroing it out.
     *
     * The `MasterSeed` instance can't be used after calling this method.
     */
    clear(): void;
    /**
     * Derives the keys of an account, at path `m/44'/595'/{account}'/0/0`.
     *
     * # Arguments
     * * `account` - The account index, an integer from 0 to 2^31 - 1.
     *
     * # Returns
     * The account's `AccountKeys`. The same seed and account always give the same keys.
     *
     * # Errors
     * * Throws an `InvalidInput` error if `account` isn't a number that is an integer from 0 to
     *   2^31 - 1 (`Invalid account: expected an integer from 0 to 2^31 - 1, not …`). Nothing is
     *   coerced: `null`, `false`, `[]`, `"0"` and `24.7` are rejected.
     *
     * # Example
     * ```javascript
     * const keys = masterSeed.deriveAccountKeys(0);
     * ```
     */
    deriveAccountKeys(account: number): AccountKeys;
    /**
     * Creates a MasterSeed from raw seed bytes. For tests and advanced hosts; wallets should use
     * `fromMnemonic`.
     *
     * # Arguments
     * * `seed` - At least 32 bytes.
     *
     * # Errors
     * * Throws an error if the seed is shorter than 32 bytes.
     */
    static fromBytes(seed: Uint8Array): MasterSeed;
    /**
     * Creates a MasterSeed from a BIP-39 mnemonic (English wordlist).
     *
     * The phrase and passphrase are NFKD-normalised and the phrase's whitespace is ignored, per
     * BIP-39. The 64-byte BIP-39 seed (PBKDF2-HMAC-SHA512, 2048 rounds) is the master seed.
     *
     * # Arguments
     * * `phrase` - A 12, 15, 18, 21 or 24-word mnemonic.
     * * `passphrase` - The optional BIP-39 passphrase. Defaults to the empty string.
     *
     * # Errors
     * * Throws an error if a word isn't in the English wordlist, the word count is wrong, or
     *   the checksum doesn't match.
     *
     * # Example
     * ```javascript
     * const masterSeed = MasterSeed.fromMnemonic(mnemonic, "optional passphrase");
     * ```
     */
    static fromMnemonic(phrase: string, passphrase?: string | null): MasterSeed;
    /**
     * The derivation path template, `m/44'/595'/{account}'/0/0`.
     */
    static readonly DART_KEY_PATH_TEMPLATE: string;
}

/**
 * Zero-knowledge proof for mediator affirmation of a settlement.
 *
 * Mediators (also called auditors) are special parties that can observe and validate
 * confidential settlements. They generate this proof to affirm a settlement using their
 * encryption keys. This allows them to audit the settlement without blocking it.
 *
 * # Example
 * ```javascript
 * // Decrypt and verify the settlement leg as mediator
 * const decryptedLeg = encryptedLeg.decrypt(mediatorEncryptionKey);
 *
 * // Mediator generates affirmation proof (implementation dependent on use case)
 * const proof = ...; // Generated through mediator-specific flow
 *
 * // Submit the affirmation
 * const result = await mediator.mediatorAffirmation(proof);
 * ```
 */
export class MediatorAffirmationProof {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Deserializes a value from its SCALE encoding, as produced by `toBytes()`.
     *
     * # Errors
     * * `DecodeFailed` if the bytes don't decode.
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): MediatorAffirmationProof;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if the string isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): MediatorAffirmationProof;
    /**
     * Gets the settlement leg this proof affirms or rejects, `{ settlementRef, legId }`, as the
     * leg proofs' `legRef()` gives it: `settlementRef` is `0x` + the lowercase hex of the
     * 32-byte settlement reference, and `legId` the leg's index in the settlement. A host matches
     * it to the chain's mediator affirmation event, and the leg proof builders take it back as
     * their `legRef`. It is never `undefined`: a mediator affirmation is always for a leg.
     *
     * # Errors
     * * `Internal` if the object can't be built.
     */
    legRef(): LegRef;
    /**
     * Serializes the value to its SCALE encoding.
     *
     * # Returns
     * A `Uint8Array` containing the SCALE-encoded value.
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
}

/**
 * Zero-knowledge proof that the receiver affirms a settlement leg.
 *
 * This proof is generated by the receiver to affirm their participation in a settlement leg.
 * After the receiver affirms, they can later claim the transferred assets.
 * The proof is submitted on-chain via the `receiverAffirmation` transaction.
 *
 * # Example
 * ```javascript
 * // Generate receiver affirmation proof
 * const proof = investorAccountState.receiverAffirmationProof(
 *   investorKeys,
 *   accountPath,
 *   { settlementRef, legId },
 *   encryptedLeg,
 *   { assetId, amount },
 * );
 *
 * // Submit the affirmation
 * const result = await investor.receiverAffirmation(proof);
 * ```
 */
export class ReceiverAffirmationProof {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Deserializes a value from its SCALE encoding, as produced by `toBytes()`.
     *
     * # Errors
     * * `DecodeFailed` if the bytes don't decode.
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): ReceiverAffirmationProof;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if the string isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): ReceiverAffirmationProof;
    /**
     * Gets the settlement leg this proof is for, `{ settlementRef, legId }`, in the form
     * the leg proof builders take as their `legRef`: `settlementRef` is `0x` + the
     * lowercase hex of the 32-byte settlement reference, and `legId` the leg's index in
     * the settlement. It is never `undefined`: a leg proof is always for a leg.
     *
     * # Errors
     * * `Internal` if the object can't be built, or if the proof's update is for no leg,
     *   which no leg proof's is.
     */
    legRef(): LegRef;
    /**
     * Gets the nullifier of the account state this proof spends: `0x` + the lowercase
     * hex of its SCALE encoding, the string `AccountAssetState.nullifier()` returned
     * before the proof was built. The chain's `AccountStateUpdated` event carries it.
     */
    nullifier(): string;
    /**
     * Gets the block number of the account curve tree root the proof was built against.
     */
    rootBlock(): number;
    /**
     * Serializes the value to its SCALE encoding.
     *
     * # Returns
     * A `Uint8Array` containing the SCALE-encoded value.
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
    /**
     * Gets the kind of account state update this proof makes, as the indexer's
     * `ConfidentialAccountStateUpdateKind` names it, the `kind` that
     * `AccountAssetState.applyObservedTransition` takes.
     *
     * # Errors
     * * `Internal` if the proof's update is not a transition, which no proof type with
     *   this method makes.
     */
    updateKind(): TransitionKind;
    /**
     * Gets the commitment of the account state this proof creates: the leaf the chain
     * inserts if the transaction succeeds, as `0x` + the lowercase hex of its SCALE
     * encoding. It is the string `AccountAssetState.pendingCommitment()` returns after
     * the proof was built.
     */
    updatedCommitment(): string;
}

/**
 * Zero-knowledge proof for claiming assets from a settlement leg.
 *
 * After a settlement leg has been affirmed by both sender and receiver, the receiver
 * generates this proof to claim the transferred assets. This updates the receiver's
 * on-chain balance commitment. The proof is submitted via the `receiverClaim` transaction.
 *
 * # Example
 * ```javascript
 * // Generate claim proof
 * const proof = investorAccountState.receiverClaimProof(
 *   investorKeys,
 *   accountPath,
 *   { settlementRef, legId },
 *   encryptedLeg,
 *   { assetId, amount },
 * );
 *
 * // Submit the claim
 * const result = await investor.receiverClaim(proof);
 * ```
 */
export class ReceiverClaimProof {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Deserializes a value from its SCALE encoding, as produced by `toBytes()`.
     *
     * # Errors
     * * `DecodeFailed` if the bytes don't decode.
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): ReceiverClaimProof;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if the string isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): ReceiverClaimProof;
    /**
     * Gets the settlement leg this proof is for, `{ settlementRef, legId }`, in the form
     * the leg proof builders take as their `legRef`: `settlementRef` is `0x` + the
     * lowercase hex of the 32-byte settlement reference, and `legId` the leg's index in
     * the settlement. It is never `undefined`: a leg proof is always for a leg.
     *
     * # Errors
     * * `Internal` if the object can't be built, or if the proof's update is for no leg,
     *   which no leg proof's is.
     */
    legRef(): LegRef;
    /**
     * Gets the nullifier of the account state this proof spends: `0x` + the lowercase
     * hex of its SCALE encoding, the string `AccountAssetState.nullifier()` returned
     * before the proof was built. The chain's `AccountStateUpdated` event carries it.
     */
    nullifier(): string;
    /**
     * Gets the block number of the account curve tree root the proof was built against.
     */
    rootBlock(): number;
    /**
     * Serializes the value to its SCALE encoding.
     *
     * # Returns
     * A `Uint8Array` containing the SCALE-encoded value.
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
    /**
     * Gets the kind of account state update this proof makes, as the indexer's
     * `ConfidentialAccountStateUpdateKind` names it, the `kind` that
     * `AccountAssetState.applyObservedTransition` takes.
     *
     * # Errors
     * * `Internal` if the proof's update is not a transition, which no proof type with
     *   this method makes.
     */
    updateKind(): TransitionKind;
    /**
     * Gets the commitment of the account state this proof creates: the leaf the chain
     * inserts if the transaction succeeds, as `0x` + the lowercase hex of its SCALE
     * encoding. It is the string `AccountAssetState.pendingCommitment()` returns after
     * the proof was built.
     */
    updatedCommitment(): string;
}

/**
 * Zero-knowledge proof for reversing a receiver's affirmation of a settlement leg.
 *
 * A receiver that has affirmed a leg generates this proof to revert the affirmation. The
 * receiver's balance is unchanged; the proof takes away the pending transaction counter that the
 * affirmation added.
 *
 * The chain accepts it only if the receiver has affirmed this leg, and only while the settlement
 * is pending (the revert then **rejects the whole settlement**) or after it was rejected (it then
 * releases the receiver's affirmation). Once the settlement has executed the chain refuses it
 * (`SettlementAlreadyExecuted`), and the receiver claims the leg instead. The other refusals
 * (`AlreadyFinalized`, `InvalidAffirmationStatusTransition`, `LegNotFound`, ...) are listed on
 * `AccountAssetState.receiverRevertAffirmationProof()` and in the README's "Revert refusals". The library can't check
 * the settlement's status, so a refused revert still builds a proof: if the transaction fails,
 * call `discardPendingState()`.
 *
 * Submit it with `PolymeshSigner.receiverRevert()`, or as the
 * `confidentialAssets.receiverRevertAffirmation` extrinsic with Polkadot.js (`proof.toHex()`).
 *
 * # Example
 * ```javascript
 * // Generate reversal proof
 * const proof = investorAccountState.receiverRevertAffirmationProof(
 *   investorKeys,
 *   accountPath,
 *   { settlementRef, legId },
 *   encryptedLeg,
 *   { assetId, amount },
 * );
 *
 * // Submit the revert
 * const result = await investor.receiverRevert(proof);
 * ```
 */
export class ReceiverRevertAffirmationProof {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Deserializes a value from its SCALE encoding, as produced by `toBytes()`.
     *
     * # Errors
     * * `DecodeFailed` if the bytes don't decode.
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): ReceiverRevertAffirmationProof;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if the string isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): ReceiverRevertAffirmationProof;
    /**
     * Gets the settlement leg this proof is for, `{ settlementRef, legId }`, in the form
     * the leg proof builders take as their `legRef`: `settlementRef` is `0x` + the
     * lowercase hex of the 32-byte settlement reference, and `legId` the leg's index in
     * the settlement. It is never `undefined`: a leg proof is always for a leg.
     *
     * # Errors
     * * `Internal` if the object can't be built, or if the proof's update is for no leg,
     *   which no leg proof's is.
     */
    legRef(): LegRef;
    /**
     * Gets the nullifier of the account state this proof spends: `0x` + the lowercase
     * hex of its SCALE encoding, the string `AccountAssetState.nullifier()` returned
     * before the proof was built. The chain's `AccountStateUpdated` event carries it.
     */
    nullifier(): string;
    /**
     * Gets the block number of the account curve tree root the proof was built against.
     */
    rootBlock(): number;
    /**
     * Serializes the value to its SCALE encoding.
     *
     * # Returns
     * A `Uint8Array` containing the SCALE-encoded value.
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
    /**
     * Gets the kind of account state update this proof makes, as the indexer's
     * `ConfidentialAccountStateUpdateKind` names it, the `kind` that
     * `AccountAssetState.applyObservedTransition` takes.
     *
     * # Errors
     * * `Internal` if the proof's update is not a transition, which no proof type with
     *   this method makes.
     */
    updateKind(): TransitionKind;
    /**
     * Gets the commitment of the account state this proof creates: the leaf the chain
     * inserts if the transaction succeeds, as `0x` + the lowercase hex of its SCALE
     * encoding. It is the string `AccountAssetState.pendingCommitment()` returns after
     * the proof was built.
     */
    updatedCommitment(): string;
}

/**
 * Zero-knowledge proof that the sender affirms a settlement leg.
 *
 * This proof is generated by the sender to affirm their participation in a settlement leg,
 * proving they have sufficient balance without revealing the actual amount or balance.
 * The proof is submitted on-chain via the `senderAffirmation` transaction.
 *
 * # Example
 * ```javascript
 * // Generate sender affirmation proof
 * const proof = issuerAccountState.senderAffirmationProof(
 *   issuerKeys,
 *   accountPath,
 *   { settlementRef, legId },
 *   encryptedLeg,
 *   { assetId, amount },
 * );
 *
 * // Submit the affirmation
 * const result = await issuer.senderAffirmation(proof);
 * ```
 */
export class SenderAffirmationProof {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Deserializes a value from its SCALE encoding, as produced by `toBytes()`.
     *
     * # Errors
     * * `DecodeFailed` if the bytes don't decode.
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): SenderAffirmationProof;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if the string isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): SenderAffirmationProof;
    /**
     * Gets the settlement leg this proof is for, `{ settlementRef, legId }`, in the form
     * the leg proof builders take as their `legRef`: `settlementRef` is `0x` + the
     * lowercase hex of the 32-byte settlement reference, and `legId` the leg's index in
     * the settlement. It is never `undefined`: a leg proof is always for a leg.
     *
     * # Errors
     * * `Internal` if the object can't be built, or if the proof's update is for no leg,
     *   which no leg proof's is.
     */
    legRef(): LegRef;
    /**
     * Gets the nullifier of the account state this proof spends: `0x` + the lowercase
     * hex of its SCALE encoding, the string `AccountAssetState.nullifier()` returned
     * before the proof was built. The chain's `AccountStateUpdated` event carries it.
     */
    nullifier(): string;
    /**
     * Gets the block number of the account curve tree root the proof was built against.
     */
    rootBlock(): number;
    /**
     * Serializes the value to its SCALE encoding.
     *
     * # Returns
     * A `Uint8Array` containing the SCALE-encoded value.
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
    /**
     * Gets the kind of account state update this proof makes, as the indexer's
     * `ConfidentialAccountStateUpdateKind` names it, the `kind` that
     * `AccountAssetState.applyObservedTransition` takes.
     *
     * # Errors
     * * `Internal` if the proof's update is not a transition, which no proof type with
     *   this method makes.
     */
    updateKind(): TransitionKind;
    /**
     * Gets the commitment of the account state this proof creates: the leaf the chain
     * inserts if the transaction succeeds, as `0x` + the lowercase hex of its SCALE
     * encoding. It is the string `AccountAssetState.pendingCommitment()` returns after
     * the proof was built.
     */
    updatedCommitment(): string;
}

/**
 * Zero-knowledge proof for updating the sender's counter after leg affirmation.
 *
 * After the sender has affirmed a settlement leg, they may need to update their counter
 * if there are changes to the settlement. This proof allows updating the counter without
 * revealing sensitive information. Submitted via the `senderCounterUpdate` transaction.
 *
 * # Example
 * ```javascript
 * // Generate counter update proof
 * const proof = issuerAccountState.senderCounterUpdateProof(
 *   issuerKeys,
 *   accountPath,
 *   { settlementRef, legId },
 *   encryptedLeg,
 *   { assetId, amount },
 * );
 *
 * // Submit the counter update
 * const result = await issuer.senderCounterUpdate(proof);
 * ```
 */
export class SenderCounterUpdateProof {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Deserializes a value from its SCALE encoding, as produced by `toBytes()`.
     *
     * # Errors
     * * `DecodeFailed` if the bytes don't decode.
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): SenderCounterUpdateProof;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if the string isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): SenderCounterUpdateProof;
    /**
     * Gets the settlement leg this proof is for, `{ settlementRef, legId }`, in the form
     * the leg proof builders take as their `legRef`: `settlementRef` is `0x` + the
     * lowercase hex of the 32-byte settlement reference, and `legId` the leg's index in
     * the settlement. It is never `undefined`: a leg proof is always for a leg.
     *
     * # Errors
     * * `Internal` if the object can't be built, or if the proof's update is for no leg,
     *   which no leg proof's is.
     */
    legRef(): LegRef;
    /**
     * Gets the nullifier of the account state this proof spends: `0x` + the lowercase
     * hex of its SCALE encoding, the string `AccountAssetState.nullifier()` returned
     * before the proof was built. The chain's `AccountStateUpdated` event carries it.
     */
    nullifier(): string;
    /**
     * Gets the block number of the account curve tree root the proof was built against.
     */
    rootBlock(): number;
    /**
     * Serializes the value to its SCALE encoding.
     *
     * # Returns
     * A `Uint8Array` containing the SCALE-encoded value.
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
    /**
     * Gets the kind of account state update this proof makes, as the indexer's
     * `ConfidentialAccountStateUpdateKind` names it, the `kind` that
     * `AccountAssetState.applyObservedTransition` takes.
     *
     * # Errors
     * * `Internal` if the proof's update is not a transition, which no proof type with
     *   this method makes.
     */
    updateKind(): TransitionKind;
    /**
     * Gets the commitment of the account state this proof creates: the leaf the chain
     * inserts if the transaction succeeds, as `0x` + the lowercase hex of its SCALE
     * encoding. It is the string `AccountAssetState.pendingCommitment()` returns after
     * the proof was built.
     */
    updatedCommitment(): string;
}

/**
 * Zero-knowledge proof for reversing a sender's affirmation of a settlement leg.
 *
 * A sender that has affirmed a leg generates this proof to revert the affirmation. It takes
 * back the leg amount that the affirmation took from the sender's balance, and takes away the
 * pending transaction counter that the affirmation added.
 *
 * The chain accepts it only if the sender has affirmed this leg, and only while the settlement
 * is pending (the revert then **rejects the whole settlement**) or after it was rejected (it then
 * takes the amount back). Once the settlement has executed the chain refuses it
 * (`SettlementAlreadyExecuted`), and the sender updates its counter with
 * `senderCounterUpdateProof()` instead. The other refusals (`AlreadyFinalized`,
 * `InvalidAffirmationStatusTransition`, `LegNotFound`, ...) are listed on
 * `AccountAssetState.senderRevertAffirmationProof()` and in the README's "Revert refusals". The library can't check the settlement's status, so a
 * refused revert still builds a proof: if the transaction fails, call `discardPendingState()`.
 *
 * Submit it with `PolymeshSigner.senderRevert()`.
 *
 * # Example
 * ```javascript
 * // Generate reversal proof
 * const proof = issuerAccountState.senderRevertAffirmationProof(
 *   issuerKeys,
 *   accountPath,
 *   { settlementRef, legId },
 *   encryptedLeg,
 *   { assetId, amount },
 * );
 *
 * // Submit the reversal
 * const result = await issuer.senderRevert(proof);
 * ```
 */
export class SenderRevertAffirmationProof {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Deserializes a value from its SCALE encoding, as produced by `toBytes()`.
     *
     * # Errors
     * * `DecodeFailed` if the bytes don't decode.
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): SenderRevertAffirmationProof;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if the string isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): SenderRevertAffirmationProof;
    /**
     * Gets the settlement leg this proof is for, `{ settlementRef, legId }`, in the form
     * the leg proof builders take as their `legRef`: `settlementRef` is `0x` + the
     * lowercase hex of the 32-byte settlement reference, and `legId` the leg's index in
     * the settlement. It is never `undefined`: a leg proof is always for a leg.
     *
     * # Errors
     * * `Internal` if the object can't be built, or if the proof's update is for no leg,
     *   which no leg proof's is.
     */
    legRef(): LegRef;
    /**
     * Gets the nullifier of the account state this proof spends: `0x` + the lowercase
     * hex of its SCALE encoding, the string `AccountAssetState.nullifier()` returned
     * before the proof was built. The chain's `AccountStateUpdated` event carries it.
     */
    nullifier(): string;
    /**
     * Gets the block number of the account curve tree root the proof was built against.
     */
    rootBlock(): number;
    /**
     * Serializes the value to its SCALE encoding.
     *
     * # Returns
     * A `Uint8Array` containing the SCALE-encoded value.
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
    /**
     * Gets the kind of account state update this proof makes, as the indexer's
     * `ConfidentialAccountStateUpdateKind` names it, the `kind` that
     * `AccountAssetState.applyObservedTransition` takes.
     *
     * # Errors
     * * `Internal` if the proof's update is not a transition, which no proof type with
     *   this method makes.
     */
    updateKind(): TransitionKind;
    /**
     * Gets the commitment of the account state this proof creates: the leaf the chain
     * inserts if the transaction succeeds, as `0x` + the lowercase hex of its SCALE
     * encoding. It is the string `AccountAssetState.pendingCommitment()` returns after
     * the proof was built.
     */
    updatedCommitment(): string;
}

/**
 * Builds a confidential settlement transaction with multiple legs.
 *
 * A settlement transfers confidential assets between accounts while maintaining privacy
 * through zero-knowledge proofs. This builder collects all the legs (individual transfers)
 * and asset paths needed to create the settlement proof.
 *
 * # Example
 * ```javascript
 * // Create a settlement builder
 * const builder = new SettlementBuilder("Transfer memo", blockNumber, assetTreeRoot);
 *
 * // Add asset paths (only once per asset)
 * builder.addAssetPath(assetId, assetPath);
 *
 * // Add transfer legs
 * const leg = new LegBuilder(senderKeys, receiverKeys, assetState, 1000n);
 * builder.addLeg(leg);
 *
 * // Build the proof
 * const proof = builder.build();
 * const result = await signer.createSettlement(proof);
 * ```
 */
export class SettlementBuilder {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Adds the curve tree path for an asset in the asset curve tree.
     *
     * This path is required for each unique asset used in the settlement legs.
     * If multiple legs use the same asset, only add the path once.
     *
     * # Arguments
     * * `assetId` - The numeric identifier of the asset.
     * * `path` - The asset's curve tree path in the asset curve tree.
     *
     * # Errors
     * * Throws `DecodeFailed` if the path cannot be decoded.
     * * Throws `InvalidInput` if the path has already been added for this asset, or `assetId`
     *   isn't an integer from 0 to 2^32 - 1.
     *
     * # Example
     * ```javascript
     * const assetPath = await assetCurveTree.getLeafPathAndRoot(assetState.leafIndex(), blockNumber);
     * builder.addAssetPath(assetId, assetPath.path());
     * ```
     */
    addAssetPath(assetId: number, path: AssetLeafPath): void;
    /**
     * Adds a transfer leg to the settlement.
     *
     * Multiple legs can be added to create a multi-leg settlement where multiple
     * transfers happen atomically.
     *
     * # Arguments
     * * `leg` - A `LegBuilder` containing the transfer details.
     *
     * # Example
     * ```javascript
     * const leg = new LegBuilder(senderKeys, receiverKeys, assetState, 1000n);
     * builder.addLeg(leg);
     * ```
     */
    addLeg(leg: LegBuilder): void;
    /**
     * Builds the final settlement proof from all added legs and paths.
     *
     * Generates the zero-knowledge proof that can be submitted to the blockchain to create the
     * settlement. The builder is not consumed: after a failed build (for example a missing
     * asset path) add what is missing and call `build` again. Each call encrypts the legs with
     * fresh randomness, so two successful calls give two different proofs.
     *
     * # Arguments
     * * `submitter` - Optional account ID of the signer that submits the proof inside an
     *   `InstantSettlementProof`, as 32 bytes (hex string or `Uint8Array`, e.g.
     *   `PolymeshSigner.accountIdBytes()`). Omit it for a standalone transaction.
     *
     * # Returns
     * A `SettlementProof` ready to be submitted on-chain.
     *
     * # Errors
     * * `ProofFailed` if proof generation fails (e.g., missing asset paths).
     *
     * # Example
     * ```javascript
     * const proof = builder.build();
     * const result = await signer.createSettlement(proof);
     * ```
     */
    build(submitter?: BytesLike | null): SettlementProof;
    /**
     * Creates a new settlement builder.
     *
     * # Arguments
     * * `memo` - The memo/description for this settlement. Accepts:
     *   - A string, stored as its UTF-8 bytes. A string is never hex-decoded: `"0x12"` is the four
     *     bytes `30 78 31 32`.
     *   - A `Uint8Array`, stored as is.
     * * `blockNumber` - The block number at which the asset tree root was captured (as a number).
     * * `root` - The asset tree root at the specified block number.
     *
     * # Returns
     * A new `SettlementBuilder` instance.
     *
     * # Errors
     * * Throws `InvalidInput` if the memo isn't a string or a `Uint8Array`, or `blockNumber`
     *   isn't an integer from 0 to 2^32 - 1.
     *
     * # Example
     * ```javascript
     * const assetPath = await assetCurveTree.getLeafPathAndRoot(assetState.leafIndex());
     * const builder = new SettlementBuilder("My settlement", assetPath.rootBlock(), assetPath.root());
     * ```
     */
    constructor(memo: TextOrBytes, blockNumber: number, root: AssetTreeRoot);
}

/**
 * Represents a decrypted settlement leg with visible transfer details.
 *
 * This type contains the plaintext information about a transfer after successful decryption.
 * The fields are readonly properties in JavaScript.
 *
 * # Properties
 * * `role` - The caller's role in the leg: `Sender`, `Receiver`, `Mediator` or `Auditor`
 * * `roleIndex` - The caller's key index for a `Mediator` or `Auditor` role (number), otherwise
 *   `undefined`
 * * `sender` - The sender's encryption public key (`EncryptionPublicKey`), or `undefined` when the
 *   leg hides it from the receiver decrypting it
 * * `receiver` - The receiver's encryption public key (`EncryptionPublicKey`), or `undefined` when
 *   the leg hides it from the sender decrypting it
 * * `assetId` - The asset identifier (number)
 * * `amount` - The transfer amount (`bigint`)
 *
 * # Example
 * ```javascript
 * const leg = encryptedLeg.tryDecrypt(accountKeys);
 * if (leg) {
 *     console.log('Decrypted leg details:');
 *     console.log('Role:', leg.role);
 *     console.log('Sender:', leg.sender?.toHex());
 *     console.log('Receiver:', leg.receiver?.toHex());
 *     console.log('Asset ID:', leg.assetId);
 *     console.log('Amount:', leg.amount);
 * }
 *
 * // As a mediator, `roleIndex` is the index the chain records the affirmation under.
 * const mediated = encryptedLeg.tryDecryptAsMediatorOrAuditor(encKeys, { affirmationKey: accountPublicKey });
 * if (mediated?.role === 'Mediator') {
 *     const status = await api.query.confidentialAssets.legAffirmationStatus(
 *         settlementRef, legId, { Mediator: mediated.roleIndex });
 * }
 * ```
 */
export class SettlementLeg {
    private constructor();
    /**
     ** Return copy of self without private attributes.
     */
    toJSON(): Object;
    /**
     * Return stringified version of self.
     */
    toString(): string;
    free(): void;
    [Symbol.dispose](): void;
    readonly amount: bigint;
    readonly assetId: number;
    readonly receiver: EncryptionPublicKey | undefined;
    /**
     * The caller's key index for this leg when `role` is `Mediator` or `Auditor`, otherwise
     * `undefined`.
     *
     * For a mediator this is the index the chain records the mediator's affirmation under
     * (`legAffirmationStatus(settlementRef, legId, Mediator(roleIndex))`), and the index
     * `mediatorAffirmationProof` affirms with. It is the mediator's position in the leg's own
     * mediator list, fixed when the settlement is created, so it does not change if the asset's
     * mediators are updated later. For an auditor it is the index of the encryption key the
     * leg was decrypted with.
     */
    readonly roleIndex: number | undefined;
    readonly sender: EncryptionPublicKey | undefined;
    /**
     * The caller's role in the leg: `Sender`, `Receiver`, `Mediator` or `Auditor`.
     */
    readonly role: LegRole;
}

/**
 * Represents an encrypted settlement leg retrieved from the blockchain.
 *
 * Settlement legs are encrypted so that only the sender, receiver, mediators,
 * and auditors can decrypt the transfer details. This type provides methods
 * to decrypt the leg if you have the appropriate keys.
 *
 * # Example
 * ```javascript
 * // Retrieve encrypted legs from chain
 * const encryptedLegs = await client.getSettlementLegs(settlementRef);
 * const encryptedLeg = encryptedLegs.getLeg(0);
 *
 * // Try to decrypt as account holder
 * const decrypted = encryptedLeg.tryDecrypt(accountKeys);
 * if (decrypted) {
 *     console.log('Sender:', decrypted.sender);
 *     console.log('Amount:', decrypted.amount);
 * }
 * ```
 */
export class SettlementLegEncrypted {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Deserializes an encrypted leg from its bare (unprefixed) hexadecimal form.
     *
     * Expects the bare payload bytes without a SCALE length prefix — the format
     * produced by polkadot-js `Bytes.toHex()` and stored by indexers (e.g.
     * SubQuery). If your hex came from this class's `toHex()` (or is the full
     * SCALE encoding with its length prefix), use `fromHex()` instead.
     *
     * The payload is validated, so an invalid leg fails here rather than
     * silently returning `null` from a later `tryDecrypt()`.
     *
     * # Arguments
     * * `hex` - A bare payload hex string (with or without "0x" prefix).
     *
     * # Returns
     * The deserialized `SettlementLegEncrypted`.
     *
     * # Errors
     * * Throws `InvalidInput` if the hex string is invalid, and `DecodeFailed` (or
     *   `TrailingBytes`) if the payload is not exactly one valid encrypted leg.
     *
     * # Example
     * ```javascript
     * // Hex as stored by an indexer (no SCALE length prefix)
     * const encryptedLeg = SettlementLegEncrypted.fromBareHex(indexerRow.encryptedData);
     * ```
     */
    static fromBareHex(hex: string): SettlementLegEncrypted;
    /**
     * Deserializes a value from its SCALE encoding, as produced by `toBytes()`.
     *
     * # Errors
     * * `DecodeFailed` if the bytes don't decode.
     * * `TrailingBytes` if data follows the encoded value.
     *
     * This expects the SCALE encoding (compact length prefix + payload bytes): the format `toBytes()`/`toHex()` produce and the chain storage value's SCALE encoding. If your hex is the bare payload without the length prefix (e.g. from polkadot-js `Bytes.toHex()` or an indexer such as SubQuery), use `fromBareHex()` instead.
     */
    static fromBytes(bytes: Uint8Array): SettlementLegEncrypted;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if the string isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     *
     * This expects the SCALE encoding (compact length prefix + payload bytes): the format `toBytes()`/`toHex()` produce and the chain storage value's SCALE encoding. If your hex is the bare payload without the length prefix (e.g. from polkadot-js `Bytes.toHex()` or an indexer such as SubQuery), use `fromBareHex()` instead.
     */
    static fromHex(hex: string): SettlementLegEncrypted;
    /**
     * Returns whether `keys` are the sender or the receiver of this leg, without decrypting the
     * leg's amount or asset ID.
     *
     * The check decrypts only the leg's sender and receiver keys with the account's encryption
     * secret key, which costs the same whatever the amount. `tryDecrypt` also decrypts the
     * amount, a discrete-log search that grows with the amount. A host scanning open legs
     * (rebuilding settlement records during account state recovery) calls this first, and
     * `tryDecrypt` only for the legs it is a party to.
     *
     * # Arguments
     * * `keys` - The account keys to check.
     *
     * # Returns
     * `"Sender"` or `"Receiver"`, the same strings as `SettlementLeg.role`, or `undefined` when
     * the account is neither. A mediator or auditor of the leg is neither (see
     * `mediatorIndex` and `tryDecryptAsMediatorOrAuditor`).
     *
     * If the account is also the leg's sender, for example in a self-transfer or as a mediator
     * who is also the sender, it returns `"Sender"`: DART checks the sender first. On a
     * self-transfer, don't conclude from `"Sender"` alone that no receiver action is owed.
     *
     * # Errors
     * * `DecodeFailed` if the leg's payload is not a valid encrypted leg, unlike `tryDecrypt`,
     *   which returns `undefined`. Catch errors per leg when scanning indexer legs, so one
     *   malformed leg doesn't stop the scan.
     * * `Internal` for any other failure, which valid account keys can't cause.
     *
     * # Example
     * ```javascript
     * const role = encryptedLeg.identifyRole(accountKeys);
     * if (role !== undefined) {
     *     const leg = encryptedLeg.tryDecrypt(accountKeys); // role === leg.role
     * }
     * ```
     */
    identifyRole(keys: AccountKeys): "Sender" | "Receiver" | undefined;
    /**
     * Returns the mediator index of `affirmation_key` in this leg, without decrypting the leg.
     *
     * Each mediator entry of the leg is checked with `encryption_key` for an encryption of
     * `affirmation_key`. This works for any account, including a sender or receiver that also
     * mediates the leg, for which `tryDecrypt` reports only the participant role.
     *
     * # Arguments
     * * `encryptionKey` - The encryption key pair of the account.
     * * `affirmationKey` - The account public key of the account.
     *
     * # Returns
     * The index the chain records the mediator's affirmation under
     * (`legAffirmationStatus(settlementRef, legId, Mediator(index))`), or `undefined` when the
     * account is not a mediator of the leg.
     *
     * # Errors
     * * Throws `DecodeFailed` if the leg or `affirmation_key` cannot be decoded.
     *
     * # Example
     * ```javascript
     * const index = encryptedLeg.mediatorIndex(
     *     accountKeys.encryptionKeyPair(), accountKeys.publicKeys().accountPublicKey());
     * if (index !== undefined) {
     *     const status = await api.query.confidentialAssets.legAffirmationStatus(
     *         settlementRef, legId, { Mediator: index });
     * }
     * ```
     */
    mediatorIndex(encryptionKey: EncryptionKeyPair, affirmationKey: AccountPublicKey): number | undefined;
    /**
     * Serializes the value to its SCALE encoding.
     *
     * # Returns
     * A `Uint8Array` containing the SCALE-encoded value.
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
    /**
     * Attempts to decrypt the leg using account keys.
     *
     * This method tries to decrypt the leg if you are the sender or receiver of the transfer.
     *
     * # Arguments
     * * `accountKeys` - The account keys to use for decryption.
     *
     * # Returns
     * * `Some(SettlementLeg)` if decryption succeeded (you are the sender or receiver).
     * * `None` if you are not the sender or receiver of this leg.
     *
     * # Errors
     * * Throws a `DecryptFailed` error if the leg is malformed or fails to decrypt for your role.
     *
     * # Example
     * ```javascript
     * const decrypted = encryptedLeg.tryDecrypt(accountKeys);
     * if (decrypted) {
     *     console.log('Sender:', decrypted.sender);
     *     console.log('Receiver:', decrypted.receiver);
     *     console.log('Amount:', decrypted.amount);
     * } else {
     *     console.log('Not involved in this leg');
     * }
     * ```
     */
    tryDecrypt(accountKeys: AccountKeys): SettlementLeg | undefined;
    /**
     * Attempts to decrypt the leg as a mediator or auditor.
     *
     * Mediators and auditors decrypt the legs of the assets they hold an encryption key of, to
     * verify and approve transfers.
     *
     * # Arguments
     * * `keys` - The encryption key pair of the mediator or auditor.
     * * `options` - Optional `DecryptOptions` object. `null` or `undefined`, for the object or
     *   any field, means the option is absent. Other properties are ignored.
     *   - `affirmationKey` - The mediator's account (affirmation) public key, as an
     *     `AccountPublicKeyLike` (any form `new AccountPublicKey()` accepts). With it a leg the
     *     account mediates reports the `Mediator` role and the mediator's index; without it a
     *     decrypted leg reports `Auditor`.
     *   - `maxAssetId` - The largest asset ID to accept: a `number`, an integer from 0 to
     *     2^32 - 1. It is a validity bound, not a speed-up: it checks the leg's asset ID, but
     *     it does not shorten decryption of a leg `keys` can't decrypt, which is searched over
     *     every asset ID to tell `AssetMismatch` from not a party.
     *   - `maxAmount` - The largest amount to accept, as a `BalanceLike`. It bounds the amount
     *     search, whose time grows with the bound: pass the asset's total supply.
     *
     * # Returns
     * * The decrypted `SettlementLeg`.
     * * `undefined` if `keys` can't decrypt the leg (not a party).
     *
     * # Errors
     * * `InvalidInput` if `options` is not a plain object (such as the positional arguments of
     *   v0.1), a property getter throws, `maxAssetId` is not an integer `number` from 0 to
     *   2^32 - 1 (a string, a boolean or a `bigint` is not coerced), `maxAmount` is not a valid
     *   balance, or `affirmationKey` is not an account public key form, such as an
     *   `AccountPublicKeys` or an `EncryptionPublicKey`. The message names the option.
     * * `DecodeFailed` if `affirmationKey` is not a valid key, or the leg is malformed.
     * * `AssetMismatch` if `keys` decrypts the leg but its asset ID is over `maxAssetId`.
     * * `AmountMismatch` if `keys` decrypts the leg but its amount is over `maxAmount`. One
     *   exception: on a leg whose asset ID is public (built with a revealed asset ID; this
     *   library never builds one), only the amount shows whether `keys` decrypts the leg, so a
     *   leg over `maxAmount` returns `undefined`.
     * * `DecryptFailed` if, without `maxAmount`, the amount of a leg `keys` decrypts is not a
     *   leg amount, which a leg accepted by the chain can't cause.
     *
     * # Example
     * ```javascript
     * const decrypted = encryptedLeg.tryDecryptAsMediatorOrAuditor(accountKeys.encryptionKeyPair(), {
     *     affirmationKey: accountKeys.publicKeys().accountPublicKey(),
     *     maxAmount: totalSupply,
     * });
     * if (decrypted) {
     *     console.log('Role:', decrypted.role, 'amount:', decrypted.amount);
     * }
     * ```
     */
    tryDecryptAsMediatorOrAuditor(keys: EncryptionKeyPair, options?: DecryptOptions | null): SettlementLeg | undefined;
}

/**
 * A collection of decrypted (or partially decrypted) settlement legs.
 *
 * This type represents the result of attempting to decrypt multiple legs. Each leg
 * may be `Some` (successfully decrypted) or `None` (not decrypted, either because
 * you don't have the right keys or you're not involved in that leg).
 *
 * # Example
 * ```javascript
 * const decryptedLegs = encryptedLegs.tryDecrypt(accountKeys);
 * for (let i = 0; i < decryptedLegs.legCount(); i++) {
 *     const leg = decryptedLegs.getLeg(i);
 *     if (leg) {
 *         console.log(`Leg ${i}:`);
 *         console.log('  Sender:', leg.sender.toHex());
 *         console.log('  Receiver:', leg.receiver.toHex());
 *         console.log('  Amount:', leg.amount);
 *     } else {
 *         console.log(`Leg ${i}: Could not decrypt (not involved)`);
 *     }
 * }
 * ```
 */
export class SettlementLegs {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Gets a decrypted leg by its index.
     *
     * # Arguments
     * * `index` - The zero-based index of the leg to retrieve.
     *
     * # Returns
     * * `Some(SettlementLeg)` if the index is valid and the leg was successfully decrypted.
     * * `None` if the index is out of bounds or the leg could not be decrypted.
     *
     * # Errors
     * * Throws an `InvalidInput` error if `index` isn't a `number` that is an integer from 0 to
     *   2^32 - 1. Nothing is coerced: `"0"` and `-1` are rejected.
     *
     * # Example
     * ```javascript
     * const leg = decryptedLegs.getLeg(0);
     * if (leg) {
     *     console.log('Decrypted leg amount:', leg.amount);
     * } else {
     *     console.log('Leg not decrypted or index invalid');
     * }
     * ```
     */
    getLeg(index: number): SettlementLeg | undefined;
    /**
     * Gets the total number of legs (both decrypted and not decrypted).
     *
     * # Returns
     * The count of legs as a number.
     *
     * # Example
     * ```javascript
     * console.log('Total legs:', decryptedLegs.legCount());
     * ```
     */
    legCount(): number;
}

/**
 * A collection of encrypted settlement legs.
 *
 * This type represents multiple encrypted transfer legs, typically retrieved from
 * a settlement on-chain or extracted from a settlement proof. Each leg can be
 * independently decrypted if you have the appropriate keys.
 *
 * # Example
 * ```javascript
 * const encryptedLegs = await client.getSettlementLegs(settlementRef);
 * console.log('Settlement has', encryptedLegs.legCount(), 'legs');
 *
 * // Try to decrypt all legs
 * const decryptedLegs = encryptedLegs.tryDecrypt(accountKeys);
 * for (let i = 0; i < decryptedLegs.legCount(); i++) {
 *     const leg = decryptedLegs.getLeg(i);
 *     if (leg) {
 *         console.log(`Leg ${i}: ${leg.amount} units`);
 *     }
 * }
 * ```
 */
export class SettlementLegsEncrypted {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Deserializes a value from its SCALE encoding, as produced by `toBytes()`.
     *
     * # Errors
     * * `DecodeFailed` if the bytes don't decode.
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): SettlementLegsEncrypted;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if the string isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): SettlementLegsEncrypted;
    /**
     * Gets an encrypted leg by its index.
     *
     * # Arguments
     * * `index` - The zero-based index of the leg to retrieve.
     *
     * # Returns
     * * `Some(SettlementLegEncrypted)` if the index is valid.
     * * `None` if the index is out of bounds.
     *
     * # Errors
     * * Throws an `InvalidInput` error if `index` isn't a `number` that is an integer from 0 to
     *   2^32 - 1. Nothing is coerced: `"0"` and `-1` are rejected.
     *
     * # Example
     * ```javascript
     * const leg = encryptedLegs.getLeg(0);
     * if (leg) {
     *     const decrypted = leg.tryDecrypt(accountKeys);
     * }
     * ```
     */
    getLeg(index: number): SettlementLegEncrypted | undefined;
    /**
     * Gets the number of encrypted legs.
     *
     * # Returns
     * The count of legs as a number.
     *
     * # Example
     * ```javascript
     * console.log('Number of legs:', encryptedLegs.legCount());
     * ```
     */
    legCount(): number;
    /**
     * Serializes the value to its SCALE encoding.
     *
     * # Returns
     * A `Uint8Array` containing the SCALE-encoded value.
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
    /**
     * Attempts to decrypt all legs using account keys.
     *
     * This method tries to decrypt each leg. Successfully decrypted legs (where you are
     * the sender or receiver) will be `Some`, while legs you're not involved in will be `None`.
     *
     * # Arguments
     * * `accountKeys` - The account keys to use for decryption.
     *
     * # Returns
     * A `SettlementLegs` object where each leg is either decrypted (`Some`) or not (`None`).
     *
     * # Errors
     * * Throws a `DecryptFailed` error naming the first leg that is malformed or fails to
     *   decrypt for your role.
     *
     * # Example
     * ```javascript
     * const decryptedLegs = encryptedLegs.tryDecrypt(accountKeys);
     * for (let i = 0; i < decryptedLegs.legCount(); i++) {
     *     const leg = decryptedLegs.getLeg(i);
     *     if (leg) {
     *         console.log(`Leg ${i}: Received ${leg.amount} units`);
     *     }
     * }
     * ```
     */
    tryDecrypt(accountKeys: AccountKeys): SettlementLegs;
    /**
     * Attempts to decrypt all legs as a mediator or auditor.
     *
     * Each leg is decrypted as `SettlementLegEncrypted.tryDecryptAsMediatorOrAuditor` decrypts
     * it, with the same `options`. The bounds apply to every leg, whatever its asset: for legs
     * of several assets, pass bounds that hold for all of them (such as the largest total
     * supply among those assets), leave `maxAmount` out, or decrypt per leg with `getLeg`.
     *
     * # Arguments
     * * `keys` - The encryption key pair of the mediator or auditor.
     * * `options` - Optional `DecryptOptions`: `{ affirmationKey?, maxAssetId?, maxAmount? }`, as
     *   for `SettlementLegEncrypted.tryDecryptAsMediatorOrAuditor`.
     *
     * # Returns
     * A `SettlementLegs` holding each decrypted leg, and `undefined` for each leg `keys` can't
     * decrypt (not a party).
     *
     * # Errors
     * The errors of `SettlementLegEncrypted.tryDecryptAsMediatorOrAuditor`. An error on any leg,
     * such as `AmountMismatch` for a leg over `maxAmount`, throws for the whole call, with that
     * leg's code and the message prefixed `Leg {index}: `. Errors are never turned into
     * `undefined`. To keep the other legs when one fails, decrypt them one by one with
     * `getLeg(index).tryDecryptAsMediatorOrAuditor(keys, options)`.
     *
     * # Example
     * ```javascript
     * const decryptedLegs = encryptedLegs.tryDecryptAsMediatorOrAuditor(
     *     accountKeys.encryptionKeyPair(),
     *     // `maxAmount` bounds every leg: the largest total supply among the legs' assets.
     *     { affirmationKey: accountKeys.publicKeys().accountPublicKey(), maxAmount: largestSupply });
     * for (let i = 0; i < decryptedLegs.legCount(); i++) {
     *     const leg = decryptedLegs.getLeg(i);
     *     if (leg?.role === 'Mediator') console.log(`Leg ${i}: mediator ${leg.roleIndex}`);
     * }
     * ```
     */
    tryDecryptAsMediatorOrAuditor(keys: EncryptionKeyPair, options?: DecryptOptions | null): SettlementLegs;
}

/**
 * A zero-knowledge proof for creating a confidential settlement on-chain.
 *
 * This proof demonstrates that a settlement is valid (senders have sufficient balances,
 * all transfers are properly encrypted) without revealing any confidential information.
 * The proof is generated by `SettlementBuilder.build()` and submitted via
 * `PolymeshSigner.createSettlement()`.
 *
 * # Example
 * ```javascript
 * const proof = settlementBuilder.build();
 * const result = await signer.createSettlement(proof);
 * console.log('Settlement created:', result.settlementId());
 * ```
 */
export class SettlementProof {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Extracts the encrypted legs from the settlement proof.
     *
     * The encrypted legs contain the transfer details that can only be decrypted
     * by the involved parties (sender, receiver, mediators, auditors).
     *
     * # Returns
     * A `SettlementLegsEncrypted` object containing all encrypted legs.
     *
     * # Example
     * ```javascript
     * const encryptedLegs = proof.encryptedLegs();
     * const decryptedLegs = encryptedLegs.tryDecrypt(accountKeys);
     * ```
     */
    encryptedLegs(): SettlementLegsEncrypted;
    /**
     * Deserializes a value from its SCALE encoding, as produced by `toBytes()`.
     *
     * # Errors
     * * `DecodeFailed` if the bytes don't decode.
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): SettlementProof;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if the string isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): SettlementProof;
    /**
     * Gets the number of legs in this settlement.
     *
     * # Returns
     * The count of transfer legs as a number.
     *
     * # Example
     * ```javascript
     * console.log('Settlement has', proof.legCount(), 'legs');
     * ```
     */
    legCount(): number;
    /**
     * Gets the settlement memo/description.
     *
     * # Returns
     * The memo's bytes, as a `Uint8Array`.
     *
     * # Example
     * ```javascript
     * const memo = proof.memo();
     * console.log('Settlement memo:', memo);
     * ```
     */
    memo(): Uint8Array;
    /**
     * Gets the settlement memo as text.
     *
     * # Returns
     * The memo as a string if its bytes are valid UTF-8, or `undefined` otherwise.
     *
     * # Example
     * ```javascript
     * const memo = proof.memoText() ?? '(binary memo)';
     * ```
     */
    memoText(): string | undefined;
    /**
     * Gets the block number of the asset curve tree root the proof was built against: the
     * block of the asset leaf paths given to `SettlementBuilder`. Account proofs name the same
     * value `rootBlock()`.
     *
     * # Example
     * ```javascript
     * console.log('Proof uses the asset tree at block:', proof.rootBlock());
     * ```
     */
    rootBlock(): number;
    /**
     * Gets the settlement reference, as a "0x"-prefixed hex string.
     *
     * Instant affirmations are generated before the settlement is on-chain, so they take the
     * reference from here.
     */
    settlementRef(): any;
    /**
     * Serializes the value to its SCALE encoding.
     *
     * # Returns
     * A `Uint8Array` containing the SCALE-encoded value.
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
}

/**
 * Opens a DART key file (`docs/KEY_FILE_FORMAT.md`) with its password.
 *
 * Key files written by polkadot.js `jsonEncrypt` with the DART fields open as well.
 *
 * # Arguments
 * * `json` - The key file's JSON text.
 * * `password` - The password it was written with.
 *
 * # Returns
 * A `DecryptedKeyFile` holding the account keys, name and derivation path.
 *
 * # Errors
 * * "Invalid password or corrupted key file" if the password is wrong or the encrypted data was
 *   modified. The two can't be told apart.
 * * "Unsupported key file" if the file isn't a DART key file, or uses a version, encoding or
 *   scrypt parameters this library doesn't support.
 * * "Invalid key file: ..." if the file is malformed.
 * * "Key file public keys don't match its encrypted keys" if the clear-text public keys were
 *   changed.
 * * "Corrupted key file: ..." if the decrypted data isn't valid account keys, or its public keys
 *   don't match its secret keys.
 *
 * # Example
 * ```javascript
 * const file = decryptKeyFile(json, password);
 * const keys = file.accountKeys();
 * ```
 */
export function decryptKeyFile(json: string, password: string): DecryptedKeyFile;

/**
 * Encrypts an account's keys into a DART key file (`docs/KEY_FILE_FORMAT.md`), with a password.
 *
 * The keys are protected with scrypt (N = 2^17, r = 8, p = 1) and XSalsa20-Poly1305, the
 * encryption of polkadot.js keyring JSON files. Every call uses a fresh random salt and nonce.
 * It takes about a second and 128 MiB of memory.
 *
 * `name` and `derivationPath` are stored in clear and aren't authenticated: anyone can change
 * them without the password.
 *
 * # Arguments
 * * `keys` - The account keys to protect.
 * * `password` - A non-empty password. Its UTF-8 bytes are used as they are, without Unicode
 *   normalisation.
 * * `name` - A label for the account. May be empty.
 * * `derivationPath` - The path the keys were derived at, `m/44'/595'/{account}'/0/0`. Give it
 *   when the keys came from `MasterSeed.deriveAccountKeys(account)`; leave it out otherwise.
 *
 * # Returns
 * The key file, as JSON text.
 *
 * # Errors
 * * Throws an error if `password` is empty.
 * * Throws an error if `derivationPath` isn't `m/44'/595'/{account}'/0/0` with an account from 0
 *   to 2147483647.
 *
 * # Example
 * ```javascript
 * const keys = MasterSeed.fromMnemonic(mnemonic).deriveAccountKeys(0);
 * const json = encryptKeyFile(keys, password, "Treasury", "m/44'/595'/0'/0/0");
 * ```
 */
export function encryptKeyFile(keys: AccountKeys, password: string, name: string, derivationPath?: string | null): string;

/**
 * Generates a new random BIP-39 mnemonic from the English wordlist.
 *
 * # Arguments
 * * `words` - The number of words: 12, 15, 18, 21 or 24. Defaults to 24 when omitted
 *   (`undefined`).
 *
 * # Returns
 * The mnemonic, its words separated by single spaces.
 *
 * # Errors
 * * Throws an `InvalidInput` error if `words` isn't the number 12, 15, 18, 21 or 24
 *   (`Invalid words: expected 12, 15, 18, 21 or 24, not …`). Nothing is coerced: `null`,
 *   `false`, `"12"` and `12.5` are rejected.
 * * Throws an error if the system random number generator is unavailable.
 *
 * # Example
 * ```javascript
 * const mnemonic = generateMnemonic();
 * const masterSeed = MasterSeed.fromMnemonic(mnemonic);
 * ```
 */
export function generateMnemonic(words?: number): string;

/**
 * Initialize the WASM module: sets up the console logger and the panic hook for better
 * error messages in the browser console.
 *
 * It runs automatically when the module loads (`#[wasm_bindgen(start)]`) and is also
 * exported, so callers may call it again. It is idempotent: later calls do nothing.
 * Without this guard a second call re-registered the global logger, and `wasm_logger`
 * reported "attempted to set a logger after the logging system was already initialized"
 * with `console.error`.
 */
export function init(): void;

/**
 * Gets a nullifier's prefix, the 16-bit bucket used for privacy-preserving lookups: the first
 * two bytes of the nullifier's 32-byte SCALE encoding, read as a big-endian unsigned integer.
 * In hex, it is the first four digits after `0x` (`0x27f4…` has prefix `0x27f4`, 10228).
 *
 * Asking an indexer or RPC node for an exact nullifier tells its operator which updates are
 * yours. Fetching the whole bucket of updates with the nullifier's prefix (about 1/65536 of
 * them), mixed with decoy prefixes, and matching locally reveals less. The chain's nullifier
 * set uses the `Identity` hasher, so the same prefix also lists a bucket of its storage keys.
 *
 * # Arguments
 * * `nullifier` - A nullifier as `nullifier()` or `upcomingNullifiers()` returns it: 32 bytes of
 *   hex, with an optional `0x` or `0X` prefix and digits in either case.
 *
 * # Returns
 * The prefix, a `number` from 0 to 65535.
 *
 * # Errors
 * * Throws an `InvalidInput` error if `nullifier` isn't a string of hex. Nothing is coerced: a
 *   number, `bigint` or `Uint8Array` is rejected.
 * * Throws a `DecodeFailed` error if it is hex of a length other than 32 bytes.
 *
 * # Example
 * ```javascript
 * const prefix = nullifierPrefix(state.nullifier()); // 0 to 65535
 * ```
 */
export function nullifierPrefix(nullifier: string): number;

/**
 * Get the version of the polymesh-dart-wasm library
 */
export function version(): string;
