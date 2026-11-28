//! `wasm_codec!`: the uniform SCALE byte and hex codec of the exported types.

/// Generates the codec methods of a `#[wasm_bindgen]` type that wraps a SCALE-encodable native
/// value, in their own `#[wasm_bindgen] impl` block:
///
/// - `toBytes(): Uint8Array`: the SCALE encoding;
/// - `fromBytes(bytes: Uint8Array)`: copies the bytes from the typed array's contents (a
///   `JsValue` read by [`parse_uint8_array`](crate::convert::parse_uint8_array), never
///   wasm-bindgen's `&[u8]` glue; anything but a `Uint8Array` is `InvalidInput`), then decodes
///   exactly one value with
///   [`decode_exact`](crate::core::codec::decode_exact), so bytes that don't decode are
///   `DecodeFailed` and data after the value is `TrailingBytes`, each with the message
///   `Failed to decode {label}: {cause}`;
/// - `toHex(): string`: `0x` + the lowercase hex of `toBytes()`;
/// - `fromHex(hex: string)`: the hex (with a `0x` or `0X` prefix, or none) decoded as by
///   `fromBytes`. Invalid hex is `InvalidInput` (`Invalid hex string: …`). The argument is a
///   `JsValue` read by [`parse_string`](crate::convert::parse_string), never wasm-bindgen's
///   `&str` glue: anything but a string is `InvalidInput`.
///
/// The forms:
///
/// - `wasm_codec!(Type, field: Native, "label")`: `Type { field: Native }` is the whole struct.
/// - `wasm_codec!(Type, field: Native, decode = path)`: as above, but `path(bytes)` (a
///   `fn(&[u8]) -> WasmResult<Native>`) decodes, for a type that checks more than the encoding
///   or words its errors differently. It should decode through `decode_exact` or
///   `decode_exact_with`.
/// - `wasm_codec!(Type, to() / from(): Native, "label")`: for a struct that isn't a single field,
///   `self.to()` gives the native value and `Type::from(native)` builds the type. It also takes
///   `decode = path` in place of the label.
///
/// Each form takes an optional last argument `doc = "…"`, a paragraph added to the docs of
/// `fromBytes` and `fromHex`. It must be a plain string literal: wasm-bindgen copies only literal
/// doc attributes into the `.d.ts`, so a `concat!` would be dropped.
macro_rules! wasm_codec {
    ($ty:ident, $field:ident: $native:ty, $label:literal $(, doc = $doc:literal)?) => {
        wasm_codec!(@impl $ty, doc($($doc)?),
            encode(this) { ::codec::Encode::encode(&this.$field) },
            decode(bytes) {
                $crate::core::codec::decode_exact::<$native>(bytes, $label).map(|$field| $ty { $field })
            }
        );
    };
    ($ty:ident, $field:ident: $native:ty, decode = $decode:path $(, doc = $doc:literal)?) => {
        wasm_codec!(@impl $ty, doc($($doc)?),
            encode(this) { ::codec::Encode::encode(&this.$field) },
            decode(bytes) {
                $decode(bytes).map(|$field: $native| $ty { $field })
            }
        );
    };
    ($ty:ident, $to:ident() / $from:ident(): $native:ty, $label:literal $(, doc = $doc:literal)?) => {
        wasm_codec!(@impl $ty, doc($($doc)?),
            encode(this) { ::codec::Encode::encode(&this.$to()) },
            decode(bytes) {
                $crate::core::codec::decode_exact::<$native>(bytes, $label).map($ty::$from)
            }
        );
    };
    ($ty:ident, $to:ident() / $from:ident(): $native:ty, decode = $decode:path $(, doc = $doc:literal)?) => {
        wasm_codec!(@impl $ty, doc($($doc)?),
            encode(this) { ::codec::Encode::encode(&this.$to()) },
            decode(bytes) {
                $decode(bytes).map(|native: $native| $ty::$from(native))
            }
        );
    };
    (@impl $ty:ident, doc($($doc:literal)?), encode($this:ident) $encode:block, decode($bytes:ident) $decode:block) => {
        #[::wasm_bindgen::prelude::wasm_bindgen]
        impl $ty {
            /// Serializes the value to its SCALE encoding.
            ///
            /// # Returns
            /// A `Uint8Array` containing the SCALE-encoded value.
            #[wasm_bindgen(js_name = toBytes)]
            pub fn to_bytes(&self) -> Vec<u8> {
                let $this = self;
                $encode
            }

            /// Deserializes a value from its SCALE encoding, as produced by `toBytes()`.
            ///
            /// # Errors
            /// * `DecodeFailed` if the bytes don't decode.
            /// * `TrailingBytes` if data follows the encoded value.
            $(
            ///
            #[doc = $doc]
            )?
            #[wasm_bindgen(js_name = fromBytes)]
            pub fn from_bytes_js(
                #[wasm_bindgen(unchecked_param_type = "Uint8Array")] bytes: ::wasm_bindgen::JsValue,
            ) -> Result<$ty, ::wasm_bindgen::JsValue> {
                // Read from the typed array's contents, never through wasm-bindgen's `&[u8]` glue
                // (see `parse_uint8_array`).
                Self::from_bytes(&$crate::convert::parse_uint8_array(&bytes)?)
            }

            /// Serializes the value to `0x` + the lowercase hex of its SCALE encoding.
            #[wasm_bindgen(js_name = toHex)]
            pub fn to_hex(&self) -> String {
                $crate::core::codec::hex_encode(&self.to_bytes())
            }

            /// Deserializes a value from the hex of its SCALE encoding, as produced by `toHex()`.
            /// The `0x` (or `0X`) prefix is optional.
            ///
            /// # Errors
            /// * `InvalidInput` if the string isn't hex.
            /// * `DecodeFailed` or `TrailingBytes` as for `fromBytes()`.
            $(
            ///
            #[doc = $doc]
            )?
            #[wasm_bindgen(js_name = fromHex)]
            pub fn from_hex_js(
                #[wasm_bindgen(unchecked_param_type = "string")] hex: ::wasm_bindgen::JsValue,
            ) -> Result<$ty, ::wasm_bindgen::JsValue> {
                // Never through wasm-bindgen's `&str` glue (see `parse_string`).
                Self::from_hex(&$crate::convert::parse_string(&hex, "hex")?)
            }
        }

        impl $ty {
            /// Decodes a value from the hex of its SCALE encoding, as `fromHex` does. For Rust
            /// callers.
            pub fn from_hex(hex: &str) -> Result<$ty, ::wasm_bindgen::JsValue> {
                let bytes = $crate::core::codec::hex_decode(hex)?;
                Self::from_bytes(&bytes)
            }

            /// Decodes a value from its SCALE encoding, as `fromBytes` does. For Rust callers.
            pub fn from_bytes($bytes: &[u8]) -> Result<$ty, ::wasm_bindgen::JsValue> {
                let decoded: $crate::WasmResult<$ty> = $decode;
                decoded.map_err(::wasm_bindgen::JsValue::from)
            }
        }
    };
}
