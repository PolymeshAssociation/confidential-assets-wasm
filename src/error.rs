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
//! [`Error`] is the error of the `polymesh-client` module and converts to a [`WasmError`] with
//! [`ErrorCode::Chain`].

use thiserror::Error;
use wasm_bindgen::JsValue;

#[cfg(feature = "polymesh-client")]
use polymesh_api_client::Error as PolymeshClientError;

/// The stable, machine-readable kind of a [`WasmError`]. JavaScript sees it as the `code`
/// property, spelled as the variant.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ErrorCode {
    /// An argument is malformed or out of range.
    InvalidInput,
    /// Bytes don't decode as the expected type.
    DecodeFailed,
    /// Bytes decode, but data follows the value.
    TrailingBytes,
    /// A persisted state has a version this library doesn't read.
    UnsupportedStateVersion,
    /// An encrypted value couldn't be decrypted with the given key.
    DecryptFailed,
    /// A settlement leg is for a different asset than the state.
    AssetMismatch,
    /// A settlement leg has a different amount than expected.
    AmountMismatch,
    /// The key isn't a mediator of the leg.
    NotMediator,
    /// The state has no pending update to commit or roll back.
    NoPendingState,
    /// A commitment doesn't match the state.
    CommitmentMismatch,
    /// Generating or verifying a DART proof failed.
    ProofFailed,
    /// A state transition kind this library doesn't know.
    UnknownTransitionKind,
    /// A chain query or transaction failed.
    Chain,
    /// The wrong key file password, or a key file whose encrypted data was modified.
    InvalidPassword,
    /// A key file version, encoding or scrypt parameter set this library doesn't support.
    UnsupportedFormat,
    /// Public keys that don't match their secret keys.
    KeyMismatch,
    /// A bug or an unavailable platform facility, such as the random number generator.
    Internal,
}

impl ErrorCode {
    /// Every code, in declaration order. The TypeScript `DartErrorCode` union lists the same names.
    pub const ALL: [ErrorCode; 17] = [
        Self::InvalidInput,
        Self::DecodeFailed,
        Self::TrailingBytes,
        Self::UnsupportedStateVersion,
        Self::DecryptFailed,
        Self::AssetMismatch,
        Self::AmountMismatch,
        Self::NotMediator,
        Self::NoPendingState,
        Self::CommitmentMismatch,
        Self::ProofFailed,
        Self::UnknownTransitionKind,
        Self::Chain,
        Self::InvalidPassword,
        Self::UnsupportedFormat,
        Self::KeyMismatch,
        Self::Internal,
    ];

    /// The code's name, as JavaScript sees it in `error.code`.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::InvalidInput => "InvalidInput",
            Self::DecodeFailed => "DecodeFailed",
            Self::TrailingBytes => "TrailingBytes",
            Self::UnsupportedStateVersion => "UnsupportedStateVersion",
            Self::DecryptFailed => "DecryptFailed",
            Self::AssetMismatch => "AssetMismatch",
            Self::AmountMismatch => "AmountMismatch",
            Self::NotMediator => "NotMediator",
            Self::NoPendingState => "NoPendingState",
            Self::CommitmentMismatch => "CommitmentMismatch",
            Self::ProofFailed => "ProofFailed",
            Self::UnknownTransitionKind => "UnknownTransitionKind",
            Self::Chain => "Chain",
            Self::InvalidPassword => "InvalidPassword",
            Self::UnsupportedFormat => "UnsupportedFormat",
            Self::KeyMismatch => "KeyMismatch",
            Self::Internal => "Internal",
        }
    }
}

impl core::fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// An error with a stable [`ErrorCode`] and a human-readable message.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
#[error("{message}")]
pub struct WasmError {
    pub code: ErrorCode,
    pub message: String,
}

/// The result of crate functions that can fail.
pub type WasmResult<T> = core::result::Result<T, WasmError>;

macro_rules! shorthands {
    ($($name:ident => $code:ident),* $(,)?) => {
        impl WasmError {
            $(
                #[doc = concat!("A `", stringify!($code), "` error.")]
                pub fn $name(message: impl Into<String>) -> Self {
                    Self::new(ErrorCode::$code, message)
                }
            )*
        }
    };
}

impl WasmError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

shorthands! {
    invalid_input => InvalidInput,
    decode_failed => DecodeFailed,
    trailing_bytes => TrailingBytes,
    unsupported_state_version => UnsupportedStateVersion,
    decrypt_failed => DecryptFailed,
    asset_mismatch => AssetMismatch,
    amount_mismatch => AmountMismatch,
    not_mediator => NotMediator,
    no_pending_state => NoPendingState,
    commitment_mismatch => CommitmentMismatch,
    proof_failed => ProofFailed,
    unknown_transition_kind => UnknownTransitionKind,
    chain => Chain,
    invalid_password => InvalidPassword,
    unsupported_format => UnsupportedFormat,
    key_mismatch => KeyMismatch,
    internal => Internal,
}

/// A `DartWasmError`: an `Error` with `name = "DartWasmError"`, the `message`, and a `code`
/// property.
impl From<WasmError> for JsValue {
    fn from(e: WasmError) -> JsValue {
        let error = js_sys::Error::new(&e.message);
        error.set_name("DartWasmError");
        // Setting a property on a fresh, extensible object can't fail; if it somehow does, the
        // error is still thrown, just without its `code`.
        let _ = js_sys::Reflect::set(
            &error,
            &JsValue::from_str("code"),
            &JsValue::from_str(e.code.as_str()),
        );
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

/// The `polymesh-client` module's errors are chain errors, except a [`Error::Wasm`], which keeps
/// its code and message.
impl From<Error> for WasmError {
    fn from(e: Error) -> Self {
        match e {
            Error::Wasm(e) => e,
            e => Self::chain(e.to_string()),
        }
    }
}

/// A crate error inside the `polymesh-client` module, such as a chain value that doesn't convert
/// to its native type, becomes [`Error::Wasm`], keeping its code and message.
impl From<WasmError> for Error {
    fn from(e: WasmError) -> Self {
        Self::Wasm(e)
    }
}

#[derive(Error, Debug)]
pub enum Error {
    /// Dart error
    #[error("Dart error: {0}")]
    DartError(#[from] polymesh_dart::Error),

    /// Polymesh client error
    #[error("Polymesh client error: {0}")]
    PolymeshClientError(String),
    /// Other generic error
    #[error("other error: {0}")]
    Other(String),

    #[error("Json error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("hex error: {0}")]
    Hex(#[from] hex::FromHexError),

    #[error("parity-scale-codec error: {0}")]
    ParityScaleCodec(#[from] codec::Error),

    #[error("{0} not found")]
    NotFound(String),

    /// A crate error, with its code. Its text is the error's message alone.
    #[error("{0}")]
    Wasm(WasmError),
}

impl Error {
    pub fn other(msg: &str) -> Self {
        Self::Other(msg.to_string())
    }

    pub fn not_found(msg: &str) -> Self {
        Self::NotFound(msg.to_string())
    }

    /// This error as a [`WasmError`] whose message is `{context}: {self}`. The code is the
    /// carried error's for an [`Error::Wasm`], otherwise [`ErrorCode::Chain`].
    pub fn with_context(&self, context: &str) -> WasmError {
        let code = match self {
            Self::Wasm(e) => e.code,
            _ => ErrorCode::Chain,
        };
        WasmError::new(code, format!("{}: {}", context, self))
    }
}

#[cfg(feature = "polymesh-client")]
impl From<PolymeshClientError> for Error {
    fn from(e: PolymeshClientError) -> Self {
        Error::PolymeshClientError(e.to_string())
    }
}

pub type Result<T, E = Error> = core::result::Result<T, E>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_names_match_variants() {
        for (code, name) in [
            (ErrorCode::InvalidInput, "InvalidInput"),
            (ErrorCode::DecodeFailed, "DecodeFailed"),
            (ErrorCode::TrailingBytes, "TrailingBytes"),
            (
                ErrorCode::UnsupportedStateVersion,
                "UnsupportedStateVersion",
            ),
            (ErrorCode::DecryptFailed, "DecryptFailed"),
            (ErrorCode::AssetMismatch, "AssetMismatch"),
            (ErrorCode::AmountMismatch, "AmountMismatch"),
            (ErrorCode::NotMediator, "NotMediator"),
            (ErrorCode::NoPendingState, "NoPendingState"),
            (ErrorCode::CommitmentMismatch, "CommitmentMismatch"),
            (ErrorCode::ProofFailed, "ProofFailed"),
            (ErrorCode::UnknownTransitionKind, "UnknownTransitionKind"),
            (ErrorCode::Chain, "Chain"),
            (ErrorCode::InvalidPassword, "InvalidPassword"),
            (ErrorCode::UnsupportedFormat, "UnsupportedFormat"),
            (ErrorCode::KeyMismatch, "KeyMismatch"),
            (ErrorCode::Internal, "Internal"),
        ] {
            assert_eq!(code.as_str(), name);
            assert_eq!(format!("{:?}", code), name);
        }
    }

    /// `ALL` holds every variant once, in declaration order. `position` has no wildcard arm, so a
    /// new variant doesn't compile until it gets a position here: the reminder to add it to `ALL`
    /// (and to the TypeScript union) at that position.
    #[test]
    fn all_lists_every_code_once() {
        fn position(code: ErrorCode) -> usize {
            use ErrorCode::*;
            match code {
                InvalidInput => 0,
                DecodeFailed => 1,
                TrailingBytes => 2,
                UnsupportedStateVersion => 3,
                DecryptFailed => 4,
                AssetMismatch => 5,
                AmountMismatch => 6,
                NotMediator => 7,
                NoPendingState => 8,
                CommitmentMismatch => 9,
                ProofFailed => 10,
                UnknownTransitionKind => 11,
                Chain => 12,
                InvalidPassword => 13,
                UnsupportedFormat => 14,
                KeyMismatch => 15,
                Internal => 16,
            }
        }
        for (i, code) in ErrorCode::ALL.iter().enumerate() {
            assert_eq!(position(*code), i, "{}", code);
        }
    }

    #[test]
    fn conversions_pick_codes_and_keep_text() {
        let e = WasmError::from(codec::Error::from("bad"));
        assert_eq!(e.code, ErrorCode::DecodeFailed);
        assert_eq!(e.message, "bad");
        let e = WasmError::from(Error::other("x"));
        assert_eq!(e.code, ErrorCode::Chain);
        assert_eq!(e.message, "other error: x");
        assert_eq!(WasmError::not_mediator("m").to_string(), "m");
        let e = Error::from(WasmError::internal("y"));
        assert!(matches!(&e, Error::Wasm(w) if *w == WasmError::internal("y")));
        assert_eq!(e.to_string(), "y");
        assert_eq!(WasmError::from(e), WasmError::internal("y"));
        let e = Error::from(WasmError::decode_failed("z")).with_context("ctx");
        assert_eq!(e, WasmError::decode_failed("ctx: z"));
        assert_eq!(
            Error::other("w").with_context("ctx"),
            WasmError::chain("ctx: other error: w")
        );
    }
}
