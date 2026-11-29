// The polymesh-dart proof parameter types nest typenum deeply; the default limit of 128 trips the
// `recursion_depth_exceeding_limit` future-incompatibility lint.
#![recursion_limit = "256"]
// JavaScript-reachable code must not panic: a panic aborts the wasm instance and leaves every
// object the caller holds unusable. Fail with a `WasmError` instead.
#![cfg_attr(
    not(test),
    deny(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::indexing_slicing
    )
)]

use wasm_bindgen::prelude::*;

// The generated chain API (`polymesh_api`) names `::alloc` paths.
#[cfg(feature = "polymesh-client")]
extern crate alloc;

/// A Polymesh identity (DID): its 32 bytes. The same type with or without the `polymesh-client`
/// feature; the client converts it to and from the chain's type.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IdentityId(pub [u8; 32]);

#[macro_use]
mod string_enum;
pub mod error;
pub use error::*;

#[macro_use]
mod codec_macro;
#[macro_use]
mod proof_accessors;
pub mod convert;
mod core;
mod ts_types;
pub use ts_types::{BalanceLike, BytesLike, DidLike, TextOrBytes};

mod account;
mod asset;
#[cfg(feature = "polymesh-client")]
mod client;
mod curve_tree;
mod key_file;
mod keys;
#[cfg(feature = "polymesh-client")]
mod polymesh_api;
mod recovery;
mod settlement;
#[cfg(test)]
mod test_support;

// Re-export main types
pub use account::*;
pub use asset::*;
#[cfg(feature = "polymesh-client")]
pub use client::*;
pub use curve_tree::*;
pub use key_file::{
    decrypt_key_file, decrypt_key_file_js, encrypt_key_file, encrypt_key_file_js, DecryptedKeyFile,
};
pub use keys::*;
pub use recovery::bindings::nullifier_prefix;
pub use settlement::*;

/// Initialize the WASM module: sets up the console logger and the panic hook for better
/// error messages in the browser console.
///
/// It runs automatically when the module loads (`#[wasm_bindgen(start)]`) and is also
/// exported, so callers may call it again. It is idempotent: later calls do nothing.
/// Without this guard a second call re-registered the global logger, and `wasm_logger`
/// reported "attempted to set a logger after the logging system was already initialized"
/// with `console.error`.
#[wasm_bindgen(start)]
pub fn init() {
    static INIT: std::sync::Once = std::sync::Once::new();
    INIT.call_once(|| {
        wasm_logger::init(wasm_logger::Config::default());
        set_panic_hook();
    });
}

/// With the `console_error_panic_hook` feature (on by default), a panic is logged to the console
/// with its message instead of a bare "unreachable". Panics are bugs: every JavaScript-reachable
/// failure is a `DartWasmError`.
fn set_panic_hook() {
    #[cfg(feature = "console_error_panic_hook")]
    console_error_panic_hook::set_once();
}

/// Get the version of the polymesh-dart-wasm library
#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Rust API reports failures as `WasmError`s, with the code JavaScript would see. It used
    /// to return `JsValue` errors, which panic off wasm when they are built.
    #[test]
    fn rust_api_failures_are_wasm_errors_off_wasm() {
        let code = |e: WasmError| e.code;
        assert_eq!(
            MasterSeed::from_mnemonic("not a mnemonic".into(), None)
                .map_err(code)
                .err(),
            Some(ErrorCode::InvalidInput)
        );
        assert_eq!(
            MasterSeed::from_bytes(vec![1, 2, 3]).map_err(code).err(),
            Some(ErrorCode::InvalidInput)
        );
        assert_eq!(
            AccountKeys::from_secret_key_hex("0xzz".into())
                .map_err(code)
                .err(),
            Some(ErrorCode::InvalidInput)
        );
        assert_eq!(
            AccountAssetState::from_bytes(&[1, 2, 3])
                .map_err(code)
                .err(),
            Some(ErrorCode::UnsupportedStateVersion)
        );
        assert_eq!(
            AccountPublicKey::from_hex("0xzz").map_err(code).err(),
            Some(ErrorCode::InvalidInput)
        );
        assert_eq!(
            AccountPublicKey::from_bytes(&[1, 2, 3]).map_err(code).err(),
            Some(ErrorCode::DecodeFailed)
        );
        assert_eq!(
            SettlementLegEncrypted::from_bare_hex("0xzz")
                .map_err(code)
                .err(),
            Some(ErrorCode::InvalidInput)
        );
        assert_eq!(
            decrypt_key_file("{".into(), "pw".into())
                .map_err(code)
                .err(),
            Some(ErrorCode::InvalidInput)
        );
        // A key file round trip runs natively too.
        let keys = MasterSeed::from_bytes(vec![7; 32])
            .unwrap()
            .derive_account_keys_at(0)
            .unwrap();
        let file = encrypt_key_file(&keys, "pw".into(), "n".into(), None).unwrap();
        assert_eq!(
            decrypt_key_file(file.clone(), "wrong".into())
                .map_err(code)
                .err(),
            Some(ErrorCode::InvalidPassword)
        );
        assert!(decrypt_key_file(file, "pw".into()).is_ok());
        // Its constructor parses JavaScript values; the builder is assembled from its parts.
        let mut builder = AssetLeafPathBuilder {
            tree: polymesh_dart::curve_tree::CurveTreeWithBackend::new_with_backend(
                LeafPathBuilder::new(0, 1, 1).unwrap(),
            )
            .unwrap(),
        };
        assert_eq!(
            builder.set_root(&[1, 2, 3]).map_err(code).err(),
            Some(ErrorCode::DecodeFailed)
        );
    }
}
