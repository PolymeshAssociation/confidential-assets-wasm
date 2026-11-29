//! Errors.
//!
//! Every error raised by the library's own code is a [`WasmError`], which crosses into
//! JavaScript as an `Error` object named `"DartWasmError"`, carrying a stable [`ErrorCode`] in its
//! `code` property and the human-readable text in `message`. Match on `code`; `message` is for
//! people and may change.
//!
//! Errors raised by the wasm-bindgen glue are plain `Error`s or `TypeError`s without a `code`, and
//! are programming errors: argument-type and object-lifetime errors (a `number` for a `bigint`
//! parameter, an object of the wrong class, an object used after `free()` or `clear()`, or
//! reentrant use of an object), and the generated `toString()` of `LegBuilder` and
//! `SettlementLeg`, which cannot serialize their `bigint` amount.
//!
//! [`WasmError`] is the crate's only error type, in Rust as in JavaScript: the curve-tree backends
//! and the `polymesh-client` module use it too.

use thiserror::Error;
use wasm_bindgen::JsValue;

#[cfg(feature = "polymesh-client")]
use polymesh_api_client::Error as PolymeshClientError;

/// The error codes, each a variant of [`ErrorCode`] and a [`WasmError`] constructor. A code is
/// one line here: it gets its variant, its place in `ErrorCode::ALL`, its name, its constructor,
/// and its entry in the TypeScript `DartErrorCode` union and the list that documents it.
macro_rules! error_codes {
    ($( #[doc = $doc:literal] $code:ident => $ctor:ident, )+) => {
        string_enum! {
            /// The stable, machine-readable kind of a [`WasmError`]. JavaScript sees it as the
            /// `code` property, spelled as the variant.
            #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
            pub enum ErrorCode {
                $( #[doc = $doc] $code, )+
            }
            typescript DartErrorCode = "The stable `code` of a `DartWasmError`.";
        }

        impl WasmError {
            $(
                #[doc = concat!("A `", stringify!($code), "` error:", $doc)]
                pub fn $ctor(message: impl Into<String>) -> Self {
                    Self::new(ErrorCode::$code, message)
                }
            )+
        }
    };
}

error_codes! {
    /// An argument is malformed or out of range.
    InvalidInput => invalid_input,
    /// Bytes don't decode as the expected type.
    DecodeFailed => decode_failed,
    /// Bytes decode, but data follows the value.
    TrailingBytes => trailing_bytes,
    /// A persisted state has a version this library doesn't read.
    UnsupportedStateVersion => unsupported_state_version,
    /// An encrypted value couldn't be decrypted with the given key.
    DecryptFailed => decrypt_failed,
    /// A settlement leg is for a different asset than the state.
    AssetMismatch => asset_mismatch,
    /// A settlement leg has a different amount than expected.
    AmountMismatch => amount_mismatch,
    /// The key isn't a mediator of the leg.
    NotMediator => not_mediator,
    /// The state has no pending update to commit or roll back.
    NoPendingState => no_pending_state,
    /// A commitment doesn't match the state.
    CommitmentMismatch => commitment_mismatch,
    /// Generating or verifying a DART proof failed.
    ProofFailed => proof_failed,
    /// A state transition kind this library doesn't know.
    UnknownTransitionKind => unknown_transition_kind,
    /// A chain query failed, or a submitted transaction's outcome is unknown.
    Chain => chain,
    /// The chain refused a submitted transaction: it changed nothing but the fee.
    TransactionRefused => transaction_refused,
    /// The wrong key file password, or a key file whose encrypted data was modified.
    InvalidPassword => invalid_password,
    /// A key file version, encoding or scrypt parameter set this library doesn't support.
    UnsupportedFormat => unsupported_format,
    /// Public keys that don't match their secret keys.
    KeyMismatch => key_mismatch,
    /// A bug or an unavailable platform facility, such as the random number generator.
    Internal => internal,
}

/// An error with a stable [`ErrorCode`] and a human-readable message.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
#[error("{message}")]
pub struct WasmError {
    pub code: ErrorCode,
    pub message: String,
    /// The chain's name for the dispatch error of a `TransactionRefused`, such as
    /// `ConfidentialAssets.SettlementAlreadyExecuted`; JavaScript sees it as the `dispatchError`
    /// property. `None` for every other error.
    pub dispatch_error: Option<String>,
}

/// The result of crate functions that can fail.
pub type WasmResult<T> = core::result::Result<T, WasmError>;

impl WasmError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            dispatch_error: None,
        }
    }

    /// A `TransactionRefused` error for the chain's dispatch error `dispatch_error` (its name,
    /// such as `ConfidentialAssets.SettlementAlreadyExecuted`).
    pub fn refused(dispatch_error: &str, message: impl Into<String>) -> Self {
        Self {
            dispatch_error: Some(dispatch_error.to_string()),
            ..Self::transaction_refused(message)
        }
    }

    /// The same error, with its message prefixed by `{context}: `. The code and the dispatch
    /// error are kept.
    pub fn with_context(self, context: &str) -> Self {
        Self {
            message: format!("{}: {}", context, self.message),
            ..self
        }
    }
}

/// A `DartWasmError`: an `Error` with `name = "DartWasmError"`, the `message`, a `code`
/// property, and a `dispatchError` property for a `TransactionRefused`.
impl From<WasmError> for JsValue {
    fn from(e: WasmError) -> JsValue {
        let error = js_sys::Error::new(&e.message);
        error.set_name("DartWasmError");
        // Setting a property on a fresh, extensible object can't fail; if it somehow does, the
        // error is still thrown, just without its `code` (or `dispatchError`).
        let _ = js_sys::Reflect::set(
            &error,
            &JsValue::from_str("code"),
            &JsValue::from_str(e.code.as_str()),
        );
        if let Some(dispatch_error) = &e.dispatch_error {
            let _ = js_sys::Reflect::set(
                &error,
                &JsValue::from_str("dispatchError"),
                &JsValue::from_str(dispatch_error),
            );
        }
        error.into()
    }
}

/// A DART error is a failed proof generation or verification; the text is kept.
impl From<polymesh_dart::Error> for WasmError {
    fn from(e: polymesh_dart::Error) -> Self {
        Self::proof_failed(e.to_string())
    }
}

impl From<codec::Error> for WasmError {
    fn from(e: codec::Error) -> Self {
        Self::decode_failed(e.to_string())
    }
}

/// A polymesh-api-client error is a failed chain query, or a transaction whose outcome is
/// unknown; the text is kept. The signer reports the chain's refusals itself, as
/// `TransactionRefused`.
#[cfg(feature = "polymesh-client")]
impl From<PolymeshClientError> for WasmError {
    fn from(e: PolymeshClientError) -> Self {
        Self::chain(e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The codes are a published contract: none of the v1 codes may be renamed or removed. A new
    /// code is added to `error_codes!` alone.
    #[test]
    fn v1_codes_are_kept() {
        let names: Vec<&str> = ErrorCode::ALL.iter().map(|c| c.as_str()).collect();
        for v1 in [
            "InvalidInput",
            "DecodeFailed",
            "TrailingBytes",
            "UnsupportedStateVersion",
            "DecryptFailed",
            "AssetMismatch",
            "AmountMismatch",
            "NotMediator",
            "NoPendingState",
            "CommitmentMismatch",
            "ProofFailed",
            "UnknownTransitionKind",
            "Chain",
            "TransactionRefused",
            "InvalidPassword",
            "UnsupportedFormat",
            "KeyMismatch",
            "Internal",
        ] {
            assert!(names.contains(&v1), "{v1}");
        }
        for code in ErrorCode::ALL {
            assert_eq!(format!("{:?}", code), code.as_str());
            assert_eq!(WasmError::new(code, "m").code.as_str(), code.as_str());
        }
        assert_eq!(WasmError::chain("m"), WasmError::new(ErrorCode::Chain, "m"));
    }

    /// The TypeScript union names every code, in `ALL`'s order.
    #[test]
    fn dart_error_code_union_lists_all_codes() {
        let union: Vec<String> = ErrorCode::ALL.iter().map(|c| format!("'{}'", c)).collect();
        assert!(ErrorCode::TYPESCRIPT.ends_with(&format!(
            "export type DartErrorCode = {};\n",
            union.join(" | ")
        )));
        assert!(ErrorCode::TYPESCRIPT
            .contains(" * - `InvalidInput`: An argument is malformed or out of range.\n"));
    }

    #[test]
    fn conversions_pick_codes_and_keep_text() {
        let e = WasmError::from(codec::Error::from("bad"));
        assert_eq!(e.code, ErrorCode::DecodeFailed);
        assert_eq!(e.message, "bad");
        let e = WasmError::from(polymesh_dart::Error::LeafNotFound);
        assert_eq!(e.code, ErrorCode::ProofFailed);
        assert_eq!(e.message, polymesh_dart::Error::LeafNotFound.to_string());
        assert_eq!(WasmError::not_mediator("m").to_string(), "m");
    }

    #[test]
    fn with_context_prefixes_the_message_and_keeps_the_code() {
        assert_eq!(
            WasmError::decode_failed("z").with_context("ctx"),
            WasmError::decode_failed("ctx: z")
        );
        assert_eq!(
            WasmError::chain("w").with_context("ctx"),
            WasmError::chain("ctx: w")
        );
        let refused = WasmError::refused("Pallet.Error", "r").with_context("ctx");
        assert_eq!(refused, WasmError::refused("Pallet.Error", "ctx: r"));
    }

    #[test]
    fn refused_names_the_dispatch_error() {
        let e = WasmError::refused("ConfidentialAssets.SettlementAlreadyExecuted", "m");
        assert_eq!(e.code, ErrorCode::TransactionRefused);
        assert_eq!(e.message, "m");
        assert_eq!(
            e.dispatch_error.as_deref(),
            Some("ConfidentialAssets.SettlementAlreadyExecuted")
        );
        // No other error has one, not even a `TransactionRefused` made without a name.
        for code in ErrorCode::ALL {
            assert_eq!(WasmError::new(code, "m").dispatch_error, None);
        }
    }

    /// The README's "Errors" table has a row for every code, so a new code can't be left out of
    /// the docs.
    #[test]
    fn readme_errors_table_lists_every_code() {
        let readme = include_str!("../README.md");
        for code in ErrorCode::ALL {
            let row = format!("\n| `{}` | ", code.as_str());
            assert!(
                readme.contains(&row),
                "README.md has no Errors row for {code}"
            );
        }
    }

    #[cfg(feature = "polymesh-client")]
    #[test]
    fn polymesh_client_errors_are_chain() {
        let e = WasmError::from(PolymeshClientError::RpcClient("gone".into()));
        assert_eq!(e.code, ErrorCode::Chain);
        assert_eq!(
            e.message,
            PolymeshClientError::RpcClient("gone".into()).to_string()
        );
    }
}
