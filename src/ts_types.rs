//! TypeScript types for the arguments the bindings parse themselves, and for thrown errors.
//!
//! A binding parameter typed [`BalanceLike`], [`BytesLike`], [`DidLike`] or [`TextOrBytes`] is a
//! `JsValue` that `crate::convert` parses; the type only changes what the `.d.ts` says, so it
//! stops saying `any`. `AccountIdLike` is only declared here: the `submitter` parameters are
//! optional `JsValue`s given that type with `unchecked_optional_param_type`, and parsed with
//! `crate::convert::parse_submitter`. `AccountPublicKeyLike`, `EncryptionPublicKeyLike`,
//! `AccountPublicKeysLike` and `AssetKeysLike` are only declared here: the key parameters are
//! `JsValue`s given those types with `unchecked_param_type`, and parsed with
//! `crate::convert::parse_account_public_key` and its siblings (`AssetKeysLike` with
//! `crate::convert::parse_asset_keys`). The three key classes are branded here with a type-only
//! property, so the `.d.ts` doesn't accept one key class where another is expected; the runtime is
//! unchanged.

use wasm_bindgen::prelude::*;

/// The declarations. The `DartErrorCode` and `TransitionKind` unions are generated with their
/// enums (`string_enum!`).
#[wasm_bindgen(typescript_custom_section)]
const TS_TYPES: &str = r#"
/** A balance: a `bigint`, a non-negative safe-integer `number`, or a decimal or `0x` hex string. */
export type BalanceLike = bigint | number | string;
/** Bytes: a `Uint8Array`, or a hex string with an optional `0x`/`0X` prefix. */
export type BytesLike = Uint8Array | string;
/** A 32-byte identity (DID), as `BytesLike`. */
export type DidLike = BytesLike;
/** A chain account: its 32-byte account ID as `BytesLike`, or its SS58 address, with any network prefix. A string with a `0x`/`0X` prefix, or of 64 characters, is hex; any other string is an SS58 address. */
export type AccountIdLike = Uint8Array | string;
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
/** What a leg proof builder checks the decrypted leg against. Take the values from what the user agreed to, not from the decrypted leg. A key that is not a point on the curve throws `DecodeFailed`. It must be a plain object; any other property throws `InvalidInput`. */
export interface LegCheck {
    /** The leg's asset, an integer from 0 to 2^32 - 1: a leg of another asset throws `AssetMismatch`. */
    assetId: number;
    /** The leg's amount: a leg with another amount throws `AmountMismatch`. `null`, `undefined` or absent skips the check. */
    amount?: BalanceLike | null;
    /** The sender's encryption public key: a leg with another sender, or one that hides its sender from these keys, throws `PartyMismatch`. `null`, `undefined` or absent skips the check. */
    sender?: EncryptionPublicKeyLike | null;
    /** The receiver's encryption public key: a leg with another receiver, or one that hides its receiver from these keys, throws `PartyMismatch`. `null`, `undefined` or absent skips the check. */
    receiver?: EncryptionPublicKeyLike | null;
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
"#;

#[wasm_bindgen]
extern "C" {
    /// `bigint | number | string`, parsed with `crate::convert::parse_balance`.
    #[wasm_bindgen(typescript_type = "BalanceLike")]
    pub type BalanceLike;

    /// `Uint8Array | string`, a string being hex, parsed with `crate::convert::parse_bytes`.
    #[wasm_bindgen(typescript_type = "BytesLike")]
    pub type BytesLike;

    /// `Uint8Array | string`, a string being UTF-8 text, parsed with `crate::convert::parse_memo`
    /// (or `parse_asset_data`, which reads a `0x`/`0X`-prefixed string as hex).
    #[wasm_bindgen(typescript_type = "TextOrBytes")]
    pub type TextOrBytes;

    /// A `BytesLike` 32-byte identity, parsed with `crate::convert::parse_did`.
    #[wasm_bindgen(typescript_type = "DidLike")]
    pub type DidLike;
}
