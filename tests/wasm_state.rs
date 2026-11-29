//! `AccountAssetState` lifecycle bindings: commit, discard, the leaf index, `hasPendingState`,
//! the versioned `toBytes`/`fromBytes` format, the phase 0 recovery getters (`commitment`,
//! `nullifier`, `pendingCommitment`, `counter`) and the public-only `toJson`.
//!
//! Wasm tests can't build curve tree paths, so they only see a registration state, which has no
//! pending state. The native tests in `src/account.rs` cover committing, discarding and
//! round-tripping a real pending state.

use polymesh_dart_wasm::*;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_test::*;

const ABANDON_ABOUT: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

const VALID_DID: &str = "0x0707070707070707070707070707070707070707070707070707070707070707";

/// A freshly registered state: no leaf index, no pending state.
fn registration_state() -> AccountAssetState {
    let keys = MasterSeed::from_mnemonic(ABANDON_ABOUT.to_string(), None)
        .unwrap()
        .derive_account_keys(JsValue::from(0.0))
        .unwrap();
    keys.register_account_asset_proof(
        JsValue::from(1),
        JsValue::from_str(VALID_DID).unchecked_into(),
        JsValue::UNDEFINED,
    )
    .unwrap()
    .get_account_asset_state()
}

/// The `code` property of a thrown `DartWasmError`.
fn code(err: JsValue) -> String {
    let err: js_sys::Error = err.dyn_into().expect("errors are Error objects");
    assert_eq!(String::from(err.name()), "DartWasmError");
    js_sys::Reflect::get(&err, &JsValue::from_str("code"))
        .unwrap()
        .as_string()
        .expect("code is a string")
}

#[wasm_bindgen_test]
fn commit_without_pending_throws_and_keeps_leaf() {
    let mut state: AccountAssetState = registration_state();
    assert_eq!(state.leaf_index(), None);

    let err = state
        .commit_pending_state(5)
        .expect_err("a registration state has no pending state");
    assert_eq!(code(err), "NoPendingState");
    assert_eq!(state.leaf_index(), None);

    // Still usable, and the leaf index is unchanged by a later failed commit too.
    state.set_leaf_index(9);
    let err = state
        .commit_pending_state(u64::MAX)
        .expect_err("still no pending state");
    assert_eq!(code(err), "NoPendingState");
    assert_eq!(state.leaf_index(), Some(9));
}

#[wasm_bindgen_test]
fn discard_without_pending_returns_false() {
    let mut state: AccountAssetState = registration_state();
    assert!(!state.has_pending_state());
    assert!(!state.discard_pending_state());
    assert_eq!(state.leaf_index(), None);
}

#[wasm_bindgen_test]
fn set_leaf_index_after_registration() {
    let mut state: AccountAssetState = registration_state();
    state.set_leaf_index(5);
    assert_eq!(state.leaf_index(), Some(5));
    state.set_leaf_index(u64::MAX);
    assert_eq!(state.leaf_index(), Some(u64::MAX));
}

#[wasm_bindgen_test]
fn to_bytes_from_bytes_round_trips() {
    for leaf_index in [None, Some(9), Some(u64::MAX)] {
        let mut state = registration_state();
        if let Some(leaf_index) = leaf_index {
            state.set_leaf_index(leaf_index);
        }
        let bytes = state.to_bytes();
        assert_eq!(&bytes[..5], b"DWAS\x01");
        let restored = AccountAssetState::from_bytes(&bytes).expect("round-trips");
        assert_eq!(restored.leaf_index(), leaf_index);
        assert_eq!(restored.to_bytes(), bytes);
    }
}

#[wasm_bindgen_test]
fn from_bytes_rejects_legacy_blobs() {
    let mut state = registration_state();
    state.set_leaf_index(9);
    let bytes = state.to_bytes();
    // Without the `DWAS` magic and version: SCALE(inner, Option<u64>), as written before v1.
    let unversioned = bytes[5..].to_vec();
    // v0.1's SCALE(inner, u64): the same without the `Some` tag in front of the leaf index.
    let mut v0_1 = unversioned.clone();
    v0_1.remove(v0_1.len() - 9);
    for legacy in [unversioned, v0_1] {
        let err = AccountAssetState::from_bytes(&legacy).expect_err("legacy bytes are rejected");
        assert_eq!(code(err.clone()), "UnsupportedStateVersion");
        let err: js_sys::Error = err.dyn_into().unwrap();
        assert_eq!(
            String::from(err.message()),
            "state saved by a pre-v1 build; run recovery"
        );
    }
}

/// `0x` + 64 lowercase hex digits: a 32-byte SCALE-encoded compressed point.
fn assert_point_hex(hex: &str) {
    assert_eq!(hex.len(), 66, "{hex}");
    assert!(hex.starts_with("0x"), "{hex}");
    assert!(
        hex.chars()
            .skip(2)
            .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)),
        "{hex}"
    );
}

#[wasm_bindgen_test]
fn phase_0_getters_on_a_registration_state() {
    let state: AccountAssetState = registration_state();
    let commitment = state.commitment().expect("commitment");
    let nullifier = state.nullifier().expect("nullifier");
    assert_point_hex(&commitment);
    assert_point_hex(&nullifier);
    assert_ne!(commitment, nullifier);
    assert_eq!(state.pending_commitment().expect("no pending state"), None);
    assert_eq!(state.counter().expect("counter"), 0);

    // The same keys, asset and DID register the same state.
    let again = registration_state();
    assert_eq!(again.commitment().unwrap(), commitment);
    assert_eq!(again.nullifier().unwrap(), nullifier);

    // They survive a `toBytes`/`fromBytes` round trip.
    let restored = AccountAssetState::from_bytes(&state.to_bytes()).unwrap();
    assert_eq!(restored.commitment().unwrap(), commitment);
    assert_eq!(restored.nullifier().unwrap(), nullifier);
}

#[wasm_bindgen_test]
fn to_json_has_no_secrets() {
    let keys = MasterSeed::from_mnemonic(ABANDON_ABOUT.to_string(), None)
        .unwrap()
        .derive_account_keys(JsValue::from(0.0))
        .unwrap();
    let mut state: AccountAssetState = registration_state();
    state.set_leaf_index(u64::MAX);
    let text = state.to_json().expect("toJson");
    for secret in ["rho", "randomness", "current_rho", "identity"] {
        assert!(!text.contains(secret), "{secret} in {text}");
    }
    // Neither secret scalar (bytes 32..64 and 96..128 of the key encoding) appears.
    let secret_hex = keys.to_secret_key_hex();
    for at in [2 + 64, 2 + 192] {
        assert!(
            !text.contains(&secret_hex[at..at + 64]),
            "secret key in {text}"
        );
    }

    let json: serde_json::Value = serde_json::from_str(&text).expect("valid JSON");
    assert_eq!(
        json,
        serde_json::json!({
            "assetId": 1,
            "balance": "0",
            "counter": 0,
            "leafIndex": "18446744073709551615",
            "commitment": state.commitment().unwrap(),
            "nullifier": state.nullifier().unwrap(),
            "hasPendingState": false,
        })
    );

    let unset = registration_state().to_json().unwrap();
    let json: serde_json::Value = serde_json::from_str(&unset).unwrap();
    assert_eq!(json["leafIndex"], serde_json::Value::Null);
}
