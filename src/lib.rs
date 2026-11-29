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

#[cfg(feature = "polymesh-client")]
use polymesh_api_client::IdentityId;

#[cfg(not(feature = "polymesh-client"))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct IdentityId(pub [u8; 32]);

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

/// Converts between two types with the same SCALE encoding. `T2` must decode all of `t1`'s
/// bytes: a value with bytes left over (such as a chain struct with more fields than the native
/// type) has a different encoding, and fails like one that doesn't decode.
pub fn scale_convert<T1: codec::Encode, T2: codec::Decode>(t1: &T1) -> WasmResult<T2> {
    let buf = t1.encode();
    crate::core::codec::decode_exact_with(&buf, |cause| {
        format!(
            "The two types don't have compatible SCALE encoding: {}",
            cause
        )
    })
    .map_err(|e| WasmError::internal(e.message))
}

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
