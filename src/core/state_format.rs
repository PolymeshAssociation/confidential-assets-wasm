//! The persisted byte format of `AccountAssetState`.
//!
//! `MAGIC ‖ VERSION ‖ SCALE(inner) ‖ SCALE(Option<u64>)`: the 4-byte magic `DWAS`, a 1-byte
//! format version, then the SCALE encodings of the DART account asset state and the leaf index.
//! The magic and version make a format change fail clearly, so the host knows to run state
//! recovery instead of reading garbage. Bytes without the magic were saved by a pre-v1 build and
//! are rejected; there is no legacy fallback.

use ::codec::Encode;
use polymesh_dart::AccountAssetState as NativeAccountAssetState;

use crate::core::codec::decode_exact;
use crate::{WasmError, WasmResult};

/// The first four bytes of every persisted `AccountAssetState`.
pub const STATE_MAGIC: [u8; 4] = *b"DWAS";

/// The format version this build writes, and the only one it reads.
pub const STATE_VERSION: u8 = 1;

/// The message for bytes without [`STATE_MAGIC`].
const PRE_V1_MESSAGE: &str = "state saved by a pre-v1 build; run recovery";

/// What the decode errors name.
const WHAT: &str = "account asset state";

/// Encodes `inner` and `leaf_index` as `MAGIC ‖ VERSION ‖ SCALE(inner) ‖ SCALE(leaf_index)`.
pub fn encode_state(inner: &NativeAccountAssetState, leaf_index: Option<u64>) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(STATE_MAGIC.len() + 1 + inner.size_hint() + 9);
    bytes.extend_from_slice(&STATE_MAGIC);
    bytes.push(STATE_VERSION);
    inner.encode_to(&mut bytes);
    leaf_index.encode_to(&mut bytes);
    bytes
}

/// Decodes bytes written by [`encode_state`].
///
/// Fails with `UnsupportedStateVersion` if the bytes lack the magic (a pre-v1 build saved them)
/// or carry a version other than [`STATE_VERSION`]; with `DecodeFailed` if the version byte is
/// missing or the payload doesn't decode; and with `TrailingBytes` if data follows the payload.
pub fn decode_state(bytes: &[u8]) -> WasmResult<(NativeAccountAssetState, Option<u64>)> {
    let rest = bytes
        .strip_prefix(&STATE_MAGIC[..])
        .ok_or_else(|| WasmError::unsupported_state_version(PRE_V1_MESSAGE))?;
    let (&version, payload) = rest.split_first().ok_or_else(|| {
        WasmError::decode_failed(format!("Failed to decode {}: missing version byte", WHAT))
    })?;
    if version != STATE_VERSION {
        return Err(WasmError::unsupported_state_version(format!(
            "Unsupported state version {}; this build reads version {}",
            version, STATE_VERSION
        )));
    }
    decode_exact(payload, WHAT)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ErrorCode;
    use polymesh_dart::AccountAssetRegistrationProof;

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
            let bytes = encode_state(&inner, leaf_index);
            assert_eq!(&bytes[..4], b"DWAS");
            assert_eq!(bytes[4], 1);
            let (decoded, decoded_leaf) = decode_state(&bytes).expect("decodes");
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
    fn state_unversioned_blob_rejected_with_version_code() {
        let inner = native_state();
        for legacy in [
            (inner.clone(), 9u64).encode(),
            (inner.clone(), Some(9u64)).encode(),
            (inner, None::<u64>).encode(),
            vec![],
            b"DWA".to_vec(),
        ] {
            let e = decode_state(&legacy).unwrap_err();
            assert_eq!(e.code, ErrorCode::UnsupportedStateVersion);
            assert_eq!(e.message, "state saved by a pre-v1 build; run recovery");
        }
    }

    #[test]
    fn state_unknown_version_rejected() {
        let mut bytes = encode_state(&native_state(), Some(3));
        for version in [0u8, 2, 255] {
            bytes[4] = version;
            let e = decode_state(&bytes).unwrap_err();
            assert_eq!(e.code, ErrorCode::UnsupportedStateVersion);
            assert_eq!(
                e.message,
                format!(
                    "Unsupported state version {}; this build reads version 1",
                    version
                )
            );
        }
    }

    #[test]
    fn state_missing_version_byte_rejected() {
        let e = decode_state(b"DWAS").unwrap_err();
        assert_eq!(e.code, ErrorCode::DecodeFailed);
        assert_eq!(
            e.message,
            "Failed to decode account asset state: missing version byte"
        );
    }

    #[test]
    fn state_empty_payload_rejected() {
        let e = decode_state(b"DWAS\x01").unwrap_err();
        assert_eq!(e.code, ErrorCode::DecodeFailed);
        assert!(
            e.message
                .starts_with("Failed to decode account asset state: "),
            "{}",
            e
        );
    }

    #[test]
    fn state_truncated_and_padded_rejected() {
        let mut bytes = encode_state(&native_state(), Some(3));

        let truncated = &bytes[..bytes.len() - 1];
        let e = decode_state(truncated).unwrap_err();
        assert_eq!(e.code, ErrorCode::DecodeFailed);
        assert!(
            e.message
                .starts_with("Failed to decode account asset state: "),
            "{}",
            e
        );

        bytes.push(0);
        let e = decode_state(&bytes).unwrap_err();
        assert_eq!(e.code, ErrorCode::TrailingBytes);
    }
}
