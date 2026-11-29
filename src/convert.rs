//! Conversions between JavaScript values and Rust types, at the binding boundary.
//!
//! Each `parse_*` checks the JavaScript type itself instead of relying on a coercion: wasm-bindgen
//! and the `js_sys` constructors read `true` as 1, `[5]` as 5, `""` as 0 and a number `n` as `n`
//! zero bytes, and these reject all of them with `InvalidInput`. The pure parsing behind them is
//! in `crate::core`.

use codec::Decode;
use polymesh_dart::{
    AccountPublicKey as NativeAccountPublicKey, AccountPublicKeys as NativeAccountPublicKeys,
    Balance, EncryptionPublicKey as NativeEncryptionPublicKey, SettlementRef,
};
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen::{JsCast, JsValue};

use crate::core::codec::{
    decode_exact, decode_exact_with, hex_decode, hex_encode, strip_hex_prefix,
};
use crate::core::parse::{
    balance_from_bigint_decimal, balance_from_f64, balance_from_str, uint_error, uint_from_f64,
};
use crate::keys::{check_account_public_key, check_encryption_public_key, hex_key_error_code};
use crate::{
    AccountPublicKey, AccountPublicKeys, EncryptionPublicKey, IdentityId, WasmError, WasmResult,
};

/// Parses a balance from a `bigint` (0 to 2^64 - 1), a `number` (a non-negative integer no
/// greater than `Number.MAX_SAFE_INTEGER`), or a string (decimal, or `0x`/`0X` hex, with
/// surrounding whitespace ignored). Anything else, including booleans, arrays and `""`, is
/// `InvalidInput`.
pub fn parse_balance(v: &JsValue) -> WasmResult<Balance> {
    if v.is_bigint() {
        let decimal = String::from(
            v.unchecked_ref::<js_sys::BigInt>()
                .to_string(10)
                .map_err(|_| WasmError::internal("Failed to format a BigInt as decimal"))?,
        );
        return balance_from_bigint_decimal(&decimal);
    }
    if let Some(n) = v.as_f64() {
        return balance_from_f64(n);
    }
    if let Some(s) = v.as_string() {
        return balance_from_str(&s);
    }
    Err(WasmError::invalid_input(
        "Balance must be a number, BigInt, decimal string (e.g., \"1000\"), or hex string (e.g., \"0x3e8\")",
    ))
}

/// A balance as a JavaScript `bigint`, whatever its size.
pub fn balance_to_js(b: Balance) -> JsValue {
    js_sys::BigInt::from(b).into()
}

/// Parses bytes from a `Uint8Array`, or a hex string with an optional `0x`/`0X` prefix. A number,
/// an array or any other object is `InvalidInput`.
pub fn parse_bytes(v: &JsValue) -> WasmResult<Vec<u8>> {
    if let Some(s) = v.as_string() {
        return hex_decode(&s);
    }
    uint8_array_bytes(v).ok_or_else(not_bytes)
}

/// The contents of `v` if it is a `Uint8Array`, otherwise `None`.
///
/// The bytes are read from a copy made by `new Uint8Array(v)`, which reads `v`'s contents and
/// length from its internal slots: a `length` property defined on `v` itself, such as a getter
/// that throws or changes, is never run. A typed array whose buffer is detached is `None`.
pub fn uint8_array_bytes(v: &JsValue) -> Option<Vec<u8>> {
    // `isView` checks for a real typed array (an internal slot), so a `Proxy` or an object
    // that only inherits from `Uint8Array.prototype` isn't read element by element.
    if !v.is_instance_of::<js_sys::Uint8Array>() || !js_sys::ArrayBuffer::is_view(v) {
        return None;
    }
    copy_as_uint8_array(v)
}

/// The contents of `v` if it is an `ArrayBuffer`, otherwise `None` (including a detached one).
pub fn array_buffer_bytes(v: &JsValue) -> Option<Vec<u8>> {
    if !v.is_instance_of::<js_sys::ArrayBuffer>() {
        return None;
    }
    copy_as_uint8_array(v)
}

/// `new Uint8Array(v)`, called so that a throw (a detached buffer) is `None` rather than an
/// exception through the wasm frames.
///
/// For a typed array `v` that is a fresh copy, which is zeroed after reading. For an
/// `ArrayBuffer` it is a *view* of the caller's buffer, which must not be written: it is only
/// read.
fn copy_as_uint8_array(v: &JsValue) -> Option<Vec<u8>> {
    let constructor = js_sys::Uint8Array::new_with_length(0).constructor();
    let copy = js_sys::Reflect::construct(&constructor, &js_sys::Array::of1(v)).ok()?;
    let copy = copy.dyn_ref::<js_sys::Uint8Array>()?;
    let bytes = copy.to_vec();
    // A copy may hold a secret (`MasterSeed.fromBytes`): don't leave it for the GC. A view of the
    // caller's `ArrayBuffer` is theirs, and zeroing it would wipe their data.
    if !js_sys::Object::is(&copy.buffer(), v) {
        copy.fill(0, 0, copy.length());
    }
    Some(bytes)
}

/// The contents of a `Uint8Array` argument, read as [`uint8_array_bytes`] reads them; anything
/// else is `InvalidInput`.
///
/// NOTE: an exported function takes its byte arguments as a `JsValue` and reads them with this,
/// never as a `&[u8]`, `Vec<u8>` or `Box<[u8]>`. wasm-bindgen's glue for those calls
/// `malloc(arg.length)` and then `set(arg)`, so a `Uint8Array` whose own `length` lies writes
/// past the allocation and corrupts the wasm instance's memory.
pub fn parse_uint8_array(v: &JsValue) -> WasmResult<Vec<u8>> {
    uint8_array_bytes(v).ok_or_else(|| WasmError::invalid_input("Expected a Uint8Array"))
}

/// The string argument `v` (named `name` in the error); anything else is `InvalidInput`
/// `Invalid {name}: expected a string`.
///
/// NOTE: an exported function takes a string argument that carries caller data as a `JsValue`
/// (typed `string` in the `.d.ts`) and reads it with this, never as a `&str` or `String`.
/// wasm-bindgen's release glue for those reads `arg.length` and `charCodeAt` from whatever it is
/// given, so a number or an object traps inside the allocator (`memory access out of bounds`,
/// `unreachable`) instead of throwing.
pub fn parse_string(v: &JsValue, name: &str) -> WasmResult<String> {
    v.as_string()
        .ok_or_else(|| WasmError::invalid_input(format!("Invalid {}: expected a string", name)))
}

/// The `roles` argument: an array of strings, each read with [`parse_string`]. Anything else is
/// `InvalidInput`. The length and elements are read through `Reflect`, which catches a `Proxy`
/// trap that throws.
pub fn parse_roles(roles: &JsValue) -> WasmResult<Vec<String>> {
    let not_array = || WasmError::invalid_input("Invalid roles: expected an array of strings");
    if !js_sys::Array::is_array(roles) {
        return Err(not_array());
    }
    let length = js_sys::Reflect::get(roles, &JsValue::from_str("length"))
        .ok()
        .and_then(|n| n.as_f64())
        .filter(|n| n.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(n))
        .ok_or_else(not_array)?;
    (0..length as u32)
        .map(|i| {
            let role = js_sys::Reflect::get_u32(roles, i).map_err(|_| not_array())?;
            parse_string(&role, "role")
        })
        .collect()
}

/// An array argument named `name`, each element read with `element`. A value that isn't an
/// array (or a revoked `Proxy`) is `InvalidInput` `Invalid {name}: expected an array of
/// {elements}`; an element's error is `element`'s. The length and elements are read through
/// `Reflect`, which catches a `Proxy` trap that throws.
///
/// NOTE: an exported function takes an array of class instances as a `JsValue` read with this,
/// never as a `Vec<T>` of an exported class. wasm-bindgen moves each element out of its JS
/// object for a `Vec<T>`, so the caller's objects are freed (`null pointer passed to rust` on
/// their next use).
pub fn parse_list<T>(
    v: &JsValue,
    name: &str,
    elements: &str,
    element: impl Fn(&JsValue) -> WasmResult<T>,
) -> WasmResult<Vec<T>> {
    let not_array = || {
        WasmError::invalid_input(format!(
            "Invalid {}: expected an array of {}",
            name, elements
        ))
    };
    if is_array(v) != Some(true) {
        return Err(not_array());
    }
    let length = js_sys::Reflect::get(v, &JsValue::from_str("length"))
        .ok()
        .and_then(|n| n.as_f64())
        .filter(|n| n.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(n))
        .ok_or_else(not_array)?;
    (0..length as u32)
        .map(|i| {
            let item = js_sys::Reflect::get_u32(v, i).map_err(|_| not_array())?;
            element(&item)
        })
        .collect()
}

/// An optional string argument, read as [`parse_string`] reads one: `null` or `undefined` is
/// `None`.
pub fn parse_optional_string(v: Option<JsValue>, name: &str) -> WasmResult<Option<String>> {
    v.filter(|v| !v.is_null() && !v.is_undefined())
        .map(|v| parse_string(&v, name))
        .transpose()
}

/// The proof context for a bundle that `submitter` submits, or the empty context when it is
/// `None`, `null` or `undefined`. `submitter` is a 32-byte account ID, parsed as [`parse_array`]
/// does: `InvalidInput` otherwise.
pub fn submitter_context(submitter: Option<&JsValue>) -> WasmResult<Vec<u8>> {
    match submitter.filter(|v| !v.is_null_or_undefined()) {
        Some(submitter) => Ok(polymesh_dart::non_relayer_batch_proof_context(
            &parse_array::<32>(submitter)?,
        )),
        None => Ok(Vec::new()),
    }
}

/// A `u32` argument named `name` (its JavaScript name, such as `assetId`): a `number` that is an
/// integer from 0 to 2^32 - 1. Nothing is coerced: `"1"`, `1n`, `true`, `null`, `-1` and `1.5`
/// are `InvalidInput` `Invalid {name}: expected an integer from 0 to 2^32 - 1, not …`.
///
/// NOTE: an exported function takes an integer argument as a `JsValue` (typed `number` in the
/// `.d.ts`) and reads it with this, never as a `u32`, `u8` or `usize`. wasm-bindgen's glue for
/// those applies `>>> 0` (or `& 0xff`), so `"1"` is 1 and `-1` is 2^32 - 1.
pub fn parse_u32(v: &JsValue, name: &str) -> WasmResult<u32> {
    parse_uint(v, name, u32::MAX)
}

/// A `u8` argument (a leg ID, a tree height), read as [`parse_u32`] reads one: an integer from 0
/// to 255.
pub fn parse_u8(v: &JsValue, name: &str) -> WasmResult<u8> {
    // At most 255, so the cast is exact.
    Ok(parse_uint(v, name, u8::MAX.into())? as u8)
}

/// An optional `u32` argument, read as [`parse_u32`] reads one: `null` or `undefined` is `None`.
pub fn parse_optional_u32(v: Option<JsValue>, name: &str) -> WasmResult<Option<u32>> {
    v.filter(|v| !v.is_null_or_undefined())
        .map(|v| parse_u32(&v, name))
        .transpose()
}

/// A boolean argument named `name` (its JavaScript name, such as `accept`): only `true` or
/// `false`. Nothing is coerced: `"false"`, `1`, `null` and an object such as a Polkadot.js
/// `bool` or `Option` Codec are `InvalidInput` `Invalid {name}: expected a boolean, not …`.
///
/// NOTE: an exported function takes a boolean argument as a `JsValue` (typed `boolean` in the
/// `.d.ts`) and reads it with this, never as a `bool`. wasm-bindgen's glue for a `bool` applies
/// JavaScript truthiness, so `"false"` and an `Option` Codec holding `None` are `true`.
pub fn parse_bool(v: &JsValue, name: &str) -> WasmResult<bool> {
    v.as_bool().ok_or_else(|| {
        WasmError::invalid_input(format!(
            "Invalid {}: expected a boolean, not {}",
            name,
            describe(v)
        ))
    })
}

/// An optional boolean argument, read as [`parse_bool`] reads one: `null` or `undefined` is
/// `None`.
pub fn parse_optional_bool(v: Option<JsValue>, name: &str) -> WasmResult<Option<bool>> {
    v.filter(|v| !v.is_null_or_undefined())
        .map(|v| parse_bool(&v, name))
        .transpose()
}

/// An integer argument from 0 to `max`, read as [`parse_u32`] reads one.
pub fn parse_uint(v: &JsValue, name: &str, max: u32) -> WasmResult<u32> {
    match v.as_f64() {
        Some(n) => uint_from_f64(n, name, max),
        None => Err(uint_error(name, max, &describe(v))),
    }
}

/// Parses exactly `N` bytes, as [`parse_bytes`] does.
pub fn parse_array<const N: usize>(v: &JsValue) -> WasmResult<[u8; N]> {
    let wrong_length = || {
        WasmError::invalid_input(format!(
            "Byte array must be {} bytes ({} hex characters)",
            N,
            N * 2
        ))
    };
    let mut array = [0u8; N];
    if let Some(s) = v.as_string() {
        let digits = strip_hex_prefix(&s);
        if digits.len() != N * 2 {
            return Err(wrong_length());
        }
        hex::decode_to_slice(digits, &mut array).map_err(|e| {
            WasmError::invalid_input(format!(
                "Failed to decode byte array from hex string: {}",
                e
            ))
        })?;
        return Ok(array);
    }
    let bytes = uint8_array_bytes(v).ok_or_else(not_bytes)?;
    if bytes.len() != N {
        return Err(wrong_length());
    }
    array.copy_from_slice(&bytes);
    Ok(array)
}

/// Parses a 32-byte identity (DID).
pub fn parse_did(v: &JsValue) -> WasmResult<IdentityId> {
    Ok(IdentityId(parse_array(v)?))
}

/// Parses a 32-byte settlement reference.
pub fn parse_settlement_ref(v: &JsValue) -> WasmResult<SettlementRef> {
    Ok(SettlementRef(parse_array(v)?))
}

/// An identity as `0x` + lowercase hex.
pub fn did_to_js(did: &IdentityId) -> JsValue {
    JsValue::from_str(&hex_encode(&did.0))
}

/// A settlement reference as `0x` + lowercase hex.
pub fn settlement_ref_to_js(settlement_ref: &SettlementRef) -> JsValue {
    JsValue::from_str(&hex_encode(&settlement_ref.0))
}

/// A block hash as `0x` + lowercase hex, or `null`.
#[cfg(feature = "polymesh-client")]
pub fn block_hash_to_js(hash: Option<polymesh_api_client::BlockHash>) -> JsValue {
    match hash {
        Some(h) => JsValue::from_str(&hex_encode(&h.0)),
        None => JsValue::NULL,
    }
}

/// Parses a memo: a `Uint8Array` is taken as is, and a string is its UTF-8 bytes. A string is
/// never hex-decoded, so `"0x12"` is the four bytes `30 78 31 32`.
pub fn parse_memo(v: &JsValue) -> WasmResult<Vec<u8>> {
    if let Some(s) = v.as_string() {
        return Ok(s.into_bytes());
    }
    uint8_array_bytes(v)
        .ok_or_else(|| WasmError::invalid_input("Memo must be a string or a Uint8Array"))
}

/// Parses asset data: a `Uint8Array` is taken as is, a string starting with `0x` or `0X` is
/// hex-decoded, and any other string is its UTF-8 bytes, so `"cafe"` is the four bytes
/// `63 61 66 65`. Only one prefix is stripped, so `"0x0x12"` is invalid hex. Invalid hex after
/// the prefix is `InvalidInput` with v0.1's message, `Failed to decode bytes from hex string: …`,
/// and any other value is `InvalidInput`.
pub fn parse_asset_data(v: &JsValue) -> WasmResult<Vec<u8>> {
    if let Some(s) = v.as_string() {
        if s.starts_with("0x") || s.starts_with("0X") {
            return hex::decode(strip_hex_prefix(&s)).map_err(|e| {
                WasmError::invalid_input(format!("Failed to decode bytes from hex string: {}", e))
            });
        }
        return Ok(s.into_bytes());
    }
    uint8_array_bytes(v)
        .ok_or_else(|| WasmError::invalid_input("Asset data must be a string or a Uint8Array"))
}

/// A short description of `v` for an error message: the value of a number, string, boolean,
/// `null` or `undefined`, otherwise its kind.
pub fn describe(v: &JsValue) -> String {
    if let Some(n) = v.as_f64() {
        n.to_string()
    } else if let Some(s) = v.as_string() {
        format!("{:?}", s)
    } else if let Some(b) = v.as_bool() {
        b.to_string()
    } else if v.is_null() {
        "null".to_string()
    } else if v.is_undefined() {
        "undefined".to_string()
    } else if is_array(v) == Some(true) {
        "an array".to_string()
    } else if v.is_bigint() {
        "a bigint".to_string()
    } else {
        "an object".to_string()
    }
}

#[wasm_bindgen]
extern "C" {
    /// `Array.isArray(v)`, imported with `catch`: it throws for a revoked `Proxy`, and an
    /// exception through the wasm frames would leave a `&self` borrow held for good.
    #[wasm_bindgen(catch, js_namespace = Array, js_name = isArray)]
    fn try_is_array(v: &JsValue) -> Result<bool, JsValue>;
}

/// `Array.isArray(v)`, or `None` if it throws (a revoked `Proxy`).
///
/// NOTE: use this, never `js_sys::Array::is_array` or `dyn_ref::<js_sys::Array>()` (which calls
/// `Array.isArray` too), on a value a caller passed.
pub fn is_array(v: &JsValue) -> Option<bool> {
    try_is_array(v).ok()
}

/// Whether `v` is an object (or function) other than an array: what a constructor may read
/// properties from, such as a Polkadot.js `Codec`'s `toU8a`. Numbers, booleans, strings, `null`,
/// `undefined`, arrays and a revoked `Proxy` are not.
pub fn is_non_array_object(v: &JsValue) -> bool {
    (v.is_object() || v.is_function()) && is_array(v) == Some(false)
}

fn not_bytes() -> WasmError {
    WasmError::invalid_input("Expected a Uint8Array or a hex string")
}

/// A public key class that the key parsers read.
struct KeyClass {
    /// The class name, for the `InvalidInput` message.
    name: &'static str,
    /// What the decode errors call the key, e.g. `account public key`.
    label: &'static str,
    /// The accepted forms other than an instance of the class, for the `InvalidInput` message.
    forms: &'static str,
    /// Whether empty bytes are `InvalidInput` (v0.1 skipped an empty `Uint8Array` or `toU8a()`
    /// result for the single keys) rather than a decode error.
    empty_is_invalid: bool,
    /// The class's prototype, made once per thread from a default instance.
    prototype: fn() -> JsValue,
}

impl KeyClass {
    fn invalid(&self) -> WasmError {
        WasmError::invalid_input(format!(
            "Invalid {} input. Expected {}, or existing {} object",
            self.name, self.forms, self.name
        ))
    }
}

/// The forms a single key may be given in, other than an instance of its class: v0.1's message,
/// kept word for word, though an `ArrayBuffer` is accepted too.
const KEY_FORMS: &str = "hex string, Uint8Array, Polkadot.js Codec with toU8a() method";

/// The prototype of `instance`'s class. The instance is a default value made only for this (the
/// identity point, which no parser accepts): it never reaches a caller.
fn prototype_of(instance: JsValue) -> JsValue {
    js_sys::Object::get_prototype_of(&instance).into()
}

const ACCOUNT_PUBLIC_KEY: KeyClass = KeyClass {
    name: "AccountPublicKey",
    label: "account public key",
    forms: KEY_FORMS,
    empty_is_invalid: true,
    prototype: || {
        thread_local!(static PROTOTYPE: JsValue =
            prototype_of(AccountPublicKey::from_native(Default::default()).into()));
        PROTOTYPE.with(JsValue::clone)
    },
};

const ENCRYPTION_PUBLIC_KEY: KeyClass = KeyClass {
    name: "EncryptionPublicKey",
    label: "encryption public key",
    forms: KEY_FORMS,
    empty_is_invalid: true,
    prototype: || {
        thread_local!(static PROTOTYPE: JsValue =
            prototype_of(EncryptionPublicKey::from_native(Default::default()).into()));
        PROTOTYPE.with(JsValue::clone)
    },
};

const ACCOUNT_PUBLIC_KEYS: KeyClass = KeyClass {
    name: "AccountPublicKeys",
    label: "account public keys",
    forms: "hex string, Uint8Array, ArrayBuffer, Polkadot.js Codec with toU8a() method, an \
            object with accountPublicKey and encryptionPublicKey",
    empty_is_invalid: false,
    prototype: || {
        thread_local!(static PROTOTYPE: JsValue = prototype_of(
            AccountPublicKeys::from_native(NativeAccountPublicKeys {
                enc: Default::default(),
                acct: Default::default(),
            })
            .into()
        ));
        PROTOTYPE.with(JsValue::clone)
    },
};

/// Parses an account public key from:
///
/// - an `AccountPublicKey` (an `instanceof` check against the class; the object is not
///   consumed);
/// - a hex string with an optional `0x`/`0X` prefix;
/// - a `Uint8Array` or an `ArrayBuffer`;
/// - a Polkadot.js `Codec` whose `toU8a()` returns a `Uint8Array`.
///
/// The bytes must be exactly one key (`DecodeFailed`, or `TrailingBytes` for data after it) and
/// a point on the curve other than the identity (`DecodeFailed`). Anything else, including empty
/// bytes, an `EncryptionPublicKey`, an `AccountPublicKeys`, a number, an array, a revoked `Proxy`,
/// and an object whose getter or `toU8a()` throws, is `InvalidInput`, with v0.1's message.
pub fn parse_account_public_key(v: &JsValue) -> WasmResult<NativeAccountPublicKey> {
    let class = &ACCOUNT_PUBLIC_KEY;
    let key = match v.as_string() {
        Some(s) => NativeAccountPublicKey::from_str(&crate::core::codec::lower_hex_prefix(&s))
            .map_err(|e| key_hex_error(class, &s, e))?,
        None => parse_key_bytes(v, class, None)?,
    };
    check_account_public_key(&key, class.label)?;
    Ok(key)
}

/// Parses an encryption public key, as [`parse_account_public_key`] parses an account public
/// key: an `EncryptionPublicKey`, a hex string, a `Uint8Array`, an `ArrayBuffer` or a `Codec`.
pub fn parse_encryption_public_key(v: &JsValue) -> WasmResult<NativeEncryptionPublicKey> {
    let class = &ENCRYPTION_PUBLIC_KEY;
    let key = match v.as_string() {
        Some(s) => NativeEncryptionPublicKey::from_str(&crate::core::codec::lower_hex_prefix(&s))
            .map_err(|e| key_hex_error(class, &s, e))?,
        None => parse_key_bytes(v, class, None)?,
    };
    check_encryption_public_key(&key, class.label)?;
    Ok(key)
}

/// Parses both public keys of an account from an `AccountPublicKeys`, the hex of its SCALE
/// encoding (the encryption key, then the account key), a `Uint8Array`, an `ArrayBuffer`, a
/// `Codec`, or an object `{ accountPublicKey, encryptionPublicKey }` whose fields are parsed by
/// [`parse_account_public_key`] and [`parse_encryption_public_key`] (the `toJs()` form). Both
/// keys must be points on the curve.
///
/// Any other object is read as the object form, as in v0.1: a missing field, or a field that
/// doesn't parse, is `DecodeFailed`.
pub fn parse_account_public_keys(v: &JsValue) -> WasmResult<NativeAccountPublicKeys> {
    let class = &ACCOUNT_PUBLIC_KEYS;
    let keys = match v.as_string() {
        Some(s) => decode_exact(&hex_decode(&s)?, "account public keys from hex string")?,
        None => parse_key_bytes(v, class, Some(account_public_keys_object))?,
    };
    check_encryption_public_key(&keys.enc, "encryption public key")?;
    check_account_public_key(&keys.acct, "account public key")?;
    Ok(keys)
}

/// The `{ accountPublicKey, encryptionPublicKey }` form. Its errors are v0.1's (serde's):
/// `DecodeFailed` `Failed to decode account public keys from object: …`, a present field read
/// before a missing one, the encryption key first.
fn account_public_keys_object(v: &JsValue) -> WasmResult<NativeAccountPublicKeys> {
    let failed = |cause: String| {
        WasmError::decode_failed(format!(
            "Failed to decode account public keys from object: {}",
            cause
        ))
    };
    let field = |name: &str| {
        let value = js_sys::Reflect::get(v, &JsValue::from_str(name))
            .map_err(|_| ACCOUNT_PUBLIC_KEYS.invalid())?;
        Ok::<_, WasmError>((!value.is_undefined()).then_some(value))
    };
    let encryption = field("encryptionPublicKey")?
        .map(|value| parse_encryption_public_key(&value))
        .transpose()
        .map_err(|e| failed(format!("encryptionPublicKey: {}", e.message)))?;
    let account = field("accountPublicKey")?
        .map(|value| parse_account_public_key(&value))
        .transpose()
        .map_err(|e| failed(format!("accountPublicKey: {}", e.message)))?;
    let missing = |name: &str| failed(format!("missing field `{}`", name));
    Ok(NativeAccountPublicKeys {
        enc: encryption.ok_or_else(|| missing("encryptionPublicKey"))?,
        acct: account.ok_or_else(|| missing("accountPublicKey"))?,
    })
}

/// The error for a key hex string that `from_str` rejected: `InvalidInput` if it isn't hex,
/// `DecodeFailed` if it is (the wrong length).
fn key_hex_error(class: &KeyClass, s: &str, e: polymesh_dart::Error) -> WasmError {
    WasmError::new(
        hex_key_error_code(s),
        format!("Failed to decode {} from hex string: {}", class.label, e),
    )
}

/// Reads a key type's object form, which any object that is no other form is read as.
type ObjectForm<T> = fn(&JsValue) -> WasmResult<T>;

/// Decodes a key given as anything but a string: an instance of `class`, a `Uint8Array`, an
/// `ArrayBuffer`, a `Codec`, or (if `object` is given) the object form it reads.
fn parse_key_bytes<T: Decode>(
    v: &JsValue,
    class: &KeyClass,
    object: Option<ObjectForm<T>>,
) -> WasmResult<T> {
    // A number, boolean, array, `null` or `undefined` is not coerced to bytes.
    if !is_non_array_object(v) {
        return Err(class.invalid());
    }
    let decode = |bytes: Vec<u8>, from: &str| -> WasmResult<T> {
        if bytes.is_empty() && class.empty_is_invalid {
            return Err(class.invalid());
        }
        decode_exact_with(&bytes, |cause| {
            format!("Failed to decode {} {}: {}", class.label, from, cause)
        })
    };
    if let Some(bytes) = instance_bytes(v, class)? {
        return decode(bytes, "from object");
    }
    if let Some(bytes) = uint8_array_bytes(v) {
        return decode(bytes, "from Uint8Array");
    }
    if let Some(bytes) = array_buffer_bytes(v) {
        return decode(bytes, "from ArrayBuffer");
    }
    let to_u8a =
        js_sys::Reflect::get(v, &JsValue::from_str("toU8a")).map_err(|_| class.invalid())?;
    if let Some(to_u8a) = to_u8a.dyn_ref::<js_sys::Function>() {
        let bytes = js_sys::Reflect::apply(to_u8a, v, &js_sys::Array::new())
            .map_err(|_| class.invalid())?;
        // Only a `Uint8Array` result counts: it is not coerced.
        let bytes = uint8_array_bytes(&bytes).ok_or_else(|| class.invalid())?;
        return decode(bytes, "from Codec.toU8a()");
    }
    match object {
        Some(object) => object(v),
        None => Err(class.invalid()),
    }
}

/// If `v instanceof` the class, its bytes from the class's own `toBytes()`; `None` if it isn't
/// an instance.
///
/// NOTE: wasm-bindgen's `TryFromJsValue` for an exported class moves the value out of the
/// object (its JS `__unwrap` calls `__destroy_into_raw`), so the caller's key would be unusable
/// afterwards. Instead this runs the same `instanceof` test, through `Reflect.apply` so that a
/// `Proxy` trap that throws isn't an exception through the wasm frames, and reads the key with
/// the method of the class's prototype, so a `toBytes` the object defines itself isn't used.
///
/// The trust model is wasm-bindgen's own `_assertClass` for a `&T` parameter. A value can pass
/// as another class's instance only by global tampering (redefining the class's
/// `Symbol.hasInstance` or its prototype's `toBytes`) or by a forged `__wbg_ptr`, such as one
/// copied from an `EncryptionPublicKey`. Either way the forger gets only bytes they could pass as
/// hex: the bytes still go through the exact decode and the curve check, and the borrow flag at
/// a forged address is taken and released symmetrically.
fn instance_bytes(v: &JsValue, class: &KeyClass) -> WasmResult<Option<Vec<u8>>> {
    let prototype = (class.prototype)();
    let read = |target: &JsValue, key: &JsValue| {
        js_sys::Reflect::get(target, key).map_err(|_| WasmError::internal("Failed to read a class"))
    };
    let constructor = read(&prototype, &JsValue::from_str("constructor"))?;
    let has_instance = read(&constructor, &js_sys::Symbol::has_instance())?;
    let has_instance = has_instance
        .dyn_ref::<js_sys::Function>()
        .ok_or_else(|| WasmError::internal("Symbol.hasInstance is not a function"))?;
    let is_instance = js_sys::Reflect::apply(has_instance, &constructor, &js_sys::Array::of1(v))
        .map_err(|_| class.invalid())?
        .is_truthy();
    if !is_instance {
        return Ok(None);
    }
    let to_bytes = read(&prototype, &JsValue::from_str("toBytes"))?;
    let to_bytes = to_bytes
        .dyn_ref::<js_sys::Function>()
        .ok_or_else(|| WasmError::internal("toBytes is not a function"))?;
    // A freed object throws `null pointer passed to rust`.
    let bytes =
        js_sys::Reflect::apply(to_bytes, v, &js_sys::Array::new()).map_err(|_| class.invalid())?;
    uint8_array_bytes(&bytes)
        .map(Some)
        .ok_or_else(|| WasmError::internal("toBytes did not return a Uint8Array"))
}
