// The polymesh-dart proof parameter types nest typenum deeply; the default limit of 128 trips the
// `recursion_depth_exceeding_limit` future-incompatibility lint.
#![recursion_limit = "256"]

use polymesh_dart::{Balance, SettlementRef};
use wasm_bindgen::prelude::*;

#[cfg(feature = "polymesh-client")]
use polymesh_api_client::{BlockHash, IdentityId};

#[cfg(not(feature = "polymesh-client"))]
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct IdentityId(pub [u8; 32]);

pub mod error;
pub use error::*;

mod account;
mod asset;
#[cfg(feature = "polymesh-client")]
mod client;
mod curve_tree;
mod key_file;
mod keys;
// Its `getter_with_clone` structs get generated `.clone()` getters for their `Copy` fields too.
#[allow(clippy::clone_on_copy)]
mod settlement;
#[cfg(test)]
mod test_support;
mod utils;

// Re-export main types
pub use account::*;
pub use asset::*;
#[cfg(feature = "polymesh-client")]
pub use client::*;
pub use curve_tree::*;
pub use key_file::{decrypt_key_file, encrypt_key_file, DecryptedKeyFile};
pub use keys::*;
pub use settlement::*;

pub fn scale_convert<T1: codec::Encode, T2: codec::Decode>(t1: &T1) -> T2 {
    let buf = t1.encode();
    T2::decode(&mut &buf[..]).expect("The two types don't have compatible SCALE encoding")
}

/// Conver `JsValue` (String or `N` byte array) to `N` length array
pub fn jsvalue_to_array<const N: usize>(value: &JsValue) -> Result<[u8; N], JsValue> {
    if let Some(js_str) = value.as_string() {
        let hex_str = polymesh_dart::strip_hex_prefix(&js_str);
        if hex_str.len() != N * 2 {
            return Err(JsValue::from_str(&format!(
                "Byte array must be {} bytes ({} hex characters)",
                N,
                N * 2
            )));
        }
        let mut array = [0u8; N];
        hex::decode_to_slice(hex_str, &mut array).map_err(|e| {
            JsValue::from_str(&format!(
                "Failed to decode byte array from hex string: {}",
                e
            ))
        })?;
        Ok(array)
    } else {
        let uint8_array = js_sys::Uint8Array::new(value);
        if uint8_array.length() != N as u32 {
            return Err(JsValue::from_str(&format!(
                "Byte array must be {} bytes ({} hex characters)",
                N,
                N * 2
            )));
        }
        let mut array = [0u8; N];
        uint8_array.copy_to(&mut array);
        Ok(array)
    }
}

/// Convert JsValue (String or 32 byte array) to IdentityId
pub fn jsvalue_to_identity_id(value: &JsValue) -> Result<IdentityId, JsValue> {
    Ok(IdentityId(jsvalue_to_array(value)?))
}

/// Convert IdentityId to JsValue (hex string)
pub fn identity_id_to_jsvalue(did: &IdentityId) -> JsValue {
    JsValue::from_str(&format!("0x{}", hex::encode(did.0)))
}

/// Convert `JsValue` (String or 32 byte array) to `SettlementRef`
pub fn jsvalue_to_settlement_ref(value: &JsValue) -> Result<SettlementRef, JsValue> {
    let bytes = jsvalue_to_array::<32>(value)?;
    Ok(SettlementRef(bytes))
}

/// Proof context for a bundle that `submitter` submits, or the empty context when `submitter` is
/// `None`, `null` or `undefined`. `submitter` is a 32-byte account ID as a hex string or `Uint8Array`.
pub fn submitter_context(submitter: Option<JsValue>) -> Result<Vec<u8>, JsValue> {
    match submitter.filter(|v| !v.is_null_or_undefined()) {
        Some(submitter) => Ok(polymesh_dart::non_relayer_batch_proof_context(
            &jsvalue_to_array::<32>(&submitter)?,
        )),
        None => Ok(Vec::new()),
    }
}

/// Convert `SettlementRef` to `JsValue` (hex string)
pub fn settlement_ref_to_jsvalue(settlement_ref: &SettlementRef) -> JsValue {
    JsValue::from_str(&format!("0x{}", hex::encode(settlement_ref.0)))
}

/// Convert `BlockHash` to `JsValue`
#[cfg(feature = "polymesh-client")]
pub fn block_hash_to_jsvalue(hash: Option<BlockHash>) -> JsValue {
    match hash {
        Some(h) => JsValue::from_str(&format!("0x{}", hex::encode(h.0))),
        None => JsValue::NULL,
    }
}

/// Decode a hex string (with optional "0x"/"0X" prefix) into bytes
pub fn hex_to_bytes(hex_str: &str) -> Result<Vec<u8>, JsValue> {
    hex::decode(polymesh_dart::strip_hex_prefix(hex_str))
        .map_err(|e| JsValue::from_str(&format!("Invalid hex string: {}", e)))
}

/// Convert JS string or byte array to `Vec<u8>`
pub fn jsvalue_to_bytes(value: &JsValue) -> Result<Vec<u8>, JsValue> {
    if let Some(js_str) = value.as_string() {
        if js_str.starts_with("0x") {
            let bytes = hex::decode(js_str.trim_start_matches("0x")).map_err(|e| {
                JsValue::from_str(&format!("Failed to decode bytes from hex string: {}", e))
            })?;
            Ok(bytes)
        } else {
            Ok(js_str.as_bytes().to_vec())
        }
    } else {
        let uint8_array = js_sys::Uint8Array::new(value);
        let mut bytes = vec![0u8; uint8_array.length() as usize];
        uint8_array.copy_to(&mut bytes);
        Ok(bytes)
    }
}

/// Convert bytes to a JS string (if the bytes are valid UTF-8) or hex string
pub fn bytes_to_jsvalue(bytes: &[u8]) -> JsValue {
    match std::str::from_utf8(bytes) {
        Ok(s) => JsValue::from_str(s),
        Err(_) => JsValue::from_str(&format!("0x{}", hex::encode(bytes))),
    }
}

/// Convert `JsValue` to `Balance`
///
/// Accepts:
/// - JavaScript number up to `Number.MAX_SAFE_INTEGER` (e.g., `1000`)
/// - JavaScript BigInt (e.g., `1000n`)
/// - Decimal string (e.g., `"1000"`)
/// - Hex string with 0x prefix (e.g., `"0x3e8"`)
pub fn jsvalue_to_balance(value: &JsValue) -> Result<Balance, JsValue> {
    // Try as number first
    if let Some(num) = value.as_f64() {
        if num < 0.0 || num > js_sys::Number::MAX_SAFE_INTEGER || num.fract() != 0.0 {
            return Err(JsValue::from_str(
                "Balance number must be a non-negative integer no greater than Number.MAX_SAFE_INTEGER. Use a BigInt for larger values",
            ));
        }
        return Ok(num as u64);
    }

    // Try as BigInt
    if let Ok(bigint) = js_sys::BigInt::new(value) {
        let bigint_str = format!("{}", bigint);
        return bigint_str
            .parse::<u64>()
            .map_err(|e| JsValue::from_str(&format!("BigInt out of range for u64: {}", e)));
    }

    // Try as string (decimal or hex)
    if let Some(s) = value.as_string() {
        let s = s.trim();

        // Handle hex string
        if let Some(hex_str) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
            return u64::from_str_radix(hex_str, 16)
                .map_err(|e| JsValue::from_str(&format!("Invalid hex balance: {}", e)));
        }

        // Handle decimal string
        return s
            .parse::<u64>()
            .map_err(|e| JsValue::from_str(&format!("Invalid decimal balance: {}", e)));
    }

    Err(JsValue::from_str(
        "Balance must be a number, BigInt, decimal string (e.g., \"1000\"), or hex string (e.g., \"0x3e8\")"
    ))
}

/// Convert `Balance` to `JsValue`. Returns a number up to `Number.MAX_SAFE_INTEGER` and a `BigInt`
/// above it.
pub fn balance_to_jsvalue(balance: Balance) -> JsValue {
    if balance <= js_sys::Number::MAX_SAFE_INTEGER as u64 {
        JsValue::from_f64(balance as f64)
    } else {
        js_sys::BigInt::from(balance).into()
    }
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
        utils::set_panic_hook();
    });
}

/// Get the version of the polymesh-dart-wasm library
#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}
