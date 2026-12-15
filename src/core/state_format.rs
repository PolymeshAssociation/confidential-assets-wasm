//! The persisted byte formats of `AccountAssetState` (magic `DWAS`) and `FeeAccountState`
//! (magic `DWFS`), one encoder and decoder for both.
//!
//! `MAGIC ‖ VERSION ‖ SCALE(inner) ‖ SCALE(Option<u64>)`: a 4-byte magic, a 1-byte format
//! version, then the SCALE encodings of the DART state and the leaf index. The magic and version
//! make a format change fail clearly, so the host knows to run state recovery instead of reading
//! garbage. Bytes without the magic are rejected; there is no legacy fallback.

use ::codec::{Decode, Encode};

use crate::core::codec::decode_exact;
use crate::{WasmError, WasmResult};

/// The persisted format of one state kind.
pub struct StateFormat {
    pub magic: [u8; 4],
    /// What the decode errors name.
    pub what: &'static str,
    /// The `UnsupportedStateVersion` message for bytes without `magic`.
    pub missing_magic: &'static str,
}

/// The format of a persisted `AccountAssetState`.
pub const ACCOUNT_ASSET_STATE: StateFormat = StateFormat {
    magic: *b"DWAS",
    what: "account asset state",
    missing_magic: "state saved by a pre-v1 build; run recovery",
};

/// The format of a persisted `FeeAccountState`.
pub const FEE_ACCOUNT_STATE: StateFormat = StateFormat {
    magic: *b"DWFS",
    what: "fee account state",
    missing_magic: "not a fee account state saved by this library",
};

/// The format version this build writes, and the only one it reads.
pub const STATE_VERSION: u8 = 1;

/// Encodes `inner` and `leaf_index` as `MAGIC ‖ VERSION ‖ SCALE(inner) ‖ SCALE(leaf_index)`.
pub fn encode_state<T: Encode>(
    format: &StateFormat,
    inner: &T,
    leaf_index: Option<u64>,
) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(format.magic.len() + 1 + inner.size_hint() + 9);
    bytes.extend_from_slice(&format.magic);
    bytes.push(STATE_VERSION);
    inner.encode_to(&mut bytes);
    leaf_index.encode_to(&mut bytes);
    bytes
}

/// Decodes bytes written by [`encode_state`] in `format`.
///
/// Fails with `UnsupportedStateVersion` if the bytes lack the format's magic or carry a version
/// other than [`STATE_VERSION`]; with `DecodeFailed` if the version byte is missing or the
/// payload doesn't decode; and with `TrailingBytes` if data follows the payload.
pub fn decode_state<T: Decode>(format: &StateFormat, bytes: &[u8]) -> WasmResult<(T, Option<u64>)> {
    let rest = bytes
        .strip_prefix(&format.magic[..])
        .ok_or_else(|| WasmError::unsupported_state_version(format.missing_magic))?;
    let (&version, payload) = rest.split_first().ok_or_else(|| {
        WasmError::decode_failed(format!(
            "Failed to decode {}: missing version byte",
            format.what
        ))
    })?;
    if version != STATE_VERSION {
        return Err(WasmError::unsupported_state_version(format!(
            "Unsupported state version {}; this build reads version {}",
            version, STATE_VERSION
        )));
    }
    decode_exact(payload, format.what)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ErrorCode;
    use polymesh_dart::{
        AccountAssetRegistrationProof, AccountAssetState as NativeAccountAssetState,
    };

    /// A freshly registered DART account asset state.
    fn native_state() -> NativeAccountAssetState {
        let keys = crate::test_support::fixed_keys("state-format");
        let (_proof, state) = <AccountAssetRegistrationProof>::new(
            &mut rand::rngs::OsRng,
            &keys,
            1,
            0,
            &[7u8; 32],
            polymesh_dart::curve_tree::get_account_curve_tree_parameters(),
            None,
        )
        .expect("registration proof");
        state
    }

    #[test]
    fn state_roundtrip_v1() {
        let inner = native_state();
        for leaf_index in [Some(3), None, Some(u64::MAX)] {
            let bytes = encode_state(&ACCOUNT_ASSET_STATE, &inner, leaf_index);
            assert_eq!(&bytes[..4], b"DWAS");
            assert_eq!(bytes[4], 1);
            let (decoded, decoded_leaf): (NativeAccountAssetState, Option<u64>) =
                decode_state(&ACCOUNT_ASSET_STATE, &bytes).expect("decodes");
            assert_eq!(decoded.encode(), inner.encode());
            assert_eq!(decoded_leaf, leaf_index);
            // The layout is exactly MAGIC ‖ VERSION ‖ SCALE(inner) ‖ SCALE(leaf_index).
            let mut expected = b"DWAS\x01".to_vec();
            expected.extend(inner.encode());
            expected.extend(leaf_index.encode());
            assert_eq!(bytes, expected);
        }
    }

    #[test]
    fn fee_state_roundtrip_v1() {
        for leaf_index in [Some(3), None] {
            let bytes = encode_state(&FEE_ACCOUNT_STATE, &42u64, leaf_index);
            assert_eq!(&bytes[..4], b"DWFS");
            assert_eq!(bytes[4], 1);
            let (decoded, decoded_leaf): (u64, Option<u64>) =
                decode_state(&FEE_ACCOUNT_STATE, &bytes).expect("decodes");
            assert_eq!(decoded, 42);
            assert_eq!(decoded_leaf, leaf_index);
        }
    }

    #[test]
    fn state_unversioned_blob_rejected_with_version_code() {
        let inner = native_state();
        for legacy in [
            (inner.clone(), 9u64).encode(),
            (inner.clone(), Some(9u64)).encode(),
            (inner, None::<u64>).encode(),
            vec![],
            b"DWA".to_vec(),
        ] {
            let e =
                decode_state::<NativeAccountAssetState>(&ACCOUNT_ASSET_STATE, &legacy).unwrap_err();
            assert_eq!(e.code, ErrorCode::UnsupportedStateVersion);
            assert_eq!(e.message, "state saved by a pre-v1 build; run recovery");
        }
        for legacy in [vec![], b"DWF".to_vec(), b"DWAS\x01".to_vec()] {
            let e = decode_state::<u64>(&FEE_ACCOUNT_STATE, &legacy).unwrap_err();
            assert_eq!(e.code, ErrorCode::UnsupportedStateVersion);
            assert_eq!(e.message, "not a fee account state saved by this library");
        }
    }

    #[test]
    fn the_two_formats_reject_each_others_bytes() {
        let account_bytes = encode_state(&ACCOUNT_ASSET_STATE, &native_state(), Some(3));
        let e = decode_state::<u64>(&FEE_ACCOUNT_STATE, &account_bytes).unwrap_err();
        assert_eq!(e.code, ErrorCode::UnsupportedStateVersion);

        let fee_bytes = encode_state(&FEE_ACCOUNT_STATE, &42u64, Some(3));
        let e =
            decode_state::<NativeAccountAssetState>(&ACCOUNT_ASSET_STATE, &fee_bytes).unwrap_err();
        assert_eq!(e.code, ErrorCode::UnsupportedStateVersion);
    }

    #[test]
    fn state_unknown_version_rejected() {
        let mut bytes = encode_state(&ACCOUNT_ASSET_STATE, &native_state(), Some(3));
        for version in [0u8, 2, 255] {
            bytes[4] = version;
            let e =
                decode_state::<NativeAccountAssetState>(&ACCOUNT_ASSET_STATE, &bytes).unwrap_err();
            assert_eq!(e.code, ErrorCode::UnsupportedStateVersion);
            assert_eq!(
                e.message,
                format!(
                    "Unsupported state version {}; this build reads version 1",
                    version
                )
            );
        }
        let mut fee_bytes = encode_state(&FEE_ACCOUNT_STATE, &42u64, Some(3));
        fee_bytes[4] = 2;
        let e = decode_state::<u64>(&FEE_ACCOUNT_STATE, &fee_bytes).unwrap_err();
        assert_eq!(e.code, ErrorCode::UnsupportedStateVersion);
    }

    #[test]
    fn state_missing_version_byte_rejected() {
        let e = decode_state::<NativeAccountAssetState>(&ACCOUNT_ASSET_STATE, b"DWAS").unwrap_err();
        assert_eq!(e.code, ErrorCode::DecodeFailed);
        assert_eq!(
            e.message,
            "Failed to decode account asset state: missing version byte"
        );
        let e = decode_state::<u64>(&FEE_ACCOUNT_STATE, b"DWFS").unwrap_err();
        assert_eq!(e.code, ErrorCode::DecodeFailed);
        assert_eq!(
            e.message,
            "Failed to decode fee account state: missing version byte"
        );
    }

    #[test]
    fn state_empty_payload_rejected() {
        let e =
            decode_state::<NativeAccountAssetState>(&ACCOUNT_ASSET_STATE, b"DWAS\x01").unwrap_err();
        assert_eq!(e.code, ErrorCode::DecodeFailed);
        assert!(
            e.message
                .starts_with("Failed to decode account asset state: "),
            "{}",
            e
        );
        let e = decode_state::<u64>(&FEE_ACCOUNT_STATE, b"DWFS\x01").unwrap_err();
        assert_eq!(e.code, ErrorCode::DecodeFailed);
        assert!(
            e.message
                .starts_with("Failed to decode fee account state: "),
            "{}",
            e
        );
    }

    #[test]
    fn state_truncated_and_padded_rejected() {
        let mut bytes = encode_state(&ACCOUNT_ASSET_STATE, &native_state(), Some(3));

        let truncated = &bytes[..bytes.len() - 1];
        let e =
            decode_state::<NativeAccountAssetState>(&ACCOUNT_ASSET_STATE, truncated).unwrap_err();
        assert_eq!(e.code, ErrorCode::DecodeFailed);
        assert!(
            e.message
                .starts_with("Failed to decode account asset state: "),
            "{}",
            e
        );

        bytes.push(0);
        let e = decode_state::<NativeAccountAssetState>(&ACCOUNT_ASSET_STATE, &bytes).unwrap_err();
        assert_eq!(e.code, ErrorCode::TrailingBytes);

        let mut fee_bytes = encode_state(&FEE_ACCOUNT_STATE, &42u64, Some(3));
        let e =
            decode_state::<u64>(&FEE_ACCOUNT_STATE, &fee_bytes[..fee_bytes.len() - 1]).unwrap_err();
        assert_eq!(e.code, ErrorCode::DecodeFailed);
        fee_bytes.push(0);
        let e = decode_state::<u64>(&FEE_ACCOUNT_STATE, &fee_bytes).unwrap_err();
        assert_eq!(e.code, ErrorCode::TrailingBytes);
    }
}
