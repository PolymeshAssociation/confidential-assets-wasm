//! Conversions between JavaScript values and Rust types, at the binding boundary.
//!
//! Each `parse_*` checks the JavaScript type itself instead of relying on a coercion: wasm-bindgen
//! and the `js_sys` constructors read `true` as 1, `[5]` as 5, `""` as 0 and a number `n` as `n`
//! zero bytes, and these reject all of them with `InvalidInput`. The pure parsing behind them is
//! in `crate::core`.

use core::ops::RangeInclusive;

use codec::Decode;
use polymesh_dart::{
    AccountPublicKey as NativeAccountPublicKey, AccountPublicKeys as NativeAccountPublicKeys,
    AssetKeys as NativeAssetKeys, Balance, EncryptionPublicKey as NativeEncryptionPublicKey,
    LegRef, SettlementRef,
};
use wasm_bindgen::convert::TryFromJsValue;
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen::{JsCast, JsValue};

use crate::core::codec::{decode_exact_with, hex_decode, hex_decode_with, hex_encode};
use crate::core::parse::{
    balance_error, balance_from_f64, balance_from_str, one_of_error, one_of_from_f64, u64_error,
    uint_error, uint_from_f64,
};
use crate::keys::{
    check_account_public_key, check_account_public_keys, check_asset_keys,
    check_encryption_public_key,
};
use crate::{
    AccountPublicKey, AccountPublicKeys, EncryptionPublicKey, ErrorCode, IdentityId, LegCheck,
    WasmError, WasmResult,
};

/// A balance argument named `name` (its JavaScript name, such as `amount` or `maxAmount`): a
/// `bigint` from 0 to 2^64 - 1 (read as [`parse_u64`] reads one), a `number` that is a
/// non-negative integer no greater than `Number.MAX_SAFE_INTEGER`, or a string of decimal digits
/// or `0x`/`0X` and hex digits, with surrounding whitespace ignored. Anything else, including
/// booleans, arrays and `""`, is `InvalidInput` `Invalid {name}: expected …, not …`.
pub fn parse_balance(v: &JsValue, name: &str) -> WasmResult<Balance> {
    if v.is_bigint() {
        return parse_u64(v, name);
    }
    if let Some(n) = v.as_f64() {
        return balance_from_f64(n, name);
    }
    if let Some(s) = v.as_string() {
        return balance_from_str(&s, name);
    }
    Err(balance_error(name, &describe(v)))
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
    read_array(v)
        .ok_or_else(not_array)?
        .iter()
        .map(element)
        .collect()
}

/// The elements of `v` if it is an array (`Array.isArray`), read through `Reflect`; `None` if it
/// isn't one, or if reading it throws (a revoked `Proxy`, or a `Proxy` trap or getter of its
/// `length` or an element). A hole is `undefined`.
///
/// NOTE: this is the one place that reads a caller's array. Use it, never
/// `js_sys::Array::is_array`, `dyn_ref::<js_sys::Array>()` or `Array::from` on a value a caller
/// passed: they aren't `catch` imports, so a throw would pass through the wasm frames and leave a
/// `&self` borrow held for good.
pub fn read_array(v: &JsValue) -> Option<Vec<JsValue>> {
    if is_array(v) != Some(true) {
        return None;
    }
    let length = read_property(v, "length")?
        .as_f64()
        .filter(|n| n.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(n))?;
    (0..length as u32)
        .map(|i| js_sys::Reflect::get_u32(v, i).ok())
        .collect()
}

/// `v[name]`, read with `Reflect.get`; `None` if the read throws (a getter or `Proxy` trap that
/// throws, or a revoked `Proxy`). `v` must be an object.
pub fn read_property(v: &JsValue, name: &str) -> Option<JsValue> {
    js_sys::Reflect::get(v, &JsValue::from_str(name)).ok()
}

/// An optional argument: `None` if it is absent, `null` or `undefined`, otherwise `parse(v)`.
pub fn optional<T>(
    v: Option<JsValue>,
    parse: impl FnOnce(&JsValue) -> WasmResult<T>,
) -> WasmResult<Option<T>> {
    v.filter(|v| !v.is_null_or_undefined())
        .map(|v| parse(&v))
        .transpose()
}

/// An optional string argument, read as [`parse_string`] reads one: `null` or `undefined` is
/// `None`.
pub fn parse_optional_string(v: Option<JsValue>, name: &str) -> WasmResult<Option<String>> {
    optional(v, |v| parse_string(v, name))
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
    parse_uint(v, name, 0..=u32::MAX)
}

/// A `u8` argument (a leg ID, a tree height), read as [`parse_u32`] reads one: an integer from 0
/// to 255.
pub fn parse_u8(v: &JsValue, name: &str) -> WasmResult<u8> {
    // At most 255, so the cast is exact.
    Ok(parse_uint(v, name, 0..=u8::MAX.into())? as u8)
}

/// An optional `u32` argument, read as [`parse_u32`] reads one: `null` or `undefined` is `None`.
pub fn parse_optional_u32(v: Option<JsValue>, name: &str) -> WasmResult<Option<u32>> {
    optional(v, |v| parse_u32(v, name))
}

/// A `u64` argument named `name` (its JavaScript name, such as `leafIndex`): a `bigint` from 0 to
/// 2^64 - 1. Nothing is coerced or wrapped: `-1n`, `2n ** 64n`, `7`, `"7"`, `true` and `null` are
/// `InvalidInput` `Invalid {name}: expected a bigint from 0 to 2^64 - 1, not …`.
///
/// NOTE: an exported function takes a `u64` argument as a `JsValue` (typed `bigint` in the
/// `.d.ts`) and reads it with this, never as a `u64`. wasm-bindgen's glue for a `u64` converts
/// with ToBigInt64, so `-1n` is 2^64 - 1, `2n ** 64n` is 0, `"7"` is 7 and `true` is 1, and a
/// `number` throws a `TypeError` that isn't a `DartWasmError`.
pub fn parse_u64(v: &JsValue, name: &str) -> WasmResult<u64> {
    // wasm-bindgen's own exact conversion: `None` unless `v` is a `bigint` in range.
    u64::try_from_js_value_ref(v).ok_or_else(|| u64_error(name, &describe_integer(v)))
}

/// [`describe`], with a `bigint` shown as its value (`-1n`) rather than as "a bigint".
fn describe_integer(v: &JsValue) -> String {
    if v.is_bigint() {
        if let Ok(decimal) = v.unchecked_ref::<js_sys::BigInt>().to_string(10) {
            return format!("{}n", String::from(decimal));
        }
    }
    describe(v)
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
    optional(v, |v| parse_bool(v, name))
}

/// An integer argument in `range`, read as [`parse_u32`] reads one: `Invalid {name}: expected an
/// integer from {min} to {max}, not …`.
pub fn parse_uint(v: &JsValue, name: &str, range: RangeInclusive<u32>) -> WasmResult<u32> {
    match v.as_f64() {
        Some(n) => uint_from_f64(n, name, range),
        None => Err(uint_error(name, range, &describe(v))),
    }
}

/// An integer argument that must be one of `allowed` (such as a mnemonic word count), read as
/// [`parse_u32`] reads one: `Invalid {name}: expected 12, 15, 18, 21 or 24, not …`.
pub fn parse_one_of(v: &JsValue, name: &str, allowed: &[u32]) -> WasmResult<u32> {
    match v.as_f64() {
        Some(n) => one_of_from_f64(n, name, allowed),
        None => Err(one_of_error(name, allowed, &describe(v))),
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
    let bytes = match v.as_string() {
        Some(s) => hex_decode_with(&s, |cause| {
            format!("Failed to decode byte array from hex string: {}", cause)
        })?,
        None => uint8_array_bytes(v).ok_or_else(not_bytes)?,
    };
    bytes.try_into().map_err(|_| wrong_length())
}

/// Parses a 32-byte identity (DID).
pub fn parse_did(v: &JsValue) -> WasmResult<IdentityId> {
    Ok(IdentityId(parse_array(v)?))
}

/// Parses a 32-byte settlement reference.
pub fn parse_settlement_ref(v: &JsValue) -> WasmResult<SettlementRef> {
    Ok(SettlementRef(parse_array(v)?))
}

/// A leg proof builder's `legRef` argument, a `LegRefLike` `{ settlementRef, legId }`: an
/// [`OptionsObject`] (so a plain object, such as a proof's `legRef()`; other properties are
/// ignored). `settlementRef` is read as [`parse_settlement_ref`] reads one, its error prefixed
/// `Invalid settlementRef: `, and `legId` as [`parse_u8`] reads one.
pub fn parse_leg_ref(v: &JsValue) -> WasmResult<LegRef> {
    let leg_ref = OptionsObject::parse(v, "legRef", "{ settlementRef, legId }")?;
    let settlement_ref = parse_settlement_ref(&leg_ref.get("settlementRef")?)
        .map_err(|e| WasmError::new(e.code, format!("Invalid settlementRef: {}", e.message)))?;
    let leg_id = parse_u8(&leg_ref.get("legId")?, "legId")?;
    Ok(LegRef::new(settlement_ref, leg_id))
}

/// A leg proof builder's `check` argument, a `LegCheck` `{ assetId, amount? }`: an
/// [`OptionsObject`] whose `assetId` is read as [`parse_u32`] reads one, and whose `amount`, if
/// present (not `null` or `undefined`), as [`parse_balance`] reads one.
pub fn parse_leg_check(v: &JsValue) -> WasmResult<LegCheck> {
    let check = OptionsObject::parse(v, "leg check", "{ assetId, amount? }")?;
    let asset_id = parse_u32(&check.get("assetId")?, "assetId")?;
    let amount = check
        .field("amount")?
        .map(|amount| parse_balance(&amount, "amount"))
        .transpose()?;
    Ok(LegCheck { asset_id, amount })
}

/// An identity as `0x` + lowercase hex.
pub fn did_to_js(did: &IdentityId) -> JsValue {
    JsValue::from_str(&hex_encode(&did.0))
}

/// A settlement reference as `0x` + lowercase hex.
pub fn settlement_ref_to_js(settlement_ref: &SettlementRef) -> JsValue {
    JsValue::from_str(&hex_encode(&settlement_ref.0))
}

/// A block hash as `0x` + lowercase hex.
#[cfg(feature = "polymesh-client")]
pub fn block_hash_to_js(hash: &polymesh_api_client::BlockHash) -> JsValue {
    JsValue::from_str(&hex_encode(&hash.0))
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
            return hex_decode_with(&s, |cause| {
                format!("Failed to decode bytes from hex string: {}", cause)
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

    /// `Object.getPrototypeOf(v)`, imported with `catch`: a `Proxy`'s `getPrototypeOf` trap may
    /// throw.
    #[wasm_bindgen(catch, js_namespace = Object, js_name = getPrototypeOf)]
    fn try_get_prototype_of(v: &JsValue) -> Result<JsValue, JsValue>;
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

/// An options-object argument, such as `DecryptOptions` or `ObservedTransition`: a plain object
/// whose fields are read with `Reflect.get`. Other properties are ignored.
///
/// A plain object is one whose prototype is `null` (`Object.create(null)`) or has the prototype
/// `null`: `Object.prototype`, of this realm or of another (a `vm` context, an iframe), whose
/// objects have their own `Object.prototype`. A class instance, such as a key or a
/// `Uint8Array`, has a prototype chain at least two deep, and is rejected.
///
/// Requiring a plain object means a value passed in the wrong place, such as a number, a key or
/// a `Uint8Array`, is `InvalidInput` instead of being read as an object with no fields. Every
/// error names the argument: `Invalid {name}: …`.
pub struct OptionsObject {
    object: JsValue,
    name: &'static str,
}

impl OptionsObject {
    /// Reads `v` as the options object `name` (`decrypt options`); `example` (`{ maxAmount }`)
    /// is shown in the error for a value that isn't an object. `null` or `undefined` is
    /// `InvalidInput`, like any other non-object.
    pub fn parse(v: &JsValue, name: &'static str, example: &str) -> WasmResult<OptionsObject> {
        let invalid =
            |reason: String| WasmError::invalid_input(format!("Invalid {}: {}", name, reason));
        if !v.is_object() || is_array(v) != Some(false) {
            return Err(invalid(format!(
                "expected an object such as {}, not {}",
                example,
                describe(v)
            )));
        }
        let prototype_of = |v: &JsValue| {
            try_get_prototype_of(v).map_err(|_| invalid("reading its prototype threw".into()))
        };
        let prototype = prototype_of(v)?;
        if !(prototype.is_null() || prototype_of(&prototype)?.is_null()) {
            return Err(invalid(format!(
                "expected a plain object such as {}, not a class instance (a key, a Uint8Array \
                 or another object)",
                example
            )));
        }
        Ok(OptionsObject {
            object: v.clone(),
            name,
        })
    }

    /// Reads an optional options object, as [`OptionsObject::parse`] does: `None` if it is
    /// absent, `null` or `undefined`.
    pub fn parse_optional(
        v: Option<JsValue>,
        name: &'static str,
        example: &str,
    ) -> WasmResult<Option<OptionsObject>> {
        optional(v, |v| OptionsObject::parse(v, name, example))
    }

    /// The field `field`, as it is (`undefined` if absent). A getter or `Proxy` trap that throws
    /// is `InvalidInput` `Invalid {name}: reading {field} threw`.
    pub fn get(&self, field: &str) -> WasmResult<JsValue> {
        read_property(&self.object, field).ok_or_else(|| {
            WasmError::invalid_input(format!("Invalid {}: reading {} threw", self.name, field))
        })
    }

    /// The optional field `field`: `None` if it is absent, `null` or `undefined`.
    pub fn field(&self, field: &str) -> WasmResult<Option<JsValue>> {
        Ok(Some(self.get(field)?).filter(|v| !v.is_null_or_undefined()))
    }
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
    /// The accepted forms, as the `InvalidInput` message lists them.
    forms: &'static str,
    /// Whether empty bytes are `InvalidInput` (v0.1 skipped an empty `Uint8Array` or `toU8a()`
    /// result for the single keys) rather than a decode error.
    empty_is_invalid: bool,
    /// The class's prototype, made once per thread from a default instance; `None` for a type
    /// with no class (`AssetKeys`).
    prototype: Option<fn() -> JsValue>,
}

impl KeyClass {
    /// The `InvalidInput` error of a value that is none of the class's forms.
    fn invalid(&self) -> WasmError {
        WasmError::invalid_input(format!(
            "Invalid {} input. Expected {}",
            self.name, self.forms
        ))
    }

    /// Decodes exactly one key value from `bytes`, given in the form `from` (`from hex string`):
    /// `DecodeFailed`, or `TrailingBytes` for data after the value, `Failed to decode {label}
    /// {from}: {cause}`.
    fn decode<T: Decode>(&self, bytes: &[u8], from: &str) -> WasmResult<T> {
        decode_exact_with(bytes, |cause| {
            format!("Failed to decode {} {}: {}", self.label, from, cause)
        })
    }

    /// An error of the object form, with `code`: `Failed to decode {label} from object:
    /// {cause}`, v0.1's (serde's) wording.
    fn object_error(&self, code: ErrorCode, cause: impl core::fmt::Display) -> WasmError {
        WasmError::new(
            code,
            format!("Failed to decode {} from object: {}", self.label, cause),
        )
    }
}

/// The forms a single key may be given in, other than an instance of its class: v0.1's message,
/// kept word for word, though an `ArrayBuffer` is accepted too. The class name follows.
macro_rules! key_forms {
    ($class:literal) => {
        concat!(
            "hex string, Uint8Array, Polkadot.js Codec with toU8a() method, or existing ",
            $class,
            " object"
        )
    };
}

/// The prototype of `instance`'s class. The instance is a default value made only for this (the
/// identity point, which no parser accepts): it never reaches a caller.
fn prototype_of(instance: JsValue) -> JsValue {
    js_sys::Object::get_prototype_of(&instance).into()
}

const ACCOUNT_PUBLIC_KEY: KeyClass = KeyClass {
    name: "AccountPublicKey",
    label: "account public key",
    forms: key_forms!("AccountPublicKey"),
    empty_is_invalid: true,
    prototype: Some(|| {
        thread_local!(static PROTOTYPE: JsValue =
            prototype_of(AccountPublicKey::from_native(Default::default()).into()));
        PROTOTYPE.with(JsValue::clone)
    }),
};

const ENCRYPTION_PUBLIC_KEY: KeyClass = KeyClass {
    name: "EncryptionPublicKey",
    label: "encryption public key",
    forms: key_forms!("EncryptionPublicKey"),
    empty_is_invalid: true,
    prototype: Some(|| {
        thread_local!(static PROTOTYPE: JsValue =
            prototype_of(EncryptionPublicKey::from_native(Default::default()).into()));
        PROTOTYPE.with(JsValue::clone)
    }),
};

const ACCOUNT_PUBLIC_KEYS: KeyClass = KeyClass {
    name: "AccountPublicKeys",
    label: "account public keys",
    forms: "hex string, Uint8Array, ArrayBuffer, Polkadot.js Codec with toU8a() method, an \
            object with accountPublicKey and encryptionPublicKey, or existing AccountPublicKeys \
            object",
    empty_is_invalid: false,
    prototype: Some(|| {
        thread_local!(static PROTOTYPE: JsValue = prototype_of(
            AccountPublicKeys::from_native(NativeAccountPublicKeys {
                enc: Default::default(),
                acct: Default::default(),
            })
            .into()
        ));
        PROTOTYPE.with(JsValue::clone)
    }),
};

const ASSET_KEYS: KeyClass = KeyClass {
    name: "AssetKeys",
    label: "asset keys",
    forms: "hex string, Uint8Array, ArrayBuffer, Polkadot.js Codec with toU8a() method, or an \
            object with encKeys (or enc_keys) and mediators",
    empty_is_invalid: false,
    prototype: None,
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
    let key = parse_key(v, class, None)?;
    check_account_public_key(&key, class.label)?;
    Ok(key)
}

/// Parses an encryption public key, as [`parse_account_public_key`] parses an account public
/// key: an `EncryptionPublicKey`, a hex string, a `Uint8Array`, an `ArrayBuffer` or a `Codec`.
pub fn parse_encryption_public_key(v: &JsValue) -> WasmResult<NativeEncryptionPublicKey> {
    let class = &ENCRYPTION_PUBLIC_KEY;
    let key = parse_key(v, class, None)?;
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
    let keys = parse_key(v, &ACCOUNT_PUBLIC_KEYS, Some(account_public_keys_object))?;
    check_account_public_keys(&keys)?;
    Ok(keys)
}

/// The `{ accountPublicKey, encryptionPublicKey }` form. Its errors are v0.1's (serde's), from
/// [`ObjectFields`]: a present field read before a missing one, the encryption key first.
fn account_public_keys_object(v: &JsValue) -> WasmResult<NativeAccountPublicKeys> {
    let form = ObjectFields::new(v, &ACCOUNT_PUBLIC_KEYS);
    let encryption = form.parse_field("encryptionPublicKey", parse_encryption_public_key)?;
    let account = form.parse_field("accountPublicKey", parse_account_public_key)?;
    Ok(NativeAccountPublicKeys {
        enc: encryption.ok_or_else(|| form.missing("encryptionPublicKey"))?,
        acct: account.ok_or_else(|| form.missing("accountPublicKey"))?,
    })
}

/// Parses an asset's keys (`AssetKeysLike`, as `new AssetState` takes them) from the SCALE
/// encoding of the chain's `confidentialAssets.keys(assetId)` value, as a hex string, a
/// `Uint8Array`, an `ArrayBuffer` or a Polkadot.js `Codec` (the `Keys` value itself, such as
/// `keys.unwrap()`), or from an object `{ encKeys, mediators }` (or `enc_keys`, the chain's
/// name): the auditor and mediator encryption public keys, each parsed by
/// [`parse_encryption_public_key`], and the mediator account public keys, each parsed by
/// [`parse_account_public_key`]. Every key must be a point on the curve other than the identity.
///
/// The bytes forms are decoded as the key classes decode theirs: exactly one value
/// (`DecodeFailed`, or `TrailingBytes` for data after it). Any other object is read as the object
/// form, whose errors are [`ObjectFields`]'s: a missing or duplicated (`encKeys` and `enc_keys`)
/// field is `DecodeFailed`, and a key that doesn't parse keeps the code it has on its own. A
/// number, boolean, array (including a number array of bytes), `null`, `undefined`, a revoked
/// `Proxy` and an object whose getter or `toU8a()` throws are `InvalidInput`.
pub fn parse_asset_keys(v: &JsValue) -> WasmResult<NativeAssetKeys> {
    let class = &ASSET_KEYS;
    let keys = parse_key(v, class, Some(asset_keys_object))?;
    check_asset_keys(&keys, class.label)?;
    Ok(keys)
}

/// The `{ encKeys | enc_keys, mediators }` form of `AssetKeys`. A missing field is named as the
/// chain names it (`enc_keys`).
fn asset_keys_object(v: &JsValue) -> WasmResult<NativeAssetKeys> {
    let form = ObjectFields::new(v, &ASSET_KEYS);
    let enc_keys = match (form.field("encKeys")?, form.field("enc_keys")?) {
        (Some(_), Some(_)) => {
            return Err(form
                .class
                .object_error(ErrorCode::DecodeFailed, "duplicate field `enc_keys`"))
        }
        (Some(keys), None) => Some(form.list("encKeys", &keys, parse_encryption_public_key)?),
        (None, Some(keys)) => Some(form.list("enc_keys", &keys, parse_encryption_public_key)?),
        (None, None) => None,
    };
    let mediators = form
        .field("mediators")?
        .map(|keys| form.list("mediators", &keys, parse_account_public_key))
        .transpose()?;
    Ok(NativeAssetKeys {
        enc_keys: enc_keys.ok_or_else(|| form.missing("enc_keys"))?,
        mediators: mediators.ok_or_else(|| form.missing("mediators"))?,
    })
}

/// The object form of a key type (`{ accountPublicKey, encryptionPublicKey }`, `{ encKeys,
/// mediators }`): its fields are read with `Reflect.get`, and its messages are v0.1's (serde's),
/// `Failed to decode {label} from object: …`.
///
/// - A field whose getter (or `Proxy` trap) throws is `InvalidInput` `… {field}: could not be
///   read`. (A `Proxy` whose every read throws, or a revoked one, is the class's `InvalidInput`
///   before the object form is tried, when its `toU8a` is read.)
/// - A field that is `undefined` is missing: `DecodeFailed` ``… missing field `{name}` ``.
/// - A field that doesn't parse keeps its parser's code (a key that isn't hex is `InvalidInput`,
///   one off the curve `DecodeFailed`, one with data after it `TrailingBytes`), as the same key
///   passed on its own would: `… {field}: {its message}`, with the element's index for a list
///   field (`mediators[1]`).
/// - A list field that isn't an array is `InvalidInput` `… {field}: expected an array, not …`,
///   and one that can't be read (a throwing `length` or element, a revoked `Proxy`) is
///   `InvalidInput` `… {field}: could not be read`.
struct ObjectFields<'a> {
    object: &'a JsValue,
    class: &'a KeyClass,
}

impl<'a> ObjectFields<'a> {
    fn new(object: &'a JsValue, class: &'a KeyClass) -> Self {
        ObjectFields { object, class }
    }

    /// The field `name`, or `None` if it is `undefined`.
    fn field(&self, name: &str) -> WasmResult<Option<JsValue>> {
        let value = read_property(self.object, name).ok_or_else(|| self.unreadable(name))?;
        Ok((!value.is_undefined()).then_some(value))
    }

    /// The field `name` parsed by `parse`, or `None` if it is `undefined`.
    fn parse_field<T>(
        &self,
        name: &str,
        parse: impl FnOnce(&JsValue) -> WasmResult<T>,
    ) -> WasmResult<Option<T>> {
        self.field(name)?
            .map(|value| parse(&value).map_err(|e| self.failed(name, e)))
            .transpose()
    }

    /// The list field `name`, whose value is `value`, each element parsed by `parse`.
    fn list<T, C: FromIterator<T>>(
        &self,
        name: &str,
        value: &JsValue,
        parse: impl Fn(&JsValue) -> WasmResult<T>,
    ) -> WasmResult<C> {
        let elements = read_array(value).ok_or_else(|| match is_array(value) {
            Some(false) => self.class.object_error(
                ErrorCode::InvalidInput,
                format!("{}: expected an array, not {}", name, describe(value)),
            ),
            // An array whose `length` or an element threw, or a revoked `Proxy`.
            _ => self.unreadable(name),
        })?;
        elements
            .iter()
            .enumerate()
            .map(|(i, element)| {
                parse(element).map_err(|e| self.failed(&format!("{}[{}]", name, i), e))
            })
            .collect()
    }

    fn failed(&self, field: &str, e: WasmError) -> WasmError {
        self.class
            .object_error(e.code, format!("{}: {}", field, e.message))
    }

    fn unreadable(&self, name: &str) -> WasmError {
        self.class.object_error(
            ErrorCode::InvalidInput,
            format!("{}: could not be read", name),
        )
    }

    fn missing(&self, name: &str) -> WasmError {
        self.class
            .object_error(ErrorCode::DecodeFailed, format!("missing field `{}`", name))
    }
}

/// Reads a key type's object form, which any object that is no other form is read as.
type ObjectForm<T> = fn(&JsValue) -> WasmResult<T>;

/// Decodes a key type's value from any of its forms: a hex string, an instance of `class`, a
/// `Uint8Array`, an `ArrayBuffer`, a `Codec`, or (if `object` is given) the object form it reads.
/// Every bytes form, hex included, is decoded by [`KeyClass::decode`], so the same bytes give the
/// same error in every form.
fn parse_key<T: Decode>(
    v: &JsValue,
    class: &KeyClass,
    object: Option<ObjectForm<T>>,
) -> WasmResult<T> {
    if let Some(s) = v.as_string() {
        let bytes = hex_decode_with(&s, |cause| {
            format!(
                "Failed to decode {} from hex string: {}",
                class.label, cause
            )
        })?;
        return class.decode(&bytes, "from hex string");
    }
    // A number, boolean, array, `null` or `undefined` is not coerced to bytes.
    if !is_non_array_object(v) {
        return Err(class.invalid());
    }
    let decode = |bytes: Vec<u8>, from: &str| -> WasmResult<T> {
        // v0.1 skipped empty bytes in these forms (not in hex), so they are no key at all.
        if bytes.is_empty() && class.empty_is_invalid {
            return Err(class.invalid());
        }
        class.decode(&bytes, from)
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
    let to_u8a = read_property(v, "toU8a").ok_or_else(|| class.invalid())?;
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
    let Some(prototype) = class.prototype.map(|prototype| prototype()) else {
        return Ok(None);
    };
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
