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
/** A chain account: its 32-byte account ID as `BytesLike`, or its SS58 address, with any network prefix. A string with a `0x`/`0X` prefix, or of 64 characters, is hex; any other string is an SS58 address. */
export type AccountIdLike = Uint8Array | string;
/** Text or bytes: a `Uint8Array`, or a string, which is UTF-8 text. */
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
/** Every error raised by the library's own code: an `Error` with `name` `"DartWasmError"` and a `code`. Errors raised by the wasm-bindgen glue are plain `Error`s or `TypeError`s without a `code`: argument-type and object-lifetime errors (an object of the wrong class, an object used after `free()` or `clear()`, or reentrant use of an object). Treat them as programming errors. */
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
    /** The largest asset ID to search for, an integer from 0 to 2^32 - 1, such as the largest asset ID on chain. It bounds the search for a hidden asset ID (a leg whose asset ID is public needs none). A bound below the leg's asset ID hides the leg, except from a mediator that passes `affirmationKey`, which throws `AssetMismatch`: for any other key the search can't tell it from a leg of another key, so it returns `undefined`. On `SettlementLegsEncrypted` it applies to every leg. */
    maxAssetId?: number | null;
    /** The largest amount to accept. It bounds the amount search, whose time grows with it: pass the asset's total supply. A leg the key decrypts with a larger amount throws `AmountMismatch`. On `SettlementLegsEncrypted` it applies to every leg, whatever its asset: for legs of several assets pass the largest total supply among them, or leave it out. */
    maxAmount?: BalanceLike | null;
}
/** One fee account state update observed on chain, for `FeeAccountState.applyObservedTransition`. It must be a plain object; other properties are ignored. */
export interface FeeObservedTransition {
    /** The update's kind. */
    kind: FeeTransitionKind;
    /** The amount the update moved: a top-up amount or a fee payment amount. */
    amount: BalanceLike;
    /** The leaf the update inserted: hex of the 32-byte commitment, as `commitment()` returns it. */
    newCommitment: string;
    /** That leaf's index. */
    leafIndex: bigint;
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
 * The kind of an observed fee account state update, as the chain's `FeeAccountStateUpdateAction` names it. `FeeAccountRegistration` isn't one: use `AccountKeys.deriveFeeAccountState`.
 *
 * - `FeeAccountTopup`: A top-up: the balance grows by the amount.
 * - `FeePayment`: A fee payment: the balance falls by the amount.
 */
export type FeeTransitionKind = 'FeeAccountTopup' | 'FeePayment';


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
     * The registration proof as a `BatchedAccountAssetRegistrationProof` holding this one proof:
     * the argument of the chain's `confidentialAssets.registerAccountAssets` extrinsic, for
     * submitting with Polkadot.js (`toHex()`).
     *
     * # Example
     * ```javascript
     * const batchedProof = registration.batchedProof();
     * ```
     */
    batchedProof(): BatchedAccountAssetRegistrationProof;
    /**
     * The registration proof, for the chain's `registerAccountAssets` extrinsic.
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
 * sensitive information. The proof must be submitted with the chain's
 * `registerAccountAssets` extrinsic.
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
     * * `InvalidInput` if `bytes` isn't a `Uint8Array`.
     * * `DecodeFailed` if the bytes don't decode, or decode to an invalid value (such as a
     *   key that isn't a valid point).
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): AccountAssetRegistrationProof;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if `hex` isn't a string, or isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): AccountAssetRegistrationProof;
    /**
     * Whether the proof escrows the account's `rho` and `randomness` to a trustee key.
     */
    hasTrusteeEscrow(): boolean;
    /**
     * Serializes the value to its SCALE encoding.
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
 * accountState.commitPendingState(minted.leafIndex(), minted.commitment());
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
     *     // Leave `amount` out for ReceiverAffirmation, SenderUpdateCounter and
     *     // ReceiverRevertAffirmation.
     *     amount,
     *     newCommitment: u.leaf.value,
     *     leafIndex: BigInt(u.leaf.leafIndex),
     *   });
     * }
     * ```
     */
    applyObservedTransition(transition: ObservedTransition): void;
    /**
     * The Asset ID of the asset this state is for.
     */
    assetId(): number;
    /**
     * Generates a zero-knowledge proof for minting new assets to this account.
     *
     * This proof demonstrates that the account holder has the authority to mint
     * assets without revealing the amount or account details. The proof must be
     * submitted with the chain's `mintAsset` extrinsic.
     *
     * # Arguments
     * * `keys` - The account keys proving ownership of this account.
     * * `path` - The curve tree path from the account leaf to the tree root, obtained
     *   from `AccountCurveTree.getLeafPathAndRoot()`.
     * * `did` - The identity ID (DID) of the account holder. Accepts:
     *   - Hex string with or without "0x" prefix (e.g., "0x1234...")
     *   - 32-byte `Uint8Array`
     * * `amount` - The amount to mint. Accepts:
     *   - JavaScript number that is a safe integer (e.g., `1000`)
     *   - JavaScript BigInt (e.g., `1000n`)
     *   - Decimal string (e.g., `"1000"`)
     *   - Hex string with 0x prefix (e.g., `"0x3e8"`)
     *
     * # Errors
     * * Throws `ProofFailed` if the proof generation fails.
     * * Throws `InvalidInput` if the amount isn't a valid `BalanceLike`, or the DID isn't 32
     *   bytes.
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
     * issuerAccountState.commitPendingState(results.leafIndex(), results.commitment());
     * ```
     */
    assetMintingProof(keys: AccountKeys, path: AccountLeafPathAndRoot, did: DidLike, amount: BalanceLike): AssetMintingProof;
    /**
     * The current state's confidential balance. A pending state's balance counts only once it is
     * committed.
     */
    balance(): bigint;
    /**
     * Commits the pending state change to the current state and sets the leaf index.
     *
     * After a successful transaction that modifies the account state (e.g., minting,
     * affirming a settlement), call this method with the new leaf index and the leaf's
     * commitment from the transaction results. The pending state is committed only if its
     * commitment is that leaf, so the local state stays the one the chain stores.
     *
     * # Arguments
     * * `leafIndex` - The new leaf index from the transaction results. Every value,
     *   including `2n ** 64n - 1n`, is an ordinary leaf index.
     * * `commitment` - The leaf the transaction inserted, from the transaction results, as a hex
     *   string (32 bytes, with an optional `0x` or `0X` prefix and digits in either case), as
     *   `pendingCommitment()` returns it.
     *
     * # Errors
     * * Throws `InvalidInput` if `leafIndex` isn't a `bigint` from 0 to 2^64 - 1 (nothing is
     *   coerced or wrapped: `-1n`, `2n ** 64n`, `7` and `"7"` all throw), or if `commitment`
     *   isn't a string of hex.
     * * Throws `DecodeFailed` if `commitment` is hex of a length other than 32 bytes.
     * * Throws `NoPendingState` if there is no pending state (no proof was built since the
     *   last commit or discard, or the state was just registered: use `setLeafIndex()` for
     *   that).
     * * Throws `CommitmentMismatch` if the pending state's commitment isn't `commitment`: the
     *   transaction results are for another proof, or the local state is out of sync. Resync
     *   with `applyObservedTransition`.
     *
     * On any error the state, the pending state and the leaf index are left unchanged.
     *
     * # Example
     * ```javascript
     * // Generate and submit a minting proof
     * const mintingProof = accountState.assetMintingProof(keys, path, did, 1000n);
     * const results = await signer.mintAsset(mintingProof);
     *
     * // Commit the pending state at the leaf the mint inserted
     * accountState.commitPendingState(results.leafIndex(), results.commitment());
     * ```
     */
    commitPendingState(leafIndex: bigint, commitment: string): void;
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
     * Use it when nothing changed on chain: the chain refused the transaction a proof was built
     * for, or it was never submitted. For a transaction a signer submitted, that is any error code but `Chain`,
     * which is an unknown outcome: keep the pending state and resync (README "Pending state").
     *
     * # Returns
     * `true` if a pending state was dropped, `false` if there was none.
     *
     * # Example
     * ```javascript
     * let results;
     * try {
     *   results = await signer.mintAsset(mintingProof);
     * } catch (e) {
     *   // Any code but `Chain` means nothing changed on chain (README "Pending state").
     *   if (e.code !== 'Chain') accountState.discardPendingState();
     *   throw e;
     * }
     * accountState.commitPendingState(results.leafIndex(), results.commitment());
     * ```
     */
    discardPendingState(): boolean;
    /**
     * Deserializes account asset state written by `toBytes()`.
     *
     * # Arguments
     * * `bytes` - A `Uint8Array` from `toBytes()`.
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
     * # Example
     * ```javascript
     * if (accountState.hasPendingState()) {
     *   console.log('Pending state exists: commit or discard it before building a new proof.');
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
     *   affirm instantly with this call. To create and settle a whole settlement in one
     *   transaction instead, build every party's proof with a `submitter` and bundle them with
     *   `InstantSettlementProofBuilder`.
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
     * and leaves a pending state: discard it if the chain refuses the transaction (README
     * "Pending state").
     *
     * Submit the proof with the chain's `instantReceiverAffirmation` extrinsic, or as the
     * `confidentialAssets.instantReceiverAffirmation` extrinsic with Polkadot.js
     * (`proof.toHex()`).
     *
     * It takes the arguments of `receiverAffirmationProof()`, and checks them in the same order,
     * with the same errors, then the optional `submitter`.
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
     * * `submitter` - The account that signs the bundle's `executeInstantSettlement` (see
     *   `InstantSettlementProofBuilder`), an `AccountIdLike`: its 32-byte account ID or its SS58
     *   address. Leave it out for a proof submitted on its own.
     *
     * # Errors
     * * Throws `InvalidInput` if `legRef` or `check` isn't a plain object, or one of their fields
     *   is invalid, or if `submitter` isn't an `AccountIdLike`. The arguments are checked before
     *   the leg is decrypted.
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
     * let results;
     * try {
     *   results = await receiver.instantReceiverAffirmation(proof);
     * } catch (err) {
     *   // Any code but `Chain` means nothing changed on chain (README "Pending state").
     *   if (err.code !== 'Chain') receiverAccountState.discardPendingState();
     *   throw err;
     * }
     * receiverAccountState.commitPendingState(results.leafIndex(), results.commitment());
     * ```
     */
    instantReceiverAffirmationProof(keys: AccountKeys, path: AccountLeafPathAndRoot, legRef: LegRefLike, legEnc: SettlementLegEncrypted, check: LegCheck, submitter?: AccountIdLike | RelayerContext | null): InstantReceiverAffirmationProof;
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
     *   affirm instantly with this call. To create and settle a whole settlement in one
     *   transaction instead, build every party's proof with a `submitter` and bundle them with
     *   `InstantSettlementProofBuilder`.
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
     * and leaves a pending state: discard it if the chain refuses the transaction (README
     * "Pending state").
     *
     * Submit the proof with the chain's `instantSenderAffirmation` extrinsic, or as the
     * `confidentialAssets.instantSenderAffirmation` extrinsic with Polkadot.js (`proof.toHex()`).
     *
     * It takes the arguments of `senderAffirmationProof()`, and checks them in the same order,
     * with the same errors, then the optional `submitter`.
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
     * * `submitter` - The account that signs the bundle's `executeInstantSettlement` (see
     *   `InstantSettlementProofBuilder`), an `AccountIdLike`: its 32-byte account ID or its SS58
     *   address. Leave it out for a proof submitted on its own.
     *
     * # Errors
     * * Throws `InvalidInput` if `legRef` or `check` isn't a plain object, or one of their fields
     *   is invalid, or if `submitter` isn't an `AccountIdLike`. The arguments are checked before
     *   the leg is decrypted.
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
     * let results;
     * try {
     *   results = await sender.instantSenderAffirmation(proof);
     * } catch (err) {
     *   // Any code but `Chain` means nothing changed on chain (README "Pending state").
     *   if (err.code !== 'Chain') senderAccountState.discardPendingState();
     *   throw err;
     * }
     * senderAccountState.commitPendingState(results.leafIndex(), results.commitment());
     * ```
     */
    instantSenderAffirmationProof(keys: AccountKeys, path: AccountLeafPathAndRoot, legRef: LegRefLike, legEnc: SettlementLegEncrypted, check: LegCheck, submitter?: AccountIdLike | RelayerContext | null): InstantSenderAffirmationProof;
    /**
     * Gets the leaf index of this account in the account curve tree.
     *
     * The leaf index is the position of the account's current state commitment in the account
     * curve tree, needed to fetch the tree path for the next proof. It is set by
     * `setLeafIndex()` after registration and by `commitPendingState()` after each later
     * transaction. It is `undefined` until one of them sets it.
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
     * by proving you can receive the assets. This doesn't credit your balance: once the
     * settlement has executed, claim the amount with `receiverClaimProof()`.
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
     * * `submitter` - Omit for a proof submitted on its own. An `AccountIdLike` for a proof
     *   that account submits in a batch, or a
     *   `RelayerContext` for a relayer batch.
     *
     * Submit the proof with the chain's `receiverAffirmation` extrinsic.
     *
     * # Errors
     * * Throws `InvalidInput` if `legRef` or `check` isn't a plain object, or one of their fields
     *   is invalid, or if `submitter` isn't an `AccountIdLike` or a `RelayerContext`. The
     *   arguments are checked before the leg is decrypted.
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
     * receiverAccountState.commitPendingState(results.leafIndex(), results.commitment());
     * ```
     */
    receiverAffirmationProof(keys: AccountKeys, path: AccountLeafPathAndRoot, legRef: LegRefLike, legEnc: SettlementLegEncrypted, check: LegCheck, submitter?: AccountIdLike | RelayerContext | null): ReceiverAffirmationProof;
    /**
     * Generates a zero-knowledge proof for the receiver to claim assets from an affirmed
     * settlement leg.
     *
     * Once the settlement has executed (every party of every leg, mediators included, has
     * affirmed), the receiver submits a claim proof to receive the leg amount into its
     * confidential balance. The proof also takes away the pending transaction counter that the
     * receiver's affirmation added (see `counter()`).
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
     * * `submitter` - Omit for a proof submitted on its own. An `AccountIdLike` for a proof
     *   that account submits in a batch, or a
     *   `RelayerContext` for a relayer batch.
     *
     * Submit the proof with the chain's `receiverClaim` extrinsic.
     *
     * # Errors
     * * Throws `InvalidInput` if `legRef` or `check` isn't a plain object, or one of their fields
     *   is invalid, or if `submitter` isn't an `AccountIdLike` or a `RelayerContext`. The
     *   arguments are checked before the leg is decrypted.
     * * Throws `DecryptFailed` if the keys can't decrypt the leg as its receiver.
     * * Throws `AssetMismatch` if the leg's asset isn't `check.assetId`.
     * * Throws `AmountMismatch` if `check.amount` is given and isn't the leg's amount.
     * * Throws `ProofFailed` if proof generation fails.
     *
     * # Example
     * ```javascript
     * // Once the settlement has executed, the receiver can claim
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
     * receiverAccountState.commitPendingState(results.leafIndex(), results.commitment());
     *
     * // The receiver's balance is now updated with the transferred amount
     * console.log('New balance:', receiverAccountState.balance());
     * ```
     */
    receiverClaimProof(keys: AccountKeys, path: AccountLeafPathAndRoot, legRef: LegRefLike, legEnc: SettlementLegEncrypted, check: LegCheck, submitter?: AccountIdLike | RelayerContext | null): ReceiverClaimProof;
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
     * state: discard it if the chain refuses the transaction (README "Pending state").
     *
     * Submit the proof with the chain's `receiverRevertAffirmation` extrinsic, or as the
     * `confidentialAssets.receiverRevertAffirmation` extrinsic with Polkadot.js
     * (`proof.toHex()`).
     *
     * It takes the same arguments as `receiverAffirmationProof()`, and checks them in the same
     * order.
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
     * * `submitter` - Omit for a proof submitted on its own. An `AccountIdLike` for a proof
     *   that account submits in a batch, or a
     *   `RelayerContext` for a relayer batch.
     *
     * # Errors
     * * Throws `InvalidInput` if `legRef` or `check` isn't a plain object, or one of their fields
     *   is invalid, or if `submitter` isn't an `AccountIdLike` or a `RelayerContext`. The
     *   arguments are checked before the leg is decrypted.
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
     * let results;
     * try {
     *   results = await receiver.receiverRevert(revertProof);
     * } catch (err) {
     *   // Any code but `Chain` means nothing changed on chain (README "Pending state").
     *   if (err.code !== 'Chain') receiverAccountState.discardPendingState();
     *   throw err;
     * }
     * receiverAccountState.commitPendingState(results.leafIndex(), results.commitment());
     * ```
     */
    receiverRevertAffirmationProof(keys: AccountKeys, path: AccountLeafPathAndRoot, legRef: LegRefLike, legEnc: SettlementLegEncrypted, check: LegCheck, submitter?: AccountIdLike | RelayerContext | null): ReceiverRevertAffirmationProof;
    /**
     * Generates a zero-knowledge proof for the sender to affirm their participation in a
     * settlement leg.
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
     * * `submitter` - Omit for a proof submitted on its own. An `AccountIdLike` for a proof
     *   that account submits in a batch, or a
     *   `RelayerContext` for a relayer batch.
     *
     * # Errors
     * * Throws `InvalidInput` if `legRef` or `check` isn't a plain object, or one of their fields
     *   is invalid, or if `submitter` isn't an `AccountIdLike` or a `RelayerContext`. The
     *   arguments are checked before the leg is decrypted.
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
     * senderAccountState.commitPendingState(results.leafIndex(), results.commitment());
     * ```
     */
    senderAffirmationProof(keys: AccountKeys, path: AccountLeafPathAndRoot, legRef: LegRefLike, legEnc: SettlementLegEncrypted, check: LegCheck, submitter?: AccountIdLike | RelayerContext | null): SenderAffirmationProof;
    /**
     * Generates a zero-knowledge proof for the sender to finish a leg after the settlement has
     * executed.
     *
     * The proof takes away the pending transaction counter that the sender's affirmation added
     * (see `counter()`). The balance is unchanged: the affirmation already took the leg amount.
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
     * * `submitter` - Omit for a proof submitted on its own. An `AccountIdLike` for a proof
     *   that account submits in a batch, or a
     *   `RelayerContext` for a relayer batch.
     *
     * Submit the proof with the chain's `senderUpdateCounter` extrinsic.
     *
     * # Errors
     * * Throws `InvalidInput` if `legRef` or `check` isn't a plain object, or one of their fields
     *   is invalid, or if `submitter` isn't an `AccountIdLike` or a `RelayerContext`. The
     *   arguments are checked before the leg is decrypted.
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
    senderCounterUpdateProof(keys: AccountKeys, path: AccountLeafPathAndRoot, legRef: LegRefLike, legEnc: SettlementLegEncrypted, check: LegCheck, submitter?: AccountIdLike | RelayerContext | null): SenderCounterUpdateProof;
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
     * refuses still builds a proof and leaves a pending state: discard it if the chain refuses
     * the transaction (README "Pending state").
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
     * * `submitter` - Omit for a proof submitted on its own. An `AccountIdLike` for a proof
     *   that account submits in a batch, or a
     *   `RelayerContext` for a relayer batch.
     *
     * Submit the proof with the chain's `senderRevertAffirmation` extrinsic.
     *
     * # Errors
     * * Throws `InvalidInput` if `legRef` or `check` isn't a plain object, or one of their fields
     *   is invalid, or if `submitter` isn't an `AccountIdLike` or a `RelayerContext`. The
     *   arguments are checked before the leg is decrypted.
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
     * let results;
     * try {
     *   results = await sender.senderRevert(revertProof);
     * } catch (err) {
     *   // Any code but `Chain` means nothing changed on chain (README "Pending state").
     *   if (err.code !== 'Chain') senderAccountState.discardPendingState();
     *   throw err;
     * }
     * senderAccountState.commitPendingState(results.leafIndex(), results.commitment());
     * ```
     */
    senderRevertAffirmationProof(keys: AccountKeys, path: AccountLeafPathAndRoot, legRef: LegRefLike, legEnc: SettlementLegEncrypted, check: LegCheck, submitter?: AccountIdLike | RelayerContext | null): SenderRevertAffirmationProof;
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
     * A JSON string, such as:
     * ```json
     * {"assetId":1,"balance":"1000","counter":0,"leafIndex":"7","commitment":"0x…",
     *  "nullifier":"0x…","hasPendingState":false}
     * ```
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
     * Each nullifier is `0x` + the lowercase hex of its 32-byte SCALE encoding, as `nullifier()`
     * returns it.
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
     * * `assetId` - The Asset ID, an integer `number` from 0 to 2^32 - 1.
     * * `did` - The identity ID (DID) of the account holder. Accepts:
     *   - Hex string with or without "0x" prefix (e.g., "0x1234...")
     *   - 32-byte `Uint8Array`
     * * `counter` - The nullifier counter, an integer from 0 to 65535. Defaults to 0 when
     *   omitted. `deriveAccountAssetState(assetId, did, counter)` re-derives the same initial
     *   state from the keys, so a host that registers with a counter other than 0 must keep it
     *   to recover the state.
     * * `trusteeKey` - The asset's trustee encryption key, an `EncryptionPublicKeyLike`. The
     *   proof then escrows the account's `rho` and `randomness` to it. Omitted, `null` or
     *   `undefined` means no escrow. Chains that don't store a trustee key for the asset refuse
     *   an escrowed registration.
     *
     * The result holds the proof, for the chain's `registerAccountAssets` extrinsic, and
     * the account's initial state.
     *
     * # Errors
     * * Throws `InvalidInput` if `assetId` isn't an integer `number` from 0 to 2^32 - 1, or the
     *   DID isn't 32 bytes as a `Uint8Array` or hex.
     * * Throws an `InvalidInput` error if `counter` isn't `undefined`, `null` or a number that is
     *   an integer from 0 to 65535. Nothing is coerced.
     * * Throws `InvalidInput` if `trusteeKey` isn't absent, `null`, `undefined` or an
     *   `EncryptionPublicKeyLike`.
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
    accountAssetRegistration(assetId: number, did: DidLike, counter?: number | null, trusteeKey?: EncryptionPublicKeyLike | null): AccountAssetRegistration;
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
     * Submit the proof with the chain's `registerAccounts` extrinsic.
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
     * * Throws an `InvalidInput` error if the DID is invalid, or if `counter` isn't `undefined`,
     *   `null` or a number that is an integer from 0 to 65535. Nothing is coerced.
     *
     * # Example
     * ```javascript
     * const state = keys.deriveAccountAssetState(assetId, myDid);
     * // Look up state.commitment() on chain to find the registration's leaf index.
     * state.setLeafIndex(leafIndex);
     * ```
     */
    deriveAccountAssetState(assetId: number, did: DidLike, counter?: number | null): AccountAssetState;
    /**
     * Derives the fee account state that registering this account's fee account created, from
     * the keys alone: the first step of recovering a lost fee state.
     *
     * The result is the state `feeAccountRegistration(amount, did)` returns, without generating
     * a proof. It has no pending state and no leaf index: find the registration on chain (its
     * fee tree leaf is `commitment()`), then call `setLeafIndex`.
     *
     * # Arguments
     * * `amount` - The initial balance the fee account was registered with, a `BalanceLike`.
     *   The registration's `FeeAccountStateUpdated` event names it.
     * * `did` - The identity ID (DID) the fee account was registered with: a `0x` hex string or
     *   a 32-byte `Uint8Array`.
     *
     * # Errors
     * * Throws an `InvalidInput` error if `amount` is malformed or over the maximum fee
     *   balance, or if the DID is invalid. Nothing is coerced.
     *
     * # Example
     * ```javascript
     * const feeState = keys.deriveFeeAccountState(registrationAmount, myDid);
     * // Look up feeState.commitment() on chain to find the registration's leaf index.
     * feeState.setLeafIndex(leafIndex);
     * ```
     */
    deriveFeeAccountState(amount: BalanceLike, did: DidLike): FeeAccountState;
    /**
     * Extracts the encryption key pair from these account keys.
     *
     * The encryption key pair is used to decrypt settlement leg information and
     * encrypted transaction data.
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
     * Generates a proof registering this account's encryption key under `did`, for the chain's
     * `registerEncryptionKeys` extrinsic. The chain rejects a key that is already registered,
     * and `registerAccounts` registers each account's encryption key, so this only works for
     * an account index that was never registered.
     *
     * # Arguments
     * * `did` - The identity ID (DID) of the key's owner. Accepts a hex string or a 32-byte
     *   `Uint8Array`.
     *
     * # Errors
     * * Throws `InvalidInput` if `did` isn't 32 bytes as a `Uint8Array` or hex.
     * * Throws `ProofFailed` if proof generation fails.
     *
     * # Example
     * ```javascript
     * const proof = keys.encryptionKeyRegistrationProof(myDid);
     * ```
     */
    encryptionKeyRegistrationProof(did: DidLike): EncryptionKeyRegistrationProof;
    /**
     * Registers a fee account for this account, funded with `amount`, and returns the
     * registration proof and the initial fee state.
     *
     * An account has one fee account, so there is no counter argument.
     *
     * # Arguments
     * * `amount` - The initial balance, a `BalanceLike`.
     * * `did` - The identity ID (DID) the fee account is registered with.
     *
     * # Errors
     * * Throws `InvalidInput` if `amount` is malformed or over the maximum fee balance, or
     *   `did` isn't 32 bytes.
     * * Throws `ProofFailed` if proof generation fails.
     *
     * # Example
     * ```javascript
     * const registration = keys.feeAccountRegistration(1000n, did);
     * const feeState = registration.feeAccountState();
     * feeState.setLeafIndex(feeLeafIndex); // from the registration transaction's results
     * ```
     */
    feeAccountRegistration(amount: BalanceLike, did: DidLike): FeeAccountRegistration;
    /**
     * Restores account keys from the private key returned by `toSecretKeyHex()`.
     *
     * # Arguments
     * * `secretKeyHex` - The private key hex, with or without a `0x` prefix.
     *
     * # Errors
     * * Throws `InvalidInput` if `secretKeyHex` isn't a string or isn't hex (`Invalid secret key
     *   hex`; the message never quotes the input).
     * * Throws `DecodeFailed` if the bytes aren't one SCALE-encoded `AccountKeys`, or
     *   `TrailingBytes` if data follows them.
     * * Throws `DecodeFailed` if a public key isn't a valid point or a secret key is zero, and
     *   `KeyMismatch` if a public key doesn't match its secret key.
     */
    static fromSecretKeyHex(secretKeyHex: string): AccountKeys;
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
     * * `submitter` - The account that signs the bundle's `executeInstantSettlement` (see
     *   `InstantSettlementProofBuilder`), an `AccountIdLike`: its 32-byte account ID or its SS58
     *   address. Leave it out for an affirmation submitted on its own.
     *
     * Submit the proof with the chain's `mediatorAffirmation` extrinsic, or add an accepting one to an
     * `InstantSettlementProofBuilder`.
     *
     * # Errors
     * * Throws `InvalidInput` if `legRef` or `check` isn't a plain object, if one of their fields
     *   is invalid, if `accept` is not a boolean, or if `submitter` isn't an `AccountIdLike`. The
     *   arguments are checked in order, before the leg is decrypted.
     * * Throws `DecodeFailed` if the leg is malformed.
     * * Throws `NotMediator` if the account is not one of the leg's mediators, whether it can't
     *   decrypt the leg or decrypts it as an auditor, or if the leg's asset ID is revealed: such
     *   a leg holds no mediator entries, and its mediators affirm with
     *   `revealedAssetMediatorAffirmationProof`.
     * * Throws `DecryptFailed` if the account is a mediator but the leg doesn't decrypt, which a
     *   leg the chain accepted can't cause.
     * * Throws `AssetMismatch` or `AmountMismatch` if the asset ID or amount does not match.
     * * Throws `ProofFailed` if proof generation fails.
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
    mediatorAffirmationProof(legRef: LegRefLike, legEnc: SettlementLegEncrypted, accept: boolean, check: LegCheck, submitter?: AccountIdLike | RelayerContext | null): MediatorAffirmationProof;
    /**
     * Extracts the public keys from these account keys.
     *
     * Public keys can be safely shared and are used for account registration,
     * receiving settlements, and encryption.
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
     * Generates a mediator's affirmation, or rejection, of a settlement leg whose asset ID is
     * revealed.
     *
     * Such a leg holds no mediator entries: the chain stores the asset's mediators for it when
     * the settlement is created, and checks the proof against the account key at
     * `mediatorIndex` among them. A leg whose asset ID is hidden is affirmed with
     * `mediatorAffirmationProof`.
     *
     * # Arguments
     * * `legRef` - The leg, `{ settlementRef, legId }`, as `mediatorAffirmationProof` takes it.
     * * `legEnc` - The encrypted settlement leg.
     * * `mediatorIndex` - The mediator's position in the leg's mediators, an integer from 0 to
     *   255. For a settlement on chain it is the client build's `getLegMediatorIndex()`. For an
     *   instant settlement, whose legs take the asset's mediators when it executes, it is
     *   `AssetState.mediatorIndex()` of the asset's current state.
     * * `accept` - `true` to accept the leg, `false` to reject it. Only a boolean.
     * * `check` - What the leg must hold, `{ assetId, amount? }`, as `mediatorAffirmationProof`
     *   takes it. `assetId` is checked against the leg's public asset ID. `amount`, if given,
     *   is checked against the leg's amount under the account's encryption key, one of the
     *   asset's, in the same time whatever the amount.
     * * `submitter` - The account that signs the bundle's `executeInstantSettlement`, an
     *   `AccountIdLike`. Leave it out for an affirmation submitted on its own.
     *
     * # Errors
     * * Throws `InvalidInput` if `legRef` isn't a `LegRefLike`, `mediatorIndex` isn't an integer
     *   from 0 to 255, `accept` is not a boolean, `check` isn't a `LegCheck`, or `submitter`
     *   isn't an `AccountIdLike`, checked in that order, before the leg is read. Also if the
     *   leg's asset ID is hidden.
     * * Throws `DecodeFailed` if the leg is malformed.
     * * Throws `AssetMismatch` if the leg's asset ID is not `check.assetId`.
     * * Throws `AmountMismatch` if `check.amount` is given and the account's encryption key
     *   doesn't decrypt the leg's amount as `check.amount`: the amount differs, or the key isn't
     *   one of the asset's.
     * * Throws `ProofFailed` if proof generation fails.
     *
     * The account and its index are checked only by the chain: a proof from an account that
     * isn't the leg's mediator at `mediatorIndex` fails verification there.
     *
     * # Example
     * ```javascript
     * const legRef = { settlementRef, legId: 0 };
     * const mediatorIndex = await client.getLegMediatorIndex(
     *   legRef, mediatorKeys.publicKeys().accountPublicKey());
     * if (mediatorIndex !== undefined) {
     *   const proof = mediatorKeys.revealedAssetMediatorAffirmationProof(
     *     legRef, encryptedLeg, mediatorIndex, true, { assetId });
     *   await mediator.mediatorAffirmation(proof);
     * }
     * ```
     */
    revealedAssetMediatorAffirmationProof(legRef: LegRefLike, legEnc: SettlementLegEncrypted, mediatorIndex: number, accept: boolean, check: LegCheck, submitter?: AccountIdLike | RelayerContext | null): MediatorAffirmationProof;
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
     * * `InvalidInput` if `bytes` isn't a `Uint8Array`.
     * * `DecodeFailed` if the bytes don't decode, or decode to an invalid value (such as a
     *   key that isn't a valid point).
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): AccountLeafPathAndRoot;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if `hex` isn't a string, or isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): AccountLeafPathAndRoot;
    /**
     * The block of the account tree root this path ends at, read from the path (no request to the
     * node). A proof built from it names the same block as its `rootBlock()`.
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
 * This builder helps you construct paths by querying on-chain data (leaves, inner nodes, and
 * roots) and assembling them into a complete path structure.
 *
 * The workflow is identical to `AssetLeafPathBuilder` but operates on the account tree instead of
 * the asset tree. Account paths are used when generating proofs related to account states (balance
 * commitments, etc.).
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
 * if (blockNumber === null) throw new Error("the tree has no root yet");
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
     * Constructs the complete curve tree path from the target leaf to the root, including the root
     * value. This is used when generating zero-knowledge proofs about account states.
     *
     * # Errors
     * * `InvalidInput` if the root isn't set, or the path can't be built from the leaves and
     *   nodes set, for example when a node it needs is missing (`Failed to build account leaf
     *   path and root: ...`).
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
     * The tree's arity, how many children each inner node has: 64 for the account tree in DART
     * v1.
     *
     * # Example
     * ```javascript
     * const builder = new AccountLeafPathBuilder(leafIndex, height, blockNumber);
     * console.log(`Tree arity: ${builder.l()}`); // 64
     * ```
     */
    l(): number;
    /**
     * The indices of the leaves the path needs: the target leaf and its siblings. These are the
     * indices from `minLeafIndex()` up to, not including, `maxLeafIndex()`.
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
     * The compression parameter, the number of children each compressed inner node stores: 1 in
     * DART v1.
     *
     * # Example
     * ```javascript
     * const builder = new AccountLeafPathBuilder(leafIndex, height, blockNumber);
     * console.log(`Compression parameter: ${builder.m()}`);
     * ```
     */
    m(): number;
    /**
     * One past the last leaf index the path needs (exclusive): read the leaves `i` with
     * `minLeafIndex() <= i < maxLeafIndex()`.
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
     * The first leaf index the path needs (inclusive). With `maxLeafIndex()`, which is
     * exclusive, it gives the range of leaves to read.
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
     * * `leafIndex` - The index of the target leaf in the tree, a `bigint` (typically from account
     *   state)
     * * `height` - The height of the tree at `blockNumber`: read it with
     *   the client build's `getAccountTreeHeight(blockNumber)`. The chain grows the tree as it fills
     *   (a Polymesh v8.2.1 chain starts at 1), so don't hard-code it.
     * * `blockNumber` - The block number at which to build the path
     *
     * # Errors
     * * `InvalidInput` if `leafIndex` isn't a `bigint` from 0 to 2^64 - 1 (nothing is coerced
     *   or wrapped: `-1n`, `0` and `"0"` all throw), if `height` isn't an integer `number` from
     *   0 to 255, or if `blockNumber` isn't an integer `number` from 0 to 2^32 - 1.
     *
     * # Example
     * ```javascript
     * const accountCurveTree = await client.getAccountCurveTree();
     * const blockNumber = await accountCurveTree.getLastBlockNumber();
     * if (blockNumber === null) throw new Error("the tree has no root yet");
     * const leafIndex = accountState.leafIndex();
     * const builder = new AccountLeafPathBuilder(leafIndex, height, blockNumber);
     * ```
     */
    constructor(leafIndex: bigint, height: number, blockNumber: number);
    /**
     * The SCALE-encoded locations of the inner nodes the path needs, to read from the chain and
     * pass to `setNodeAtIndex` by their index in this array.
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
     * * `InvalidInput` if `leafIndex` isn't a `bigint` from 0 to 2^64 - 1 (nothing is coerced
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
     * * `locationIndex` - The index in the `nodeLocations()` array, an integer `number`
     * * `node` - The SCALE-encoded inner node, as a `Uint8Array` or a hex string (`0x`, `0X` or no
     *   prefix), or `null`/`undefined` to remove it
     *
     * # Errors
     * * `InvalidInput` if `locationIndex` isn't an integer `number` from 0 to 2^32 - 1, or is
     *   not less than the length of `nodeLocations()`.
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
     * * `InvalidInput` if `bytes` isn't a `Uint8Array`.
     * * `DecodeFailed` if the bytes don't decode, or decode to an invalid value (such as a
     *   key that isn't a valid point).
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): AccountPublicKey;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if `hex` isn't a string, or isn't hex.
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
     * # Errors
     * * `InvalidInput` if the input is none of these forms: a number, an array, an
     *   `EncryptionPublicKey` or `AccountPublicKeys`, an object whose getter or `toU8a()`
     *   throws, or a string that isn't hex.
     * * `DecodeFailed` if the bytes are not one key, not a point on the curve, or the identity,
     *   and `TrailingBytes` if data follows the key.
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
     * The account public key, which identifies the account and signs its affirmations.
     *
     * # Example
     * ```javascript
     * const accountKey = publicKeys.accountPublicKey();
     * ```
     */
    accountPublicKey(): AccountPublicKey;
    /**
     * The encryption public key, which settlement legs are encrypted to for this account.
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
     * * `InvalidInput` if `bytes` isn't a `Uint8Array`.
     * * `DecodeFailed` if the bytes don't decode, or decode to an invalid value (such as a
     *   key that isn't a valid point).
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): AccountPublicKeys;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if `hex` isn't a string, or isn't hex.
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
     *   - A plain object `{ accountPublicKey, encryptionPublicKey }`, each field in any form the
     *     `AccountPublicKey` and `EncryptionPublicKey` constructors accept (the `toJs()` form)
     *
     * # Errors
     * * `InvalidInput` if the input is none of these forms (a number, an array, another key
     *   class, an object whose getter or `toU8a()` throws), or a hex string isn't hex.
     * * In the object form, a field that doesn't parse, or is missing, throws what that key
     *   throws on its own (same code), its message prefixed `Invalid accountPublicKey: ` or
     *   `Invalid encryptionPublicKey: `.
     * * `DecodeFailed` if the bytes don't decode as the two keys, or a key is not a point on the
     *   curve or is the identity, and `TrailingBytes` if data follows them.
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
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
    /**
     * The public keys as a plain object of `0x` hex strings, the object form the constructor
     * takes.
     *
     * # Errors
     * * `Internal` if serialization fails, which indicates a bug.
     */
    toJs(): { accountPublicKey: string; encryptionPublicKey: string };
    /**
     * The public keys as a JSON string, `{"encryptionPublicKey":"0x…","accountPublicKey":"0x…"}`,
     * for debugging.
     *
     * # Errors
     * * `Internal` if serialization fails, which indicates a bug.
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
 * It must be submitted with the chain's `registerAccounts` extrinsic to create the account
 * on-chain.
 *
 * # Example
 * ```javascript
 * const proof = accountKeys.accountRegistrationProof(myDid);
 * const blockHash = await signer.registerAccount(proof);
 * console.log('Account registered in block:', blockHash);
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
     * * `InvalidInput` if `bytes` isn't a `Uint8Array`.
     * * `DecodeFailed` if the bytes don't decode, or decode to an invalid value (such as a
     *   key that isn't a valid point).
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): AccountRegistrationProof;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if `hex` isn't a string, or isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): AccountRegistrationProof;
    /**
     * Serializes the value to its SCALE encoding.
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
     * * `InvalidInput` if `bytes` isn't a `Uint8Array`.
     * * `DecodeFailed` if the bytes don't decode, or decode to an invalid value (such as a
     *   key that isn't a valid point).
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): AssetLeafPath;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if `hex` isn't a string, or isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): AssetLeafPath;
    /**
     * Serializes the value to its SCALE encoding.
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
     * * `InvalidInput` if `bytes` isn't a `Uint8Array`.
     * * `DecodeFailed` if the bytes don't decode, or decode to an invalid value (such as a
     *   key that isn't a valid point).
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): AssetLeafPathAndRoot;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if `hex` isn't a string, or isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): AssetLeafPathAndRoot;
    /**
     * The asset's curve tree path, without the root: what `SettlementBuilder.addAssetPath`
     * takes. With `root()` and `rootBlock()` it builds a settlement from one
     * `getLeafPathAndRoot` read, so the path, the root and the block all come from one block.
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
     * The asset tree root this path ends at: the commitment to every asset state in the tree at
     * `rootBlock()`. A `SettlementBuilder` takes it.
     *
     * # Errors
     * * `DecodeFailed` if the path's root doesn't decode (`Failed to get asset tree root: ...`).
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
     * # Example
     * ```javascript
     * const pathAndRoot = await assetCurveTree.getLeafPathAndRoot(leafIndex);
     * console.log(`Root at block ${pathAndRoot.rootBlock()}`);
     * ```
     */
    rootBlock(): number;
    /**
     * Serializes the value to its SCALE encoding.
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
 * This builder helps you construct paths by querying on-chain data (leaves, inner nodes, and
 * roots) and assembling them into a complete path structure.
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
 * if (blockNumber === null) throw new Error("the tree has no root yet");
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
     * # Errors
     * * `InvalidInput` if the path can't be built from the leaves and nodes set, for example
     *   when a node it needs is missing (`Failed to build asset leaf path: ...`).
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
     * Constructs the complete curve tree path from the target leaf to the root, including the root
     * value. This is the most common method used as proofs typically require both the path and the
     * root.
     *
     * # Errors
     * * `InvalidInput` if the root isn't set, or the path can't be built from the leaves and
     *   nodes set, for example when a node it needs is missing (`Failed to build asset leaf path
     *   and root: ...`).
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
     * The tree's arity, how many children each inner node has: 64 for the asset tree in DART v1.
     *
     * # Example
     * ```javascript
     * const builder = new AssetLeafPathBuilder(leafIndex, height, blockNumber);
     * console.log(`Tree arity: ${builder.l()}`); // 64
     * ```
     */
    l(): number;
    /**
     * The indices of the leaves the path needs: the target leaf and its siblings. These are the
     * indices from `minLeafIndex()` up to, not including, `maxLeafIndex()`.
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
     * The compression parameter, the number of children each compressed inner node stores: 1 in
     * DART v1.
     *
     * # Example
     * ```javascript
     * const builder = new AssetLeafPathBuilder(leafIndex, height, blockNumber);
     * console.log(`Compression parameter: ${builder.m()}`);
     * ```
     */
    m(): number;
    /**
     * One past the last leaf index the path needs (exclusive): read the leaves `i` with
     * `minLeafIndex() <= i < maxLeafIndex()`.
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
     * The first leaf index the path needs (inclusive). With `maxLeafIndex()`, which is
     * exclusive, it gives the range of leaves to read.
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
     * * `leafIndex` - The index of the target leaf in the tree, a `bigint` (typically from
     *   `assetState.leafIndex()`)
     * * `height` - The height of the tree at `blockNumber`: read it with
     *   the client build's `getAssetTreeHeight(blockNumber)`. The chain grows the tree as it fills (a
     *   Polymesh v8.2.1 chain starts at 1), so don't hard-code it.
     * * `blockNumber` - The block number at which to build the path
     *
     * # Errors
     * * `InvalidInput` if `leafIndex` isn't a `bigint` from 0 to 2^64 - 1 (nothing is coerced
     *   or wrapped: `-1n`, `0` and `"0"` all throw), if `height` isn't an integer `number` from
     *   0 to 255, or if `blockNumber` isn't an integer `number` from 0 to 2^32 - 1.
     *
     * # Example
     * ```javascript
     * const assetCurveTree = await client.getAssetCurveTree();
     * const blockNumber = await assetCurveTree.getLastBlockNumber();
     * if (blockNumber === null) throw new Error("the tree has no root yet");
     * const leafIndex = assetState.leafIndex();
     * const builder = new AssetLeafPathBuilder(leafIndex, height, blockNumber);
     * ```
     */
    constructor(leafIndex: bigint, height: number, blockNumber: number);
    /**
     * The SCALE-encoded locations of the inner nodes the path needs, to read from the chain and
     * pass to `setNodeAtIndex` by their index in this array.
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
     * * `InvalidInput` if `leafIndex` isn't a `bigint` from 0 to 2^64 - 1 (nothing is coerced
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
     * * `locationIndex` - The index in the `nodeLocations()` array, an integer `number`
     * * `node` - The SCALE-encoded inner node, as a `Uint8Array` or a hex string (`0x`, `0X` or no
     *   prefix), or `null`/`undefined` to remove it
     *
     * # Errors
     * * `InvalidInput` if `locationIndex` isn't an integer `number` from 0 to 2^32 - 1, or is
     *   not less than the length of `nodeLocations()`.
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
 * const mintingProof = accountState.assetMintingProof(keys, path, did, 1000000n);
 * const results = await issuer.mintAsset(mintingProof);
 * accountState.commitPendingState(results.leafIndex(), results.commitment());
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
     * * `InvalidInput` if `bytes` isn't a `Uint8Array`.
     * * `DecodeFailed` if the bytes don't decode, or decode to an invalid value (such as a
     *   key that isn't a valid point).
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): AssetMintingProof;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if `hex` isn't a string, or isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): AssetMintingProof;
    /**
     * Gets the settlement leg this proof is for, which is none: `undefined`, since a
     * minting proof is for no leg. The leg proofs' `legRef()` returns a `LegRef`
     * `{ settlementRef, legId }`.
     */
    legRef(): undefined;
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
 * This type contains the Asset ID, the encryption public keys of the asset's auditors and
 * mediators, the mediators' account public keys, and whether the asset is frozen. Settlement legs
 * are encrypted to these keys, so that the mediators and auditors can decrypt them.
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
     * The Asset ID.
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
     * * `InvalidInput` if `bytes` isn't a `Uint8Array`.
     * * `DecodeFailed` if the bytes don't decode, or decode to an invalid value (such as a
     *   key that isn't a valid point).
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): AssetState;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if `hex` isn't a string, or isn't hex.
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
     * It is the Asset ID, as a `bigint`: the chain inserts each asset at the leaf of its ID. Pass
     * it to `AssetCurveTree.getLeafPathAndRoot` for a settlement's asset path.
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
     * The number of the asset's mediators (their account public keys).
     *
     * # Example
     * ```javascript
     * console.log('Mediators:', assetState.mediatorCount());
     * ```
     */
    mediatorCount(): number;
    /**
     * Returns the position of the mediator account key `affirmationKey` among the asset's
     * mediators, or `undefined` if it isn't one of them.
     *
     * The mediators are a set, in the chain's order, so this is the index the chain checks a
     * mediator affirmation against on a leg of this asset whose asset ID is revealed, while
     * the asset's mediators are these. An instant settlement's legs take the asset's mediators
     * when it executes: pass this index of the asset's current state to
     * `AccountKeys.revealedAssetMediatorAffirmationProof`. A settlement on chain keeps the
     * mediators it was created with: use the client build's `getLegMediatorIndex` for it.
     *
     * # Arguments
     * * `affirmationKey` - The mediator's account public key, as an `AccountPublicKeyLike`.
     *
     * # Errors
     * * `InvalidInput` if `affirmationKey` is not an account public key form, the message
     *   prefixed `Invalid affirmationKey: `, or if its position is over 255, the largest
     *   mediator index.
     * * `DecodeFailed` if `affirmationKey` is not a valid key.
     *
     * # Example
     * ```javascript
     * const assetState = await client.getAssetState(assetId);
     * const mediatorIndex = assetState.mediatorIndex(mediatorKeys.publicKeys().accountPublicKey());
     * ```
     */
    mediatorIndex(affirmationKey: AccountPublicKeyLike): number | undefined;
    /**
     * Creates a new asset state from the chain's `confidentialAssets.keys(assetId)` and
     * `confidentialAssets.assetFrozen(assetId)` values.
     *
     * # Arguments
     * * `assetId` - The Asset ID, an integer `number` from 0 to 2^32 - 1.
     * * `assetKeys` - An `AssetKeysLike`: the SCALE-encoded `AssetKeys` as a hex string, a
     *   `Uint8Array`, an `ArrayBuffer` or a Polkadot.js `Codec` (the chain's `Keys` value, such
     *   as `keys.unwrap()`), or a plain object `{ encKeys, mediators }` (or `enc_keys`, the
     *   chain's name) where `encKeys` are the auditor and mediator encryption public keys
     *   (`EncryptionPublicKeyLike`) and `mediators` the mediator account public keys
     *   (`AccountPublicKeyLike`). A number array is not bytes: it is `InvalidInput`.
     * * `frozen` - Whether the asset is frozen: `true` or `false`. `null` or `undefined` means
     *   `false`. Pass a boolean, such as the chain's `assetFrozen(assetId).isSome`, not the
     *   Codec itself.
     *
     * # Errors
     * * `InvalidInput` if `assetId` isn't an integer `number` from 0 to 2^32 - 1.
     * * `DecodeFailed` if the bytes don't decode, or any key isn't a point on the curve or is the
     *   identity, and `TrailingBytes` if the bytes have data after the keys.
     * * In the object form, a key that doesn't parse throws what it throws on its own (same
     *   code), its message prefixed `Invalid encKeys[0]: `; a field that is missing or isn't an
     *   array, or both `encKeys` and `enc_keys`, is `InvalidInput`.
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
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
    /**
     * The asset state as a JSON string, for debugging.
     *
     * # Errors
     * * `Internal` if serialization fails, which indicates a bug.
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
     * * `InvalidInput` if `bytes` isn't a `Uint8Array`.
     * * `DecodeFailed` if the bytes don't decode, or decode to an invalid value (such as a
     *   key that isn't a valid point).
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): AssetTreeRoot;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if `hex` isn't a string, or isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): AssetTreeRoot;
    /**
     * Serializes the value to its SCALE encoding.
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
}

/**
 * Account asset registration proofs in the form the chain's
 * `confidentialAssets.registerAccountAssets` extrinsic takes.
 *
 * `AccountAssetRegistration.batchedProof()` gives one holding a single proof, to submit with
 * Polkadot.js; a client signer makes this wrapping itself. This API has
 * no way to combine several registrations into one.
 *
 * # Example
 * ```javascript
 * const batchedProof = registration.batchedProof();
 * await api.tx.confidentialAssets
 *   .registerAccountAssets(batchedProof.toHex())
 *   .signAndSend(account);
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
     * * `InvalidInput` if `bytes` isn't a `Uint8Array`.
     * * `DecodeFailed` if the bytes don't decode, or decode to an invalid value (such as a
     *   key that isn't a valid point).
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): BatchedAccountAssetRegistrationProof;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if `hex` isn't a string, or isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): BatchedAccountAssetRegistrationProof;
    /**
     * The registration proofs in the batch, in order.
     */
    proofs(): AccountAssetRegistrationProof[];
    /**
     * Serializes the value to its SCALE encoding.
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
}

/**
 * Fee account registration proofs in the form the chain's
 * `confidentialAssets.registerFeeAccounts` extrinsic takes.
 *
 * `FeeAccountRegistration.batchedProof()` gives one holding a single proof, to submit with
 * Polkadot.js; `merge` combines several registrations into one batch.
 *
 * # Example
 * ```javascript
 * const batchedProof = registration.batchedProof();
 * await api.tx.confidentialAssets
 *   .registerFeeAccounts(batchedProof.toHex())
 *   .signAndSend(account);
 * ```
 */
export class BatchedFeeAccountRegistrationProof {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Deserializes a value from its SCALE encoding, as produced by `toBytes()`.
     *
     * # Errors
     * * `InvalidInput` if `bytes` isn't a `Uint8Array`.
     * * `DecodeFailed` if the bytes don't decode, or decode to an invalid value (such as a
     *   key that isn't a valid point).
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): BatchedFeeAccountRegistrationProof;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if `hex` isn't a string, or isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): BatchedFeeAccountRegistrationProof;
    /**
     * Whether the batch holds no registration proofs.
     */
    isEmpty(): boolean;
    /**
     * The number of registration proofs in the batch.
     */
    len(): number;
    /**
     * Merges batched fee account registration proofs into one batch.
     *
     * # Arguments
     * * `batches` - An array of `BatchedFeeAccountRegistrationProof`s.
     *
     * # Errors
     * * Throws `InvalidInput` if `batches` isn't an array of batched fee account registration
     *   proofs, is empty, or holds more proofs than the chain accepts in one batch.
     */
    static merge(batches: BatchedFeeAccountRegistrationProof[]): BatchedFeeAccountRegistrationProof;
    /**
     * The registration proofs in the batch, in order.
     */
    proofs(): FeeAccountRegistrationProof[];
    /**
     * Serializes the value to its SCALE encoding.
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
}

/**
 * Batched fee account top-up proofs in the form the chain's
 * `confidentialAssets.topupFeeAccounts` extrinsic takes, all against one fee tree root block.
 *
 * `FeeAccountState.topupProof()` gives one holding a single proof; `merge` combines several
 * built from paths at the same block.
 */
export class BatchedFeeAccountTopupProof {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Deserializes a value from its SCALE encoding, as produced by `toBytes()`.
     *
     * # Errors
     * * `InvalidInput` if `bytes` isn't a `Uint8Array`.
     * * `DecodeFailed` if the bytes don't decode, or decode to an invalid value (such as a
     *   key that isn't a valid point).
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): BatchedFeeAccountTopupProof;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if `hex` isn't a string, or isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): BatchedFeeAccountTopupProof;
    /**
     * Whether the batch holds no top-up proofs.
     */
    isEmpty(): boolean;
    /**
     * The number of top-up proofs in the batch.
     */
    len(): number;
    /**
     * Merges batched top-up proofs built from paths at one root block into one batch.
     *
     * # Arguments
     * * `batches` - An array of `BatchedFeeAccountTopupProof`s, each built from a path at the
     *   same root block.
     *
     * # Errors
     * * Throws `InvalidInput` if `batches` isn't an array of batched top-up proofs, is empty,
     *   mixes root blocks, or holds more proofs than the chain accepts in one batch.
     */
    static merge(batches: BatchedFeeAccountTopupProof[]): BatchedFeeAccountTopupProof;
    /**
     * The fee tree root block every proof in the batch was built against.
     */
    rootBlock(): number;
    /**
     * Serializes the value to its SCALE encoding.
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
}

/**
 * A batch of proofs, submitted as one transaction and paid for by a fee payment.
 *
 * Build one with `BatchedProofsBuilder`, adding each proof with an `add*` method.
 */
export class BatchedProofs {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Deserializes a value from its SCALE encoding, as produced by `toBytes()`.
     *
     * # Errors
     * * `InvalidInput` if `bytes` isn't a `Uint8Array`.
     * * `DecodeFailed` if the bytes don't decode, or decode to an invalid value (such as a
     *   key that isn't a valid point).
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): BatchedProofs;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if `hex` isn't a string, or isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): BatchedProofs;
    /**
     * Whether the batch holds no proofs.
     */
    isEmpty(): boolean;
    /**
     * The number of proofs in the batch.
     */
    len(): number;
    /**
     * Serializes the value to its SCALE encoding.
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
}

/**
 * Builds a `BatchedProofs`: add each proof to submit with an `add*` method, then `build()`.
 *
 * Every proof must have been built for the transaction's context: with no `submitter`, with an
 * `AccountIdLike` submitter for a batch the signer submits (`submitBatchedProofs`), or with the
 * fee state's `RelayerContext` as submitter for a relayer batch.
 */
export class BatchedProofsBuilder {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Adds an instant receiver affirmation proof.
     *
     * # Arguments
     * * `legCount` - The settlement's leg count, which the chain checks; omitted means the
     *   worst case for the fee.
     */
    addInstantReceiverAffirmation(proof: InstantReceiverAffirmationProof, legCount?: number | null): void;
    /**
     * Adds an instant sender affirmation proof.
     *
     * # Arguments
     * * `legCount` - The settlement's leg count, which the chain checks; omitted means the
     *   worst case for the fee.
     */
    addInstantSenderAffirmation(proof: InstantSenderAffirmationProof, legCount?: number | null): void;
    /**
     * Adds an instant settlement proof built for its submitter.
     */
    addInstantSettlement(proof: InstantSettlementProof): void;
    /**
     * Adds a mediator affirmation proof.
     *
     * # Arguments
     * * `legCount` - The settlement's leg count, which the chain checks; omitted means the
     *   worst case for the fee.
     */
    addMediatorAffirmation(proof: MediatorAffirmationProof, legCount?: number | null): void;
    /**
     * Adds a receiver affirmation proof. Build it with the batch's context as its `submitter`.
     */
    addReceiverAffirmation(proof: ReceiverAffirmationProof): void;
    /**
     * Adds a receiver claim proof.
     *
     * # Arguments
     * * `legCount` - The settlement's leg count, which the chain checks; omitted means the
     *   worst case for the fee.
     */
    addReceiverClaim(proof: ReceiverClaimProof, legCount?: number | null): void;
    /**
     * Adds a receiver revert affirmation proof.
     *
     * # Arguments
     * * `legCount` - The settlement's leg count, which the chain checks; omitted means the
     *   worst case for the fee.
     */
    addReceiverRevertAffirmation(proof: ReceiverRevertAffirmationProof, legCount?: number | null): void;
    /**
     * Adds a sender affirmation proof. Build it with the batch's context as its `submitter`.
     */
    addSenderAffirmation(proof: SenderAffirmationProof): void;
    /**
     * Adds a sender counter update proof.
     *
     * # Arguments
     * * `legCount` - The settlement's leg count, which the chain checks; omitted means the
     *   worst case for the fee.
     */
    addSenderCounterUpdate(proof: SenderCounterUpdateProof, legCount?: number | null): void;
    /**
     * Adds a sender revert affirmation proof.
     *
     * # Arguments
     * * `legCount` - The settlement's leg count, which the chain checks; omitted means the
     *   worst case for the fee.
     */
    addSenderRevertAffirmation(proof: SenderRevertAffirmationProof, legCount?: number | null): void;
    /**
     * Adds a settlement proof. Build its proofs with the batch's context as their `submitter`.
     */
    addSettlement(proof: SettlementProof): void;
    /**
     * The batched proofs collected so far. Building empties the builder.
     */
    build(): BatchedProofs;
    /**
     * An empty builder.
     */
    constructor();
}

/**
 * A settlement proof with its legs' sender and receiver affirmations, for the chain's
 * `batchedSettlement` extrinsic: creating the settlement and affirming its legs in one
 * transaction.
 *
 * Built by `BatchedSettlementProofBuilder`.
 */
export class BatchedSettlementProof {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Deserializes a value from its SCALE encoding, as produced by `toBytes()`.
     *
     * # Errors
     * * `InvalidInput` if `bytes` isn't a `Uint8Array`.
     * * `DecodeFailed` if the bytes don't decode, or decode to an invalid value (such as a
     *   key that isn't a valid point).
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): BatchedSettlementProof;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if `hex` isn't a string, or isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): BatchedSettlementProof;
    /**
     * The settlement proof inside the batch.
     */
    settlement(): SettlementProof;
    /**
     * Serializes the value to its SCALE encoding.
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
}

/**
 * Builds a `BatchedSettlementProof` for `settlement`: add each leg's sender and receiver
 * affirmations with `addSenderAffirmation` / `addReceiverAffirmation`, then `build()`.
 *
 * Each affirmation is placed by its leg reference, as `InstantSettlementProofBuilder` places
 * its proofs, and must have been built for the transaction's context (its `submitter`). The
 * settlement proof itself must also have been built with `build(submitter)` for the same
 * submitter, as the chain checks it under the batch's context.
 */
export class BatchedSettlementProofBuilder {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Adds a leg's receiver affirmation. The leg is the one the proof is for (its `legRef()`).
     *
     * # Errors
     * * `InvalidInput` if the proof is for a leg of another settlement or one this settlement
     *   doesn't have, or the leg's receiver affirmation is already added.
     */
    addReceiverAffirmation(proof: ReceiverAffirmationProof): void;
    /**
     * Adds a leg's sender affirmation. The leg is the one the proof is for (its `legRef()`).
     *
     * # Errors
     * * `InvalidInput` if the proof is for a leg of another settlement or one this settlement
     *   doesn't have, or the leg's sender affirmation is already added.
     */
    addSenderAffirmation(proof: SenderAffirmationProof): void;
    /**
     * Builds the `BatchedSettlementProof` with every leg's affirmations added so far. The
     * builder is not consumed.
     */
    build(): BatchedSettlementProof;
    /**
     * Starts a batch for `settlement`. The builder keeps a copy: `settlement` stays usable.
     */
    constructor(settlement: SettlementProof);
}

/**
 * One account state update, decoded from a chain event: the fields its leaf insertion carries.
 *
 * `commitPendingState(leafIndex, commitment)` consumes the first two; `action` is the update
 * the event records, for matching one update out of several.
 */
export class DecodedAccountStateUpdate {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * The update this element records, as a `Uint8Array`: its SCALE encoding as the chain's
     * `AccountStateUpdateAction`, the `action` argument of the constructor.
     */
    action(): Uint8Array;
    /**
     * This update's commitment, as `0x` + the lowercase hex of its 32-byte SCALE encoding:
     * pass it with `leafIndex()` to `commitPendingState`.
     */
    commitment(): string;
    /**
     * The leaf this update inserted, a `bigint`.
     */
    leafIndex(): bigint;
    /**
     * One decoded account state update, from its event fields.
     *
     * # Arguments
     * * `leafIndex` - The leaf the update inserted, a `bigint`.
     * * `commitment` - That leaf's commitment, as `BytesLike` (32 bytes).
     * * `action` - The update the event records, as `BytesLike`: its SCALE encoding as the
     *   chain's `AccountStateUpdateAction` (with Polkadot.js, the event field's `toU8a()`).
     *
     * # Errors
     * * Throws `InvalidInput` if `leafIndex` isn't a `bigint` from 0 to 2^64 - 1, or
     *   `commitment` or `action` isn't bytes.
     * * Throws `DecodeFailed` if `commitment` or `action` isn't exactly one value.
     *
     * # Example
     * ```javascript
     * const update = new DecodedAccountStateUpdate(leafIndex, commitment, action.toU8a());
     * ```
     */
    constructor(leafIndex: bigint, commitment: BytesLike, action: BytesLike);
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
    /**
     * Generates a proof distributing this key pair's secret key to `recipients`, for the
     * chain's `distributeEncryptionKey` extrinsic. Each recipient decrypts its share with
     * `KeyDistributionProof.decrypt`. The chain verifies the proof against the caller's DID
     * and rejects a key that is already registered, so pass the DID the proof is submitted
     * under and a key from an account index that was never registered (such as
     * `deriveAccountKeys(i).encryptionKeyPair()` for an `i` never passed to
     * `registerAccounts`).
     *
     * # Arguments
     * * `recipients` - The recipients' encryption public keys, an array of at most 4
     *   `EncryptionPublicKeyLike`s.
     * * `did` - The DID the proof is submitted under, a `DidLike`. The chain binds the proof
     *   to it.
     *
     * # Errors
     * * Throws `InvalidInput` if `recipients` isn't an array of encryption public keys, has
     *   more than 4 entries, or `did` isn't 32 bytes.
     * * Throws `ProofFailed` if proof generation fails.
     *
     * # Example
     * ```javascript
     * const proof = encKeyPair.distributeEncryptionKey([recipientKey], myDid);
     * ```
     */
    distributeEncryptionKey(recipients: EncryptionPublicKeyLike[], did: DidLike): KeyDistributionProof;
    /**
     * Recovers the account asset state that `proof` registered, as the asset's trustee.
     * Decrypts the escrowed `rho` and `randomness` with this key pair's secret key and checks
     * that, with `did` as the registering identity, they open the proof's state commitment.
     * Doesn't verify `proof`: take it from a registration the chain accepted.
     *
     * The first call in a fresh instance blocks for about a second building the decryption
     * table. Later calls reuse it and block for about a quarter of a second. In a browser,
     * run it in a Web Worker.
     *
     * # Errors
     * * Throws `InvalidInput` if `did` isn't 32 bytes as a `Uint8Array` or hex, or `proof` has
     *   no trustee escrow.
     * * Throws `DecryptFailed` if the escrow isn't to this key pair.
     * * Throws `CommitmentMismatch` if the recovered state doesn't open the proof's commitment,
     *   as with a wrong `did`.
     * * Throws `DecodeFailed` if the proof's escrow or account keys don't decode.
     */
    recoverAccountAssetState(proof: AccountAssetRegistrationProof, did: DidLike): TrusteeRecovery;
}

/**
 * A zero-knowledge proof registering encryption keys under an identity, for the chain's
 * `registerEncryptionKeys` extrinsic.
 *
 * This proof demonstrates ownership of the encryption keys without revealing the secret keys.
 */
export class EncryptionKeyRegistrationProof {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Deserializes a value from its SCALE encoding, as produced by `toBytes()`.
     *
     * # Errors
     * * `InvalidInput` if `bytes` isn't a `Uint8Array`.
     * * `DecodeFailed` if the bytes don't decode, or decode to an invalid value (such as a
     *   key that isn't a valid point).
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): EncryptionKeyRegistrationProof;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if `hex` isn't a string, or isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): EncryptionKeyRegistrationProof;
    /**
     * The encryption keys the proof registers, in order.
     */
    keys(): EncryptionPublicKey[];
    /**
     * Serializes the value to its SCALE encoding.
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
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
     * * `InvalidInput` if `bytes` isn't a `Uint8Array`.
     * * `DecodeFailed` if the bytes don't decode, or decode to an invalid value (such as a
     *   key that isn't a valid point).
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): EncryptionPublicKey;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if `hex` isn't a string, or isn't hex.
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
     * # Errors
     * * `InvalidInput` if the input is none of these forms: a number, an array, an
     *   `AccountPublicKey` or `AccountPublicKeys`, an object whose getter or `toU8a()` throws,
     *   or a string that isn't hex.
     * * `DecodeFailed` if the bytes are not one key, not a point on the curve, or the identity,
     *   and `TrailingBytes` if data follows the key.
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
     * * `InvalidInput` if `bytes` isn't a `Uint8Array`.
     * * `DecodeFailed` if the bytes don't decode, or decode to an invalid value (such as a
     *   key that isn't a valid point).
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): FeeAccountLeafPathAndRoot;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if `hex` isn't a string, or isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): FeeAccountLeafPathAndRoot;
    /**
     * The block of the fee account tree root this path ends at, read from the path (no request to
     * the node). A proof built from it is against this block's root.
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
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
}

/**
 * Fee account leaf path builder.
 *
 * A utility for incrementally building curve tree paths for fee accounts in the fee account
 * curve tree. This builder helps you construct paths by querying on-chain data (leaves, inner
 * nodes, and roots) and assembling them into a complete `FeeAccountLeafPathAndRoot`, the path
 * `FeeAccountState.topupProof()` and `FeeAccountState.feePaymentProof()` take.
 *
 * The workflow is identical to `AccountLeafPathBuilder` but operates on the fee account tree
 * instead of the account tree.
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
 * const feeAccountCurveTree = await client.getFeeAccountCurveTree();
 * const blockNumber = await feeAccountCurveTree.getLastBlockNumber();
 * if (blockNumber === null) throw new Error("the tree has no root yet");
 * const leafIndex = feeState.leafIndex();
 * const height = await client.getFeeAccountTreeHeight(blockNumber);
 *
 * // Create the builder
 * const builder = new FeeAccountLeafPathBuilder(leafIndex, height, blockNumber);
 *
 * // Query and set leaves
 * for (const i of builder.leafIndices()) {
 *   builder.setLeaf(i, leafAt(i));
 * }
 *
 * // Query and set inner nodes
 * const nodeLocations = builder.nodeLocations();
 * for (let i = 0; i < nodeLocations.length; i++) {
 *   builder.setNodeAtIndex(i, nodeAt(nodeLocations[i]));
 * }
 *
 * // Query and set root
 * builder.setRoot(rootAt(blockNumber));
 *
 * // Build the path
 * const pathAndRoot = builder.buildLeafPathWithRoot();
 * ```
 */
export class FeeAccountLeafPathBuilder {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Builds the fee account leaf path with the root included.
     *
     * Constructs the complete curve tree path from the target leaf to the root, including the root
     * value. This is used when generating zero-knowledge proofs about fee account states
     * (`FeeAccountState.topupProof()`, `FeeAccountState.feePaymentProof()`).
     *
     * # Errors
     * * `InvalidInput` if the root isn't set, or the path can't be built from the leaves and
     *   nodes set, for example when a node it needs is missing (`Failed to build fee account leaf
     *   path and root: ...`).
     */
    buildLeafPathWithRoot(): FeeAccountLeafPathAndRoot;
    /**
     * Returns the `L` parameter of the fee account tree: 64.
     */
    l(): number;
    /**
     * The indices of the leaves the path needs: the target leaf and its siblings.
     */
    leafIndices(): BigUint64Array;
    /**
     * Returns the `M` parameter of the fee account tree: 1.
     */
    m(): number;
    /**
     * One past the last leaf index the path needs (exclusive): read the leaves `i` with
     * `minLeafIndex() <= i < maxLeafIndex()`.
     */
    maxLeafIndex(): bigint;
    /**
     * The first leaf index the path needs (inclusive). With `maxLeafIndex()`, which is
     * exclusive, it gives the range of leaves to read.
     */
    minLeafIndex(): bigint;
    /**
     * Creates a new fee account leaf path builder.
     *
     * # Arguments
     * * `leafIndex` - The index of the target leaf in the tree, a `bigint` (typically from fee
     *   state)
     * * `height` - The height of the fee account tree at `blockNumber`: read it with
     *   the client build's `getFeeAccountTreeHeight(blockNumber)`, or from the chain's
     *   `confidentialAssets.feeAccountCurveTreeHeight` storage item at that block. The chain
     *   grows the tree as it fills, so don't hard-code it.
     * * `blockNumber` - The block number at which to build the path
     *
     * # Errors
     * * `InvalidInput` if `leafIndex` isn't a `bigint` from 0 to 2^64 - 1 (nothing is coerced
     *   or wrapped: `-1n`, `0` and `"0"` all throw), if `height` isn't an integer `number` from
     *   0 to 255, or if `blockNumber` isn't an integer `number` from 0 to 2^32 - 1.
     */
    constructor(leafIndex: bigint, height: number, blockNumber: number);
    /**
     * The SCALE-encoded locations of the inner nodes the path needs, to read from the chain and
     * pass to `setNodeAtIndex` by their index in this array.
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
     * * `InvalidInput` if `leafIndex` isn't a `bigint` from 0 to 2^64 - 1 (nothing is coerced
     *   or wrapped: `-1n`, `0` and `"0"` all throw).
     * * `InvalidInput` if the leaf is not a `Uint8Array`, a hex string, `null` or `undefined`
     *   (a number or an array is not coerced).
     * * `DecodeFailed` if the leaf data cannot be decoded, or `TrailingBytes` if data follows it.
     */
    setLeaf(leafIndex: bigint, leaf?: BytesLike | null): void;
    /**
     * Sets an inner node at the specified location index.
     *
     * The location index corresponds to the position in the array returned by `nodeLocations()`.
     *
     * # Arguments
     * * `locationIndex` - The index in the `nodeLocations()` array, an integer `number`
     * * `node` - The SCALE-encoded inner node, as a `Uint8Array` or a hex string (`0x`, `0X` or no
     *   prefix), or `null`/`undefined` to remove it
     *
     * # Errors
     * * `InvalidInput` if `locationIndex` isn't an integer `number` from 0 to 2^32 - 1, or is
     *   not less than the length of `nodeLocations()`.
     * * `InvalidInput` if the node is not a `Uint8Array`, a hex string, `null` or `undefined`
     *   (a number or an array is not coerced).
     * * `DecodeFailed` if the node data cannot be decoded, or `TrailingBytes` if data follows it.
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
     */
    setRoot(root: BytesLike): void;
}

/**
 * A fee account registration proof and the fee state it registers.
 *
 * This is returned by `AccountKeys.feeAccountRegistration()` and provides everything needed to
 * register the fee account on-chain and track its state locally.
 */
export class FeeAccountRegistration {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * The registration proof as a `BatchedFeeAccountRegistrationProof` holding this one proof:
     * the argument of the chain's `confidentialAssets.registerFeeAccounts` extrinsic, for
     * submitting with Polkadot.js (`toHex()`).
     *
     * # Example
     * ```javascript
     * const batchedProof = registration.batchedProof();
     * ```
     */
    batchedProof(): BatchedFeeAccountRegistrationProof;
    /**
     * Gets the resulting fee account state that should be tracked locally.
     *
     * After submitting the registration proof on-chain, record the leaf index from the
     * transaction results with `setLeafIndex()`. A registration has no pending state to commit.
     */
    feeAccountState(): FeeAccountState;
    /**
     * The registration proof. `batchedProof()` gives it as a one-proof batch for
     * `registerFeeAccounts`.
     */
    proof(): FeeAccountRegistrationProof;
}

/**
 * A zero-knowledge proof that registers a fee account with an initial balance.
 */
export class FeeAccountRegistrationProof {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * The initial balance the proof registers the fee account with, as a `bigint`.
     */
    amount(): bigint;
    /**
     * The registered fee state's commitment, as `0x` + the lowercase hex of its 32-byte SCALE
     * encoding.
     */
    commitment(): string;
    /**
     * Deserializes a value from its SCALE encoding, as produced by `toBytes()`.
     *
     * # Errors
     * * `InvalidInput` if `bytes` isn't a `Uint8Array`.
     * * `DecodeFailed` if the bytes don't decode, or decode to an invalid value (such as a
     *   key that isn't a valid point).
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): FeeAccountRegistrationProof;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if `hex` isn't a string, or isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): FeeAccountRegistrationProof;
    /**
     * Serializes the value to its SCALE encoding.
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
}

/**
 * An account's fee account state: its confidential fee balance for relayer payments, and the
 * proofs that top it up and pay from it.
 *
 * Like [`super::account::AccountAssetState`], a proof that changes it leaves
 * the new state pending: commit it with `commitPendingState` once the transaction lands, or
 * discard it with `discardPendingState`.
 *
 * # Example
 * ```javascript
 * const registration = keys.feeAccountRegistration(1000n, did);
 * const feeState = registration.feeAccountState();
 * feeState.setLeafIndex(feeLeafIndex);
 * ```
 */
export class FeeAccountState {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Replays one fee account state update observed on chain, and accepts it only if it
     * reproduces the leaf the chain inserted. On any error, nothing changes.
     *
     * # Arguments
     * * `transition` - A `FeeObservedTransition`, a plain object. Other properties are ignored.
     *   * `kind` - `"FeeAccountTopup"` or `"FeePayment"`.
     *   * `amount` - A `BalanceLike`: the amount the update moved. Required.
     *   * `newCommitment` - The leaf the update inserted, as a hex string (32 bytes), as
     *     `commitment()` returns it.
     *   * `leafIndex` - That leaf's index, a `bigint`.
     *
     * # Errors
     * * Throws `InvalidInput` if `transition` isn't a plain object, if a field has the wrong
     *   type, if `newCommitment` isn't hex, or if the amount would take the balance out of
     *   range.
     * * Throws `UnknownTransitionKind` for any other `kind`.
     * * Throws `DecodeFailed` if `newCommitment` is hex of a length other than 32 bytes.
     * * Throws `CommitmentMismatch` if the new state's commitment isn't `newCommitment`.
     */
    applyObservedTransition(transition: FeeObservedTransition): void;
    /**
     * The current state's confidential fee balance. A pending state's balance counts only once
     * it is committed.
     */
    balance(): bigint;
    /**
     * Commits the pending state change to the current state and sets the leaf index.
     *
     * Commits only if the pending state's commitment is `commitment`, the leaf the transaction
     * inserted. On any error the state, the pending state and the leaf index are left unchanged.
     *
     * # Arguments
     * * `leafIndex` - The new leaf index from the transaction results, a `bigint`.
     * * `commitment` - The leaf the transaction inserted, as a hex string (32 bytes), as
     *   `pendingCommitment()` returns it.
     *
     * # Errors
     * * Throws `InvalidInput` if `leafIndex` isn't a `bigint` from 0 to 2^64 - 1, or if
     *   `commitment` isn't a string of hex.
     * * Throws `DecodeFailed` if `commitment` is hex of a length other than 32 bytes.
     * * Throws `NoPendingState` if there is no pending state (use `setLeafIndex()` after
     *   registration).
     * * Throws `CommitmentMismatch` if the pending state's commitment isn't `commitment`.
     */
    commitPendingState(leafIndex: bigint, commitment: string): void;
    /**
     * Gets the commitment of the current fee state: the leaf the chain stores in the fee
     * account curve tree for it, as `0x` + the lowercase hex of its 32-byte SCALE encoding.
     *
     * # Errors
     * * Throws `Internal` if the state is corrupted and has no valid commitment.
     */
    commitment(): string;
    /**
     * Drops the pending state change, keeping the current state and the leaf index.
     *
     * # Returns
     * `true` if a pending state was dropped, `false` if there was none.
     */
    discardPendingState(): boolean;
    /**
     * Builds the fee payment proof that pays a relayer for a batch of proofs with this fee
     * account.
     *
     * The batch's proofs must have been built with `submitter` set to the `context` of the
     * current fee state (`relayerContext()`); a top-up or payment in between makes this throw.
     *
     * # Arguments
     * * `keys` - The fee account's keys.
     * * `path` - The curve tree path from the fee account leaf to the tree root.
     * * `batch` - The batched proofs the payment pays for, built by `BatchedProofsBuilder`.
     * * `amount` - The fee amount to pay, a `BalanceLike`.
     * * `relayer` - The relayer account that will submit the batch, an `AccountIdLike`.
     *   `null` is a broadcast payment anyone can submit.
     * * `context` - The `RelayerContext` the batch's proofs were built with.
     *
     * # Errors
     * * Throws `InvalidInput` if `amount` or `relayer` is malformed, or if `context` isn't
     *   this state's current relayer context.
     * * Throws `ProofFailed` if proof generation fails.
     */
    feePaymentProof(keys: AccountKeys, path: FeeAccountLeafPathAndRoot, batch: BatchedProofs, amount: BalanceLike, relayer: AccountIdLike | null, context: RelayerContext): FeePaymentWithBatchedProofs;
    /**
     * Deserializes a fee account state written by `toBytes()`.
     *
     * # Arguments
     * * `bytes` - A `Uint8Array` from `toBytes()`.
     *
     * # Errors
     * * `UnsupportedStateVersion` if the bytes aren't a fee account state saved by this library
     *   or carry an unknown format version. Run state recovery instead
     *   (`AccountKeys.deriveFeeAccountState` and `upcomingNullifiers`, then
     *   `applyObservedTransition`, as in `docs/RECOVERY.md`).
     * * `DecodeFailed` if the bytes are corrupted or truncated.
     * * `TrailingBytes` if data follows the state.
     */
    static fromBytes(bytes: Uint8Array): FeeAccountState;
    /**
     * Whether there is a pending state change that hasn't been committed yet.
     */
    hasPendingState(): boolean;
    /**
     * Gets the leaf index of this fee account in the fee account curve tree. It is `undefined`
     * until `setLeafIndex` or `commitPendingState` sets it.
     */
    leafIndex(): bigint | undefined;
    /**
     * Gets the nullifier of the current fee state: the value the chain records when a proof
     * spends this state, as `0x` + the lowercase hex of its 32-byte SCALE encoding.
     *
     * # Errors
     * * Throws `Internal` if the state is corrupted and has no valid nullifier.
     */
    nullifier(): string;
    /**
     * Gets the commitment of the pending state, encoded as by `commitment()`, or `undefined` if
     * there is no pending state.
     *
     * # Errors
     * * Throws `Internal` if the pending state is corrupted and has no valid commitment.
     */
    pendingCommitment(): string | undefined;
    /**
     * The relayer batch context of the current fee state, to build a relayer batch's proofs
     * with: pass it as each proof's `submitter`, then pay for the batch with `feePaymentProof`.
     *
     * # Errors
     * * Throws `Internal` if the state is corrupted and has no valid nullifier.
     */
    relayerContext(): RelayerContext;
    /**
     * Sets the leaf index without touching the pending state.
     *
     * Use it after registering the fee account: a registration state has no pending state to
     * commit, so `commitPendingState()` would throw.
     *
     * # Arguments
     * * `leafIndex` - The leaf index from the transaction results, a `bigint` from 0 to
     *   2^64 - 1.
     *
     * # Errors
     * * Throws `InvalidInput` if `leafIndex` isn't a `bigint` from 0 to 2^64 - 1. The leaf index
     *   is left unchanged.
     */
    setLeafIndex(leafIndex: bigint): void;
    /**
     * Serializes the fee account state, so it can be stored off-chain and restored later with
     * `fromBytes()`.
     *
     * The bytes are versioned: the 4-byte magic `DWFS`, a 1-byte format version (currently 1),
     * then the SCALE-encoded state and leaf index.
     */
    toBytes(): Uint8Array;
    /**
     * Builds a top-up proof for this fee account, as a one-proof
     * `BatchedFeeAccountTopupProof`, or merged with others from the same root block by
     * `BatchedFeeAccountTopupProof.merge()`.
     *
     * The proof is built for the caller's DID as its context, as the chain verifies top-ups.
     *
     * # Arguments
     * * `keys` - The fee account's keys.
     * * `path` - The curve tree path from the fee account leaf to the tree root.
     * * `amount` - The amount to add, a `BalanceLike`.
     * * `did` - The identity ID of the account paying for the top-up transaction.
     *
     * # Errors
     * * Throws `InvalidInput` if `amount` or `did` is malformed.
     * * Throws `ProofFailed` if proof generation fails.
     */
    topupProof(keys: AccountKeys, path: FeeAccountLeafPathAndRoot, amount: BalanceLike, did: DidLike): BatchedFeeAccountTopupProof;
    /**
     * Computes the nullifiers of this state and of the states after it: entry `i` is the
     * nullifier of the state after `i` more state changes. Entry 0 is `nullifier()`.
     *
     * # Arguments
     * * `count` - How many nullifiers to compute: a number that is an integer from 1 to 256.
     *
     * # Errors
     * * Throws `InvalidInput` if `count` isn't a number that is an integer from 1 to 256.
     */
    upcomingNullifiers(count: number): string[];
}

/**
 * A fee payment proof and the batch it pays for.
 */
export class FeePaymentWithBatchedProofs {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * The fee amount the payment pays the relayer, as a `bigint`.
     */
    amount(): bigint;
    /**
     * The batched proofs the payment pays for.
     */
    batchedProofs(): BatchedProofs;
    /**
     * Deserializes a value from its SCALE encoding, as produced by `toBytes()`.
     *
     * # Errors
     * * `InvalidInput` if `bytes` isn't a `Uint8Array`.
     * * `DecodeFailed` if the bytes don't decode, or decode to an invalid value (such as a
     *   key that isn't a valid point).
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): FeePaymentWithBatchedProofs;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if `hex` isn't a string, or isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): FeePaymentWithBatchedProofs;
    /**
     * Whether anyone can submit this payment (a broadcast payment, built with no `relayer`).
     */
    isBroadcast(): boolean;
    /**
     * The nullifier of the fee state the payment spends, as `0x` + the lowercase hex of its
     * 32-byte SCALE encoding.
     */
    nullifier(): string;
    /**
     * The fee tree root block the payment was built against.
     */
    rootBlock(): number;
    /**
     * Serializes the value to its SCALE encoding.
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
    /**
     * The commitment of the fee state after the payment, as `0x` + the lowercase hex of its
     * 32-byte SCALE encoding.
     */
    updatedCommitment(): string;
}

/**
 * Zero-knowledge proof that the receiver affirms a settlement leg and receives its amount at
 * once.
 *
 * Built by `AccountAssetState.instantReceiverAffirmationProof()`. The receiver's balance goes up
 * by the leg amount and its pending transaction counter is unchanged: no `receiverClaimProof()`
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
 * The library can't see the settlement, so a refused affirmation still builds a proof: discard
 * its pending state if the chain refuses the transaction (README "Pending state"). See
 * `AccountAssetState.instantReceiverAffirmationProof()`.
 *
 * Built with a `submitter`, it is instead one leg's receiver affirmation in an
 * `InstantSettlementProof` (`InstantSettlementProofBuilder.addReceiverAffirmation()`), which
 * creates and settles the settlement in one transaction, with none of the conditions above.
 *
 * Submit it with the chain's `instantReceiverAffirmation` extrinsic, or as the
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
     * * `InvalidInput` if `bytes` isn't a `Uint8Array`.
     * * `DecodeFailed` if the bytes don't decode, or decode to an invalid value (such as a
     *   key that isn't a valid point).
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): InstantReceiverAffirmationProof;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if `hex` isn't a string, or isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): InstantReceiverAffirmationProof;
    /**
     * Gets the settlement leg this proof is for, `{ settlementRef, legId }`, in the form
     * the leg proof builders take as their `legRef`: `settlementRef` is `0x` + the
     * lowercase hex of the 32-byte settlement reference, and `legId` the leg's index in
     * the settlement.
     *
     * # Errors
     * * `Internal` if the object can't be built.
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
 * Built by `AccountAssetState.instantSenderAffirmationProof()`. The sender's balance goes down by
 * the leg amount and its pending transaction counter is unchanged: no
 * `senderCounterUpdateProof()` follows.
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
 * The library can't see the settlement, so a refused affirmation still builds a proof: discard
 * its pending state if the chain refuses the transaction (README "Pending state"). See
 * `AccountAssetState.instantSenderAffirmationProof()`.
 *
 * Built with a `submitter`, it is instead one leg's sender affirmation in an
 * `InstantSettlementProof` (`InstantSettlementProofBuilder.addSenderAffirmation()`), which
 * creates and settles the settlement in one transaction, with none of the conditions above.
 *
 * Submit it with the chain's `instantSenderAffirmation` extrinsic, or as the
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
     * * `InvalidInput` if `bytes` isn't a `Uint8Array`.
     * * `DecodeFailed` if the bytes don't decode, or decode to an invalid value (such as a
     *   key that isn't a valid point).
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): InstantSenderAffirmationProof;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if `hex` isn't a string, or isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): InstantSenderAffirmationProof;
    /**
     * Gets the settlement leg this proof is for, `{ settlementRef, legId }`, in the form
     * the leg proof builders take as their `legRef`: `settlementRef` is `0x` + the
     * lowercase hex of the 32-byte settlement reference, and `legId` the leg's index in
     * the settlement.
     *
     * # Errors
     * * `Internal` if the object can't be built.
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
 * A settlement bundled with every leg's sender, receiver and mediator affirmations, built by
 * `InstantSettlementProofBuilder`.
 *
 * Submit it with the chain's `executeInstantSettlement` extrinsic, or as the
 * `confidentialAssets.executeInstantSettlement` extrinsic with Polkadot.js (`proof.toHex()`),
 * signed by the account its proofs were built for.
 *
 * # Example
 * ```javascript
 * const proof = builder.build();
 * await api.tx.confidentialAssets
 *   .executeInstantSettlement(proof.toHex())
 *   .signAndSend(submitterAccount);
 * ```
 */
export class InstantSettlementProof {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Deserializes a value from its SCALE encoding, as produced by `toBytes()`.
     *
     * # Errors
     * * `InvalidInput` if `bytes` isn't a `Uint8Array`.
     * * `DecodeFailed` if the bytes don't decode, or decode to an invalid value (such as a
     *   key that isn't a valid point).
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): InstantSettlementProof;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if `hex` isn't a string, or isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): InstantSettlementProof;
    /**
     * The number of legs in the settlement.
     */
    legCount(): number;
    /**
     * Gets the settlement reference, as `SettlementProof.settlementRef()` gives it: `0x` + the
     * lowercase hex of its 32 bytes.
     */
    settlementRef(): string;
    /**
     * Serializes the value to its SCALE encoding.
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
}

/**
 * An `InstantSettlementProof`: a `SettlementProof` bundled with every leg's sender, receiver
 * and mediator affirmations. The chain's `executeInstantSettlement` extrinsic creates and
 * settles the settlement in one transaction. Submit it with Polkadot.js, or with a signer.
 *
 * Every proof in the bundle must be built for the account that signs the transaction, its
 * `submitter`. Build the settlement with `SettlementBuilder.build(submitter)`, each leg's
 * instant affirmations with `instantSenderAffirmationProof()` and
 * `instantReceiverAffirmationProof()`, and each mediator's accepting affirmation with
 * `mediatorAffirmationProof()`, each given the same `submitter`. The chain verifies them all
 * against the signing account and refuses the bundle (`InvalidProof`) if one was built for
 * another account or without a `submitter`. A proof does not record its submitter, so the
 * builder cannot check this. A signer that submits the bundle checks it for its account
 * first.
 * The `submitter` is an `AccountIdLike`: the account's SS58 address, such as a Polkadot.js
 * keyring pair's `address`, or its 32-byte account ID as a `Uint8Array` or hex.
 *
 * A proof submitted on its own, outside a bundle, is built without a `submitter` (leave it out,
 * or pass `null` or `undefined`): the chain refuses one built with a `submitter` there too.
 *
 * Each proof is placed by its own `legRef()`, so they can be added in any order, as each party
 * hands its proof over. The builder checks what it can see before anything is submitted: that
 * every proof is for a leg of this settlement, that every leg has its sender and receiver
 * affirmations, and that every mediator accepts, once.
 *
 * # Example
 * ```javascript
 * const submitter = signer.accountId();
 * const settlement = settlementBuilder.build(submitter);
 * const legRef = { settlementRef: settlement.settlementRef(), legId: 0 };
 * const leg = settlement.encryptedLegs().getLeg(0);
 *
 * const builder = new InstantSettlementProofBuilder(settlement);
 * builder.addSenderAffirmation(senderState.instantSenderAffirmationProof(
 *   senderKeys, senderPath, legRef, leg, { assetId }, submitter));
 * builder.addReceiverAffirmation(receiverState.instantReceiverAffirmationProof(
 *   receiverKeys, receiverPath, legRef, leg, { assetId }, submitter));
 * builder.addMediatorAffirmation(
 *   mediatorKeys.mediatorAffirmationProof(legRef, leg, true, { assetId }, submitter));
 *
 * const proof = builder.build();
 * await signer.verifyInstantSettlement(proof);
 * const result = await signer.executeInstantSettlement(proof);
 * ```
 */
export class InstantSettlementProofBuilder {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Adds a mediator's affirmation of a leg. The leg is the one the proof is for (its
     * `legRef()`). An instant settlement executes at once, so every mediator must accept:
     * `build()` refuses a rejection, and a second affirmation from the same mediator.
     *
     * # Errors
     * * `InvalidInput` if the proof is for a leg of another settlement or one this settlement
     *   doesn't have.
     *
     * # Example
     * ```javascript
     * builder.addMediatorAffirmation(
     *   mediatorKeys.mediatorAffirmationProof(legRef, leg, true, { assetId }, submitter));
     * ```
     */
    addMediatorAffirmation(proof: MediatorAffirmationProof): void;
    /**
     * Adds a leg's instant receiver affirmation. The leg is the one the proof is for (its
     * `legRef()`).
     *
     * # Errors
     * * `InvalidInput` if the proof is for a leg of another settlement or one this settlement
     *   doesn't have, or the leg's receiver affirmation is already added.
     *
     * # Example
     * ```javascript
     * builder.addReceiverAffirmation(receiverProof);
     * ```
     */
    addReceiverAffirmation(proof: InstantReceiverAffirmationProof): void;
    /**
     * Adds a leg's instant sender affirmation. The leg is the one the proof is for (its
     * `legRef()`).
     *
     * # Errors
     * * `InvalidInput` if the proof is for a leg of another settlement or one this settlement
     *   doesn't have, or the leg's sender affirmation is already added.
     *
     * # Example
     * ```javascript
     * builder.addSenderAffirmation(senderProof);
     * ```
     */
    addSenderAffirmation(proof: InstantSenderAffirmationProof): void;
    /**
     * Builds the `InstantSettlementProof` with DART's `InstantSettlementProofBuilder`. The
     * builder is not consumed.
     *
     * A leg with a hidden asset ID must have an affirmation from each of its mediators. A leg
     * whose asset ID is revealed takes its mediators from the asset on chain, which the builder
     * can't see: the chain refuses the bundle (`BatchedSettlementInvalidLegRefs`) unless it has
     * one from each of them. Its mediators affirm with `revealedAssetMediatorAffirmationProof`,
     * each at its `AssetState.mediatorIndex` in the asset's current state.
     *
     * # Errors
     * * `InvalidInput` if a leg's sender or receiver affirmation isn't added, a mediator
     *   affirmation rejects its leg or repeats a mediator's, a leg with a hidden asset ID lacks
     *   one of its mediators' affirmations, or the bundle has more legs or mediator
     *   affirmations than DART allows.
     * * `DecodeFailed` if a leg of the settlement can't be decoded.
     *
     * # Example
     * ```javascript
     * const proof = builder.build();
     * const result = await signer.executeInstantSettlement(proof);
     * ```
     */
    build(): InstantSettlementProof;
    /**
     * Starts a bundle for `settlement`, a `SettlementProof` built with the bundle's
     * `submitter`. The builder keeps a copy: `settlement` stays usable.
     */
    constructor(settlement: SettlementProof);
}

/**
 * A zero-knowledge proof distributing an encryption secret key to its recipients, for the
 * chain's `distributeEncryptionKey` extrinsic.
 *
 * Each recipient decrypts its share with its own encryption secret key.
 */
export class KeyDistributionProof {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Decrypts the distributed secret key with `keys`, a recipient's encryption key pair.
     * Returns the distributed key pair, whose public key is `publicKey()`.
     *
     * # Arguments
     * * `keys` - An `EncryptionKeyPair` whose public key is one of `recipients()`.
     *
     * # Errors
     * * Throws `InvalidInput` if `keys`' public key is not among `recipients()`.
     * * Throws `DecryptFailed` if the decrypted secret does not match `publicKey()`.
     *
     * # Example
     * ```javascript
     * const shared = proof.decrypt(recipientKeys);
     * ```
     */
    decrypt(keys: EncryptionKeyPair): EncryptionKeyPair;
    /**
     * Deserializes a value from its SCALE encoding, as produced by `toBytes()`.
     *
     * # Errors
     * * `InvalidInput` if `bytes` isn't a `Uint8Array`.
     * * `DecodeFailed` if the bytes don't decode, or decode to an invalid value (such as a
     *   key that isn't a valid point).
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): KeyDistributionProof;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if `hex` isn't a string, or isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): KeyDistributionProof;
    /**
     * The public key of the distributed secret key.
     */
    publicKey(): EncryptionPublicKey;
    /**
     * The recipients the secret key is distributed to, in the proof's order.
     */
    recipients(): EncryptionPublicKey[];
    /**
     * Serializes the value to its SCALE encoding.
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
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
     *   - JavaScript number that is a safe integer (e.g., `1000`)
     *   - JavaScript BigInt (e.g., `1000n`)
     *   - Decimal string (e.g., `"1000"`)
     *   - Hex string with 0x prefix (e.g., `"0x3e8"`)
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
     * The same seed and account always give the same keys.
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
     * * Throws `InvalidInput` if `seed` isn't a `Uint8Array`, or is shorter than 32 bytes
     *   (`Invalid master seed: ...`).
     */
    static fromBytes(seed: Uint8Array): MasterSeed;
    /**
     * Creates a MasterSeed from a BIP-39 mnemonic (English wordlist).
     *
     * The mnemonic and passphrase are NFKD-normalised and the mnemonic's whitespace is ignored,
     * per BIP-39. The 64-byte BIP-39 seed (PBKDF2-HMAC-SHA512, 2048 rounds) is the master seed.
     *
     * # Arguments
     * * `mnemonic` - A 12, 15, 18, 21 or 24-word mnemonic.
     * * `passphrase` - The optional BIP-39 passphrase. Defaults to the empty string.
     *
     * # Errors
     * * Throws `InvalidInput` if `mnemonic` or `passphrase` isn't a string (`passphrase` may also
     *   be `null` or `undefined`), or `mnemonic` isn't a valid mnemonic: a word isn't in the
     *   English wordlist, the word count is wrong, or the checksum doesn't match
     *   (`Invalid mnemonic: ...`).
     *
     * # Example
     * ```javascript
     * const masterSeed = MasterSeed.fromMnemonic(mnemonic, "optional passphrase");
     * ```
     */
    static fromMnemonic(mnemonic: string, passphrase?: string | null): MasterSeed;
    /**
     * The derivation path template, `m/44'/595'/{account}'/0/0`.
     */
    static readonly DART_KEY_PATH_TEMPLATE: string;
}

/**
 * Zero-knowledge proof that a mediator of a settlement leg accepts or rejects it.
 *
 * A mediator is a party the asset names, whose affirmation every leg of the asset needs before
 * the settlement executes; a rejection rejects the settlement. (An auditor only decrypts legs,
 * and affirms nothing.) The mediator builds this proof with
 * `AccountKeys.mediatorAffirmationProof()`, which decrypts the leg with its keys first.
 *
 * # Example
 * ```javascript
 * const proof = mediatorKeys.mediatorAffirmationProof(
 *   { settlementRef, legId },
 *   encryptedLeg,
 *   true, // accept
 *   { assetId },
 * );
 *
 * // Submit the affirmation
 * const blockHash = await mediator.mediatorAffirmation(proof);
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
     * * `InvalidInput` if `bytes` isn't a `Uint8Array`.
     * * `DecodeFailed` if the bytes don't decode, or decode to an invalid value (such as a
     *   key that isn't a valid point).
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): MediatorAffirmationProof;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if `hex` isn't a string, or isn't hex.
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
     * * `InvalidInput` if `bytes` isn't a `Uint8Array`.
     * * `DecodeFailed` if the bytes don't decode, or decode to an invalid value (such as a
     *   key that isn't a valid point).
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): ReceiverAffirmationProof;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if `hex` isn't a string, or isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): ReceiverAffirmationProof;
    /**
     * Gets the settlement leg this proof is for, `{ settlementRef, legId }`, in the form
     * the leg proof builders take as their `legRef`: `settlementRef` is `0x` + the
     * lowercase hex of the 32-byte settlement reference, and `legId` the leg's index in
     * the settlement.
     *
     * # Errors
     * * `Internal` if the object can't be built.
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
 * Once the settlement has executed (every party of every leg, mediators included, has
 * affirmed), the receiver generates this proof to claim the leg amount. This updates the
 * receiver's on-chain balance commitment. The proof is submitted via the `receiverClaim`
 * transaction.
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
     * * `InvalidInput` if `bytes` isn't a `Uint8Array`.
     * * `DecodeFailed` if the bytes don't decode, or decode to an invalid value (such as a
     *   key that isn't a valid point).
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): ReceiverClaimProof;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if `hex` isn't a string, or isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): ReceiverClaimProof;
    /**
     * Gets the settlement leg this proof is for, `{ settlementRef, legId }`, in the form
     * the leg proof builders take as their `legRef`: `settlementRef` is `0x` + the
     * lowercase hex of the 32-byte settlement reference, and `legId` the leg's index in
     * the settlement.
     *
     * # Errors
     * * `Internal` if the object can't be built.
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
 * `AccountAssetState.receiverRevertAffirmationProof()` and in the README's "Revert refusals".
 * The library can't check the settlement's status, so a refused revert still builds a proof:
 * discard its pending state if the chain refuses the transaction (README "Pending state").
 *
 * Submit it with the chain's `receiverRevertAffirmation` extrinsic, or as the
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
     * * `InvalidInput` if `bytes` isn't a `Uint8Array`.
     * * `DecodeFailed` if the bytes don't decode, or decode to an invalid value (such as a
     *   key that isn't a valid point).
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): ReceiverRevertAffirmationProof;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if `hex` isn't a string, or isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): ReceiverRevertAffirmationProof;
    /**
     * Gets the settlement leg this proof is for, `{ settlementRef, legId }`, in the form
     * the leg proof builders take as their `legRef`: `settlementRef` is `0x` + the
     * lowercase hex of the 32-byte settlement reference, and `legId` the leg's index in
     * the settlement.
     *
     * # Errors
     * * `Internal` if the object can't be built.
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
 * The relayer batch context of one fee account state: the `submitter` argument of a leg proof
 * that a relayer submits in a batch paid from that state.
 */
export class RelayerContext {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Deserializes a value from its SCALE encoding, as produced by `toBytes()`.
     *
     * # Errors
     * * `InvalidInput` if `bytes` isn't a `Uint8Array`.
     * * `DecodeFailed` if the bytes don't decode, or decode to an invalid value (such as a
     *   key that isn't a valid point).
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): RelayerContext;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if `hex` isn't a string, or isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): RelayerContext;
    /**
     * Serializes the value to its SCALE encoding.
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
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
     * * `InvalidInput` if `bytes` isn't a `Uint8Array`.
     * * `DecodeFailed` if the bytes don't decode, or decode to an invalid value (such as a
     *   key that isn't a valid point).
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): SenderAffirmationProof;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if `hex` isn't a string, or isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): SenderAffirmationProof;
    /**
     * Gets the settlement leg this proof is for, `{ settlementRef, legId }`, in the form
     * the leg proof builders take as their `legRef`: `settlementRef` is `0x` + the
     * lowercase hex of the 32-byte settlement reference, and `legId` the leg's index in
     * the settlement.
     *
     * # Errors
     * * `Internal` if the object can't be built.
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
 * Zero-knowledge proof that finishes the sender's leg after the settlement has executed.
 *
 * It takes away the pending transaction counter that the sender's affirmation added; the balance
 * is unchanged, as the affirmation already took the leg amount. Submitted via the
 * `senderUpdateCounter` transaction.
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
     * * `InvalidInput` if `bytes` isn't a `Uint8Array`.
     * * `DecodeFailed` if the bytes don't decode, or decode to an invalid value (such as a
     *   key that isn't a valid point).
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): SenderCounterUpdateProof;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if `hex` isn't a string, or isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): SenderCounterUpdateProof;
    /**
     * Gets the settlement leg this proof is for, `{ settlementRef, legId }`, in the form
     * the leg proof builders take as their `legRef`: `settlementRef` is `0x` + the
     * lowercase hex of the 32-byte settlement reference, and `legId` the leg's index in
     * the settlement.
     *
     * # Errors
     * * `Internal` if the object can't be built.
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
 * `AccountAssetState.senderRevertAffirmationProof()` and in the README's "Revert refusals". The
 * library can't check the settlement's status, so a refused revert still builds a proof: discard
 * its pending state if the chain refuses the transaction (README "Pending state").
 *
 * Submit it with the chain's `senderRevertAffirmation` extrinsic.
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
     * * `InvalidInput` if `bytes` isn't a `Uint8Array`.
     * * `DecodeFailed` if the bytes don't decode, or decode to an invalid value (such as a
     *   key that isn't a valid point).
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): SenderRevertAffirmationProof;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if `hex` isn't a string, or isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): SenderRevertAffirmationProof;
    /**
     * Gets the settlement leg this proof is for, `{ settlementRef, legId }`, in the form
     * the leg proof builders take as their `legRef`: `settlementRef` is `0x` + the
     * lowercase hex of the 32-byte settlement reference, and `legId` the leg's index in
     * the settlement.
     *
     * # Errors
     * * `Internal` if the object can't be built.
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
     * * `assetId` - The Asset ID, an integer `number` from 0 to 2^32 - 1.
     * * `path` - The asset's curve tree path in the asset curve tree, from the same tree root as
     *   the builder's `root` (`AssetLeafPathAndRoot.path()`).
     *
     * # Errors
     * * Throws `DecodeFailed` if the path cannot be decoded.
     * * Throws `InvalidInput` if the path has already been added for this asset, or `assetId`
     *   isn't an integer from 0 to 2^32 - 1.
     *
     * # Example
     * ```javascript
     * const assetPath =
     *     await assetCurveTree.getLeafPathAndRoot(assetState.leafIndex(), blockNumber);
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
     * Submit the proof with the chain's `createSettlement` extrinsic, or bundle it with every leg's
     * affirmations into an `InstantSettlementProof` (`InstantSettlementProofBuilder`), which
     * creates and settles the settlement in one transaction.
     *
     * # Arguments
     * * `submitter` - The account that signs the bundle's `executeInstantSettlement` (see
     *   `InstantSettlementProofBuilder`), an `AccountIdLike`: its 32-byte account ID or its SS58
     *   address. Leave it out for a settlement submitted on its own.
     *
     * # Errors
     * * `InvalidInput` if `submitter` isn't an `AccountIdLike`.
     * * `ProofFailed` if proof generation fails (e.g., missing asset paths).
     *
     * # Example
     * ```javascript
     * const proof = builder.build();
     * const result = await signer.createSettlement(proof);
     *
     * // For an instant settlement that `signer` submits:
     * const bundled = builder.build(signer.accountId());
     * ```
     */
    build(submitter?: AccountIdLike | RelayerContext | null): SettlementProof;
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
     * # Errors
     * * Throws `InvalidInput` if the memo isn't a string or a `Uint8Array`, or `blockNumber`
     *   isn't an integer from 0 to 2^32 - 1.
     *
     * # Example
     * ```javascript
     * const assetPath = await assetCurveTree.getLeafPathAndRoot(assetState.leafIndex());
     * const builder = new SettlementBuilder(
     *     "My settlement", assetPath.rootBlock(), assetPath.root());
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
 *     console.log('Sender:', leg.sender?.toHex() ?? '(hidden)');
 *     console.log('Receiver:', leg.receiver?.toHex() ?? '(hidden)');
 *     console.log('Asset ID:', leg.assetId);
 *     console.log('Amount:', leg.amount);
 * }
 *
 * // As a mediator, `roleIndex` is the index the chain records the affirmation under.
 * const mediated = encryptedLeg.tryDecryptAsMediatorOrAuditor(
 *     encKeys, { affirmationKey: accountPublicKey });
 * if (mediated?.role === 'Mediator') {
 *     const status = await api.query.confidentialAssets.legAffirmationStatus(
 *         settlementRef, legId, { Mediator: mediated.roleIndex });
 * }
 * ```
 */
export class SettlementLeg {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * The leg's mediator affirmation keys, in the leg's order, when this leg was decrypted as
     * a mediator or auditor: every mediator entry is encrypted to every asset encryption key,
     * so either recovers the whole list.
     *
     * `undefined` when the leg was decrypted as its sender or receiver (the entries aren't
     * encrypted to them), and for a leg whose asset ID is revealed: such a leg holds no
     * mediator entries, and the chain stores their index instead.
     *
     * # Example
     * ```javascript
     * const leg = encryptedLeg.tryDecryptAsMediatorOrAuditor(encKeyPair, { affirmationKey });
     * console.log('Mediators:', leg.mediators()?.map((key) => key.toHex()));
     * ```
     */
    mediators(): AccountPublicKey[] | undefined;
    readonly amount: bigint;
    readonly assetId: number;
    /**
     * The receiver's encryption public key, or `undefined` when the leg hides it from the
     * sender decrypting it.
     */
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
     * leg was decrypted with, which is also what a mediator of a leg whose asset ID is revealed
     * gets, as such a leg holds no mediator entries.
     */
    readonly roleIndex: number | undefined;
    /**
     * The sender's encryption public key, or `undefined` when the leg hides it from the
     * receiver decrypting it.
     */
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
     * The payload is validated: an invalid leg fails here with `DecodeFailed`.
     *
     * # Arguments
     * * `hex` - A bare payload hex string (with or without "0x" prefix).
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
     * * `InvalidInput` if `bytes` isn't a `Uint8Array`.
     * * `DecodeFailed` if the bytes don't decode, or decode to an invalid value (such as a
     *   key that isn't a valid point).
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
     * * `InvalidInput` if `hex` isn't a string, or isn't hex.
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
     * An account that is both the leg's sender and its receiver gets `"Sender"`: DART checks the
     * sender first. `tryDecrypt` then gives the account's encryption key as both `sender` and
     * `receiver`, and the receiver's proofs build for the leg too, so a receiver action is
     * owed as well. A mediator who is also the sender gets `"Sender"` the same way.
     *
     * # Errors
     * * `DecodeFailed` if the leg's payload is not a valid encrypted leg, as `tryDecrypt` throws.
     *   Catch errors per leg when scanning indexer legs, so one malformed leg doesn't stop the
     *   scan.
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
     * Returns the mediator index of `affirmationKey` in this leg, without decrypting the leg.
     *
     * Each mediator entry of the leg is checked with `keys` for an encryption of
     * `affirmationKey`. This works for any account, including a sender or receiver that also
     * mediates the leg, for which `tryDecrypt` reports only the participant role.
     *
     * # Arguments
     * * `keys` - The encryption key pair of the account.
     * * `affirmationKey` - The account public key of the account, in any form the
     *   `AccountPublicKey` constructor accepts.
     *
     * # Returns
     * The index the chain records the mediator's affirmation under
     * (`legAffirmationStatus(settlementRef, legId, Mediator(index))`), or `undefined` when the
     * account is not a mediator of the leg. A leg whose asset ID is revealed holds no mediator
     * entries, so it is always `undefined` there: the chain holds the index
     * (the client build's `getLegMediatorIndex`).
     *
     * # Errors
     * * Throws `InvalidInput` if `affirmationKey` is not an account public key form, such as an
     *   `AccountPublicKeys` or an `EncryptionPublicKey`.
     * * Throws `DecodeFailed` if the leg or `affirmationKey` cannot be decoded.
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
    mediatorIndex(keys: EncryptionKeyPair, affirmationKey: AccountPublicKeyLike): number | undefined;
    /**
     * Serializes the value to its SCALE encoding.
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
     * * `keys` - The account keys to use for decryption.
     *
     * # Returns
     * The decrypted leg, or `undefined` if the keys are neither its sender nor its receiver. A
     * leg can hide the counterparty from the sender or the receiver (DART's `PartyVisibility`);
     * the hidden side's `sender` or `receiver` is then `undefined`. A leg whose sender and
     * receiver are both the account has the role `Sender`, and the account's encryption key as
     * both `sender` and `receiver`, whatever it hides.
     *
     * # Errors
     * * `DecodeFailed` if the leg is malformed.
     * * `DecryptFailed` if the keys are the leg's sender or receiver but the leg doesn't decrypt.
     *
     * # Example
     * ```javascript
     * const decrypted = encryptedLeg.tryDecrypt(accountKeys);
     * if (decrypted) {
     *     console.log('Sender:', decrypted.sender?.toHex() ?? '(hidden)');
     *     console.log('Receiver:', decrypted.receiver?.toHex() ?? '(hidden)');
     *     console.log('Amount:', decrypted.amount);
     * } else {
     *     console.log('Not involved in this leg');
     * }
     * ```
     */
    tryDecrypt(keys: AccountKeys): SettlementLeg | undefined;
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
     *     decrypted leg reports `Auditor`. A leg whose asset ID is revealed holds no mediator
     *     entries, so its mediators decrypt it as `Auditor` either way; the chain holds their
     *     index (the client build's `getLegMediatorIndex`).
     *   - `maxAssetId` - The largest asset ID to search for: a `number`, an integer from 0 to
     *     2^32 - 1, such as the largest asset ID on chain. It bounds the search for a hidden
     *     asset ID (a leg whose asset ID is public needs none). A bound below the leg's asset
     *     ID hides the leg, except from a mediator that passes its `affirmationKey`: the search
     *     can't tell it from a leg of another key, so it returns `undefined`.
     *   - `maxAmount` - The largest amount to accept, as a `BalanceLike`. It bounds the amount
     *     search, whose time grows with the bound (up to the largest amount a leg can hold):
     *     pass the asset's total supply.
     *
     * # Returns
     * The decrypted leg, or `undefined` if `keys` can't decrypt it (not a party).
     *
     * # Errors
     * * `InvalidInput` if `options` is not a plain object (such as a number or a key), a
     *   property getter throws, `maxAssetId` is not an integer `number` from 0 to
     *   2^32 - 1 (a string, a boolean or a `bigint` is not coerced), `maxAmount` is not a valid
     *   balance, or `affirmationKey` is not an account public key form, such as an
     *   `AccountPublicKeys` or an `EncryptionPublicKey`. The message names the option.
     * * `DecodeFailed` if `affirmationKey` is not a valid key, or the leg is malformed.
     * * `AssetMismatch` if the leg's asset ID is over `maxAssetId`, for a mediator that passes
     *   its `affirmationKey`.
     * * `AmountMismatch` if `keys` decrypts the leg but its amount is over `maxAmount`. One
     *   exception: on a leg whose asset ID is public (built with a revealed asset ID; this
     *   library never builds one), only the amount shows whether `keys` decrypts the leg, so a
     *   leg over `maxAmount` returns `undefined`.
     * * `DecryptFailed` if, without `maxAmount`, the amount of a leg `keys` decrypts is not a
     *   leg amount, which a leg accepted by the chain can't cause.
     *
     * # Example
     * ```javascript
     * const encKeys = accountKeys.encryptionKeyPair();
     * const decrypted = encryptedLeg.tryDecryptAsMediatorOrAuditor(encKeys, {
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
 * This type represents the result of attempting to decrypt multiple legs. `getLeg(i)` is the
 * decrypted leg, or `undefined` for a leg the keys couldn't decrypt (not a party to it).
 *
 * # Example
 * ```javascript
 * const decryptedLegs = encryptedLegs.tryDecrypt(accountKeys);
 * for (let i = 0; i < decryptedLegs.legCount(); i++) {
 *     const leg = decryptedLegs.getLeg(i);
 *     if (leg) {
 *         console.log(`Leg ${i}:`);
 *         console.log('  Sender:', leg.sender?.toHex() ?? '(hidden)');
 *         console.log('  Receiver:', leg.receiver?.toHex() ?? '(hidden)');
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
     * The decrypted leg, or `undefined` if the leg wasn't decrypted or `index` is not less than
     * `legCount()`.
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
     * The total number of legs, decrypted or not.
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
     * * `InvalidInput` if `bytes` isn't a `Uint8Array`.
     * * `DecodeFailed` if the bytes don't decode, or decode to an invalid value (such as a
     *   key that isn't a valid point).
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): SettlementLegsEncrypted;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if `hex` isn't a string, or isn't hex.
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
     * The leg, or `undefined` if `index` is not less than `legCount()`.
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
     * The number of encrypted legs.
     */
    legCount(): number;
    /**
     * Serializes the value to its SCALE encoding.
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
    /**
     * Attempts to decrypt all legs using account keys.
     *
     * This method tries to decrypt each leg as `SettlementLegEncrypted.tryDecrypt` does: the
     * result's `getLeg(i)` is the decrypted leg where these keys are its sender or receiver, and
     * `undefined` for the other legs.
     *
     * # Arguments
     * * `keys` - The account keys to use for decryption.
     *
     * # Errors
     * The errors of `SettlementLegEncrypted.tryDecrypt`. An error on any leg throws for the whole
     * call, with that leg's code and the message prefixed `Leg {index}: `. To keep the other legs
     * when one fails, decrypt them one by one with `getLeg(index).tryDecrypt(keys)`.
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
    tryDecrypt(keys: AccountKeys): SettlementLegs;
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
     *     {
     *         affirmationKey: accountKeys.publicKeys().accountPublicKey(),
     *         maxAmount: largestSupply,
     *     });
     * for (let i = 0; i < decryptedLegs.legCount(); i++) {
     *     const leg = decryptedLegs.getLeg(i);
     *     if (leg?.role === 'Mediator') console.log(`Leg ${i}: mediator ${leg.roleIndex}`);
     * }
     * ```
     */
    tryDecryptAsMediatorOrAuditor(keys: EncryptionKeyPair, options?: DecryptOptions | null): SettlementLegs;
}

/**
 * A zero-knowledge proof that creates a confidential settlement on-chain.
 *
 * Creating a settlement proves each leg is well-formed: its encrypted leg is consistent
 * with the sender, receiver, asset and amount the settlement was built with, under the
 * asset's keys. It proves nothing about balances: that a sender holds enough is proven
 * by the sender's affirmation of each leg.
 *
 * The proof is generated by `SettlementBuilder.build()` and submitted with the chain's
 * `createSettlement` extrinsic.
 *
 * # Example
 * ```javascript
 * const proof = settlementBuilder.build();
 * const result = await signer.createSettlement(proof);
 * console.log('Settlement created:', result.settlementRef());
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
     * * `InvalidInput` if `bytes` isn't a `Uint8Array`.
     * * `DecodeFailed` if the bytes don't decode, or decode to an invalid value (such as a
     *   key that isn't a valid point).
     * * `TrailingBytes` if data follows the encoded value.
     */
    static fromBytes(bytes: Uint8Array): SettlementProof;
    /**
     * Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
     * The `0x` (or `0X`) prefix is optional.
     *
     * # Errors
     * * `InvalidInput` if `hex` isn't a string, or isn't hex.
     * * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
     */
    static fromHex(hex: string): SettlementProof;
    /**
     * The number of legs in this settlement.
     */
    legCount(): number;
    /**
     * The settlement memo's bytes, as `SettlementBuilder` was given it.
     *
     * # Example
     * ```javascript
     * const memo = proof.memo();
     * console.log('Settlement memo:', memo);
     * ```
     */
    memo(): Uint8Array;
    /**
     * The settlement memo as text: a string if its bytes are valid UTF-8, or `undefined`
     * otherwise.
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
     * Gets the settlement reference: `0x` + the lowercase hex of its 32 bytes. It is fixed by
     * the proof, so it is known before the settlement is on chain: the parties of an instant
     * settlement build their affirmations for `{ settlementRef, legId }` from it.
     *
     * # Example
     * ```javascript
     * const settlement = builder.build(submitter);
     * const settlementRef = settlement.settlementRef();
     * const leg = settlement.encryptedLegs().getLeg(0);
     * ```
     */
    settlementRef(): string;
    /**
     * Serializes the value to its SCALE encoding.
     */
    toBytes(): Uint8Array;
    /**
     * Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
     */
    toHex(): string;
}

/**
 * What a trustee recovers from an escrowed account asset registration.
 */
export class TrusteeRecovery {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * The account asset state at registration, with no leaf index.
     */
    accountAssetState(): AccountAssetState;
    /**
     * The account's `randomness`, encoded as `rho()` is.
     */
    randomness(): string;
    /**
     * The account's `rho`: `0x` and the lowercase hex of its 32-byte little-endian canonical
     * encoding.
     */
    rho(): string;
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
 * # Errors
 * * `InvalidPassword` `Invalid password or corrupted key file` if the password is wrong or the
 *   encrypted data was modified. The two can't be told apart.
 * * `UnsupportedFormat` `Unsupported key file` if the file isn't a DART key file, or uses a
 *   version, encoding or scrypt parameters this library doesn't support.
 * * `InvalidInput` `Invalid key file: ...` if the file is malformed, and `InvalidInput` if
 *   `json` or `password` isn't a string.
 * * `KeyMismatch` `Key file public keys don't match its encrypted keys` if the clear-text public
 *   keys were changed.
 * * `DecodeFailed` `Corrupted key file: the decrypted keys are invalid` if the decrypted data
 *   isn't valid account keys, or its public keys don't match its secret keys.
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
 * The key file is returned as JSON text.
 *
 * # Errors
 * * `InvalidInput` if `password` or `name` isn't a string, or `derivationPath` isn't a string,
 *   `null` or `undefined`.
 * * `InvalidInput` if `password` is empty, or `derivationPath` isn't `m/44'/595'/{account}'/0/0`
 *   with an account from 0 to 2147483647.
 * * `Internal` if the system random number generator is unavailable, or on an internal failure
 *   (a bug), such as the key encryption failing.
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
 *   (`undefined` or `null`).
 *
 * The words of the mnemonic are separated by single spaces.
 *
 * # Errors
 * * Throws an `InvalidInput` error if `words` isn't the number 12, 15, 18, 21 or 24
 *   (`Invalid words: expected 12, 15, 18, 21 or 24, not …`). Nothing is coerced: `false`,
 *   `"12"` and `12.5` are rejected.
 * * Throws `Internal` if the system random number generator is unavailable.
 *
 * # Example
 * ```javascript
 * const mnemonic = generateMnemonic();
 * const masterSeed = MasterSeed.fromMnemonic(mnemonic);
 * ```
 */
export function generateMnemonic(words?: number | null): string;

/**
 * The last instant-affirmation update in `updates` for `party` on `legRef`, if any: the update
 * an instant affirmation's result reads for `commitPendingState`. `updates` is read without
 * consuming it, so the same array can be matched again.
 *
 * # Errors
 * * Throws `InvalidInput` if `updates` isn't an array of `DecodedAccountStateUpdate`s, if
 *   `party` isn't `"Sender"` or `"Receiver"`, or `legRef` isn't a `LegRefLike`.
 *
 * # Example
 * ```javascript
 * const update = instantAccountStateUpdate(updates, 'Sender', { settlementRef, legId: 0 });
 * if (update !== undefined) senderState.commitPendingState(update.leafIndex(), update.commitment());
 * ```
 */
export function instantAccountStateUpdate(updates: any, party: LegRole, legRef: LegRefLike): DecodedAccountStateUpdate | undefined;

/**
 * The last of `updates`, if any: the update a transaction's result reads for
 * `commitPendingState` (or `setLeafIndex` after a registration). `updates` is read without
 * consuming it, so the same array can be matched again.
 *
 * # Errors
 * * Throws `InvalidInput` if `updates` isn't an array of `DecodedAccountStateUpdate`s.
 */
export function lastAccountStateUpdate(updates: any): DecodedAccountStateUpdate | undefined;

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
 * The version of this library, as in its `package.json` (the crate version).
 */
export function version(): string;
