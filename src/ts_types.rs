//! TypeScript types for the arguments the bindings parse themselves, and for thrown errors.
//!
//! A binding parameter typed [`BalanceLike`], [`BytesLike`], [`DidLike`] or [`TextOrBytes`] is a
//! `JsValue` that `crate::convert` parses; the type only changes what the `.d.ts` says, so it
//! stops saying `any`. `AccountPublicKeyLike`, `EncryptionPublicKeyLike`,
//! `AccountPublicKeysLike` and `AssetKeysLike` are only declared here: the key parameters are
//! `JsValue`s given those types with `unchecked_param_type`, and parsed with
//! `crate::convert::parse_account_public_key` and its siblings (`AssetKeysLike` by `new
//! AssetState`, in `crate::asset`). The three key classes are branded here with a type-only property, so the
//! `.d.ts` doesn't accept one key class where another is expected; the runtime is unchanged.

use wasm_bindgen::prelude::*;

/// The declarations, kept as a separate constant so the native tests can read them. rustc sees no
/// use of it outside the tests: the `typescript_custom_section` below reads it in the macro output.
#[allow(dead_code)]
const TS_TYPES: &str = r#"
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
/** An asset's keys, as `new AssetState` takes them: the SCALE encoding of the chain's `confidentialAssets.keys(assetId)` value (`BytesLike`, an `ArrayBuffer`, or a number array of bytes from 0 to 255), or an object of hex-string keys (`0x`, `0X` or no prefix): `encKeys` (or the chain's name, `enc_keys`), the auditor and mediator encryption public keys, and `mediators`, the mediator account public keys. */
export type AssetKeysLike = BytesLike | ArrayBuffer | readonly number[] | { encKeys: readonly string[]; mediators: readonly string[] } | { enc_keys: readonly string[]; mediators: readonly string[] };
/** A type-only brand: without it the key classes are structurally alike, so TypeScript would accept one for another (an `AccountPublicKeys` or an `EncryptionPublicKey` as an `AccountPublicKeyLike`), which throws `InvalidInput` at runtime. The symbol isn't exported and the property doesn't exist at runtime. */
declare const keyClass: unique symbol;
export interface AccountPublicKey { readonly [keyClass]: 'AccountPublicKey'; }
export interface EncryptionPublicKey { readonly [keyClass]: 'EncryptionPublicKey'; }
export interface AccountPublicKeys { readonly [keyClass]: 'AccountPublicKeys'; }
/** Keeps `keyClass` private: a `.d.ts` module with an `export {}` exports only what is marked `export`. */
export {};
/** The stable `code` of a `DartWasmError`. */
export type DartErrorCode = 'InvalidInput' | 'DecodeFailed' | 'TrailingBytes' | 'UnsupportedStateVersion' | 'DecryptFailed' | 'AssetMismatch' | 'AmountMismatch' | 'NotMediator' | 'NoPendingState' | 'CommitmentMismatch' | 'ProofFailed' | 'UnknownTransitionKind' | 'Chain' | 'InvalidPassword' | 'UnsupportedFormat' | 'KeyMismatch' | 'Internal';
/** Every error raised by the library's own code: an `Error` with `name` `"DartWasmError"` and a `code`. Errors raised by the wasm-bindgen glue are plain `Error`s or `TypeError`s without a `code`: argument-type and object-lifetime errors (a `number` for a `bigint` parameter, an object of the wrong class, an object used after `free()` or `clear()`, or reentrant use of an object), and the generated `toString()` of `LegBuilder` and `SettlementLeg`, which cannot serialize their `bigint` amount. Treat them as programming errors. */
export interface DartWasmError extends Error {
    name: 'DartWasmError';
    code: DartErrorCode;
}
/** The kind of an observed account state update, as the indexer's `ConfidentialAccountStateUpdateKind` names it (case-sensitive). `AccountAssetRegistration` isn't one: use `AccountKeys.deriveAccountAssetState`. */
export type TransitionKind = 'AssetMinting' | 'SenderAffirmation' | 'ReceiverAffirmation' | 'SenderUpdateCounter' | 'ReceiverClaim' | 'SenderRevertAffirmation' | 'ReceiverRevertAffirmation' | 'InstantSenderAffirmation' | 'InstantReceiverAffirmation';
/** A settlement leg, as an account state proof's `legRef()` returns it. */
export interface LegRef {
    /** The settlement reference: hex of its 32 bytes, `0x`-prefixed and lowercase. */
    settlementRef: string;
    /** The leg's index in the settlement. */
    legId: number;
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
/** One account state update observed on chain, for `AccountAssetState.applyObservedTransition`. */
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

#[wasm_bindgen(typescript_custom_section)]
const TS_SECTION: &str = TS_TYPES;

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ErrorCode;

    /// The string literals of the `DartErrorCode` union.
    fn ts_error_codes() -> Vec<String> {
        let line = TS_TYPES
            .lines()
            .find_map(|l| l.trim().strip_prefix("export type DartErrorCode ="))
            .expect("DartErrorCode is declared");
        line.trim()
            .trim_end_matches(';')
            .split('|')
            .map(|s| {
                let s = s.trim();
                s.strip_prefix('\'')
                    .and_then(|s| s.strip_suffix('\''))
                    .unwrap_or_else(|| panic!("not a string literal: {}", s))
                    .to_string()
            })
            .collect()
    }

    #[test]
    fn transition_kind_union_matches_transition_kind() {
        let line = TS_TYPES
            .lines()
            .find_map(|l| l.trim().strip_prefix("export type TransitionKind ="))
            .expect("TransitionKind is declared");
        let ts: Vec<&str> = line
            .trim()
            .trim_end_matches(';')
            .split('|')
            .map(|s| s.trim().trim_matches('\''))
            .collect();
        let rust: Vec<&str> = crate::recovery::TransitionKind::ALL
            .iter()
            .map(|k| k.as_str())
            .collect();
        assert_eq!(ts, rust);
    }

    #[test]
    fn dart_error_code_union_matches_error_code() {
        let rust: Vec<String> = ErrorCode::ALL
            .iter()
            .map(|c| c.as_str().to_string())
            .collect();
        assert_eq!(ts_error_codes(), rust);
    }
}
