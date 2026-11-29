//! SCALE decoding and hex.

use ::codec::Decode;

use crate::{WasmError, WasmResult};

/// Decodes exactly one `T` from `bytes`. Fails with `DecodeFailed` if the bytes don't decode, or
/// `TrailingBytes` if data follows the value. The message is `Failed to decode {what}: {cause}`.
pub fn decode_exact<T: Decode>(bytes: &[u8], what: &'static str) -> WasmResult<T> {
    decode_exact_with(bytes, |cause| {
        format!("Failed to decode {}: {}", what, cause)
    })
}

/// [`decode_exact`] with the message built by `message` from the decoder's text.
pub fn decode_exact_with<T: Decode>(
    bytes: &[u8],
    message: impl FnOnce(&str) -> String,
) -> WasmResult<T> {
    let mut input = bytes;
    match T::decode(&mut input) {
        Ok(value) if input.is_empty() => Ok(value),
        Ok(_) => {
            // The text `DecodeAll::decode_all` gives, so the messages are unchanged.
            let cause = ::codec::Error::from(TRAILING_BYTES).to_string();
            Err(WasmError::trailing_bytes(message(&cause)))
        }
        Err(e) => Err(WasmError::decode_failed(message(&e.to_string()))),
    }
}

/// `DecodeAll::decode_all`'s error text for data left after the value.
const TRAILING_BYTES: &str = "Input buffer has still data left after decoding!";

/// `s` without a `0x` or `0X` prefix.
pub fn strip_hex_prefix(s: &str) -> &str {
    s.strip_prefix("0x")
        .or_else(|| s.strip_prefix("0X"))
        .unwrap_or(s)
}

/// Decodes a hex string, with an optional `0x` or `0X` prefix and digits in either case. Invalid
/// hex is `InvalidInput` `Invalid hex string: {cause}`.
pub fn hex_decode(s: &str) -> WasmResult<Vec<u8>> {
    hex_decode_with(s, |cause| format!("Invalid hex string: {}", cause))
}

/// [`hex_decode`] with the `InvalidInput` message built by `message` from the decoder's text.
///
/// NOTE: this is the one hex decoder for caller input. A typed value given as hex is decoded by
/// this and then by [`decode_exact_with`], never by a library's own hex parser (polymesh-dart's
/// `from_str` strips only a lowercase `0x`, and gives one error for bad hex and wrong length).
pub fn hex_decode_with(s: &str, message: impl FnOnce(&str) -> String) -> WasmResult<Vec<u8>> {
    hex::decode(strip_hex_prefix(s)).map_err(|e| WasmError::invalid_input(message(&e.to_string())))
}

/// `0x` + the lowercase hex of `bytes`.
pub fn hex_encode(bytes: &[u8]) -> String {
    format!("0x{}", hex::encode(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ErrorCode;
    use ::codec::Encode;

    #[test]
    fn decode_exact_rejects_trailing_bytes() {
        let mut bytes = 7u32.encode();
        assert_eq!(decode_exact::<u32>(&bytes, "number"), Ok(7));
        bytes.push(0x00);
        let e = decode_exact::<u32>(&bytes, "number").unwrap_err();
        assert_eq!(e.code, ErrorCode::TrailingBytes);
        assert_eq!(
            e.message,
            "Failed to decode number: Input buffer has still data left after decoding!"
        );
    }

    #[test]
    fn decode_exact_reports_decode_failures() {
        let e = decode_exact::<u32>(&[1, 2], "number").unwrap_err();
        assert_eq!(e.code, ErrorCode::DecodeFailed);
        assert!(e.message.starts_with("Failed to decode number: "), "{}", e);
        let e = decode_exact_with::<u32>(&[1, 2], |cause| format!("Bad: {}", cause)).unwrap_err();
        assert_eq!(e.code, ErrorCode::DecodeFailed);
        assert!(e.message.starts_with("Bad: "), "{}", e);
    }

    /// The messages are what `DecodeAll::decode_all` gave, so the bindings keep their text.
    #[test]
    fn decode_exact_keeps_decode_all_text() {
        use ::codec::DecodeAll;
        for bytes in [&[1u8, 2][..], &[1, 2, 3, 4, 5]] {
            let expected = u32::decode_all(&mut &bytes[..]).unwrap_err().to_string();
            let e = decode_exact_with::<u32>(bytes, |cause| cause.to_string()).unwrap_err();
            assert_eq!(e.message, expected);
        }
    }

    #[test]
    fn hex_decode_accepts_prefix_and_case() {
        for s in ["0xAbCd", "0XABCD", "abcd"] {
            assert_eq!(hex_decode(s), Ok(vec![0xab, 0xcd]), "{}", s);
        }
        assert_eq!(hex_decode(""), Ok(vec![]));
        assert_eq!(hex_decode("0x"), Ok(vec![]));
    }

    #[test]
    fn hex_decode_rejects_bad_hex() {
        for s in ["0xabc", "zz", "0x0x12", " 12", "x12"] {
            let e = hex_decode(s).unwrap_err();
            assert_eq!(e.code, ErrorCode::InvalidInput, "{}", s);
            assert!(e.message.starts_with("Invalid hex string: "), "{}", e);
        }
    }

    #[test]
    fn strip_hex_prefix_strips_one_prefix() {
        assert_eq!(strip_hex_prefix("0xab"), "ab");
        assert_eq!(strip_hex_prefix("0Xab"), "ab");
        assert_eq!(strip_hex_prefix("ab"), "ab");
        assert_eq!(strip_hex_prefix("0x0xab"), "0xab");
    }

    #[test]
    fn hex_decode_with_builds_the_message() {
        let e = hex_decode_with("0xzz", |cause| format!("Bad key: {}", cause)).unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidInput);
        assert_eq!(e.message, "Bad key: Invalid character 'z' at position 0");
        assert_eq!(hex_decode_with("0XAB", |_| unreachable!()), Ok(vec![0xab]));
    }

    #[test]
    fn hex_encode_is_prefixed_lowercase() {
        assert_eq!(hex_encode(&[0xab, 0xcd, 0x01]), "0xabcd01");
        assert_eq!(hex_encode(&[]), "0x");
    }
}
