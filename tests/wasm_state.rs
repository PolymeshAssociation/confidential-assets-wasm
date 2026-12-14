//! `AccountAssetState` lifecycle bindings: commit, discard, the leaf index, `hasPendingState`,
//! the versioned `toBytes`/`fromBytes` format, the phase 0 recovery getters (`commitment`,
//! `nullifier`, `pendingCommitment`, `counter`) and the public-only `toJson`.
//!
//! Wasm tests can't build curve tree paths, so they only see a registration state, which has no
//! pending state. The native tests in `src/account.rs` cover committing, discarding and
//! round-tripping a real pending state.

mod common;

use common::{code, dart_error};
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
    keys.account_asset_registration(
        JsValue::from(1),
        JsValue::from_str(VALID_DID).unchecked_into(),
        None,
        None,
    )
    .unwrap()
    .account_asset_state()
}

#[wasm_bindgen_test]
fn commit_without_pending_throws_and_keeps_leaf() {
    let mut state: AccountAssetState = registration_state();
    assert_eq!(state.leaf_index(), None);

    let commitment = JsValue::from_str(&state.commitment().unwrap());
    let err = state
        .commit_pending_state_js(JsValue::from(5u64), commitment.clone())
        .expect_err("a registration state has no pending state");
    assert_eq!(code(err), "NoPendingState");
    assert_eq!(state.leaf_index(), None);

    // Still usable, and the leaf index is unchanged by a later failed commit too.
    state.set_leaf_index(9);
    let err = state
        .commit_pending_state_js(JsValue::from(u64::MAX), commitment)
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

/// `setLeafIndex` and `commitPendingState` take only a `bigint` from 0 to 2^64 - 1. wasm-bindgen's
/// `u64` glue wraps `-1n` to 2^64 - 1 and `2n ** 64n` to 0, and reads `"7"` as 7 and `true` as
/// 1. A bad leaf index is `InvalidInput` naming `leafIndex`, before anything else is checked, and
/// changes nothing.
#[wasm_bindgen_test]
fn leaf_index_params_are_strict_bigints() {
    let js = |expr: &str| js_sys::eval(expr).unwrap();
    let message = |err: JsValue| {
        let (code, message) = dart_error(err);
        assert_eq!(code, "InvalidInput");
        message
    };
    let mut state: AccountAssetState = registration_state();
    let commitment = JsValue::from_str(&state.commitment().unwrap());
    state.set_leaf_index_js(js("9n")).unwrap();
    for (expr, shown) in [
        ("-1n", "-1n"),
        ("2n ** 64n", "18446744073709551616n"),
        ("\"7\"", "\"7\""),
        ("7", "7"),
        ("1.5", "1.5"),
        ("true", "true"),
        ("null", "null"),
        ("undefined", "undefined"),
    ] {
        let expected = format!(
            "Invalid leafIndex: expected a bigint from 0 to 2^64 - 1, not {}",
            shown
        );
        let err = state.set_leaf_index_js(js(expr)).unwrap_err();
        assert_eq!(message(err), expected, "setLeafIndex({})", expr);
        // The leaf index is read before the pending state is looked at: `InvalidInput`, not
        // `NoPendingState`.
        let err = state
            .commit_pending_state_js(js(expr), commitment.clone())
            .unwrap_err();
        assert_eq!(message(err), expected, "commitPendingState({})", expr);
        assert_eq!(state.leaf_index(), Some(9), "{}", expr);
    }
    // In range, every value is a leaf index, including 0 and 2^64 - 1.
    for (expr, expected) in [("0n", 0), ("2n ** 64n - 1n", u64::MAX)] {
        state.set_leaf_index_js(js(expr)).unwrap();
        assert_eq!(state.leaf_index(), Some(expected), "{}", expr);
    }
    // A valid leaf index with no pending state is still `NoPendingState`.
    let err = state
        .commit_pending_state_js(js("5n"), commitment)
        .unwrap_err();
    assert_eq!(code(err), "NoPendingState");
    assert_eq!(state.leaf_index(), Some(u64::MAX));
}

/// `commitPendingState`'s `commitment` is a hex string of 32 bytes, read before the pending state
/// is looked at. A bad one changes nothing.
#[wasm_bindgen_test]
fn commit_pending_state_commitment_is_strict() {
    let mut state: AccountAssetState = registration_state();
    state.set_leaf_index(9);
    for (commitment, expected) in [
        (JsValue::UNDEFINED, "InvalidInput"),
        (JsValue::from(5), "InvalidInput"),
        (JsValue::from_str("0xzz"), "InvalidInput"),
        (JsValue::from_str("0x0102"), "DecodeFailed"),
    ] {
        let (code, message) = dart_error(
            state
                .commit_pending_state_js(JsValue::from(5u64), commitment.clone())
                .unwrap_err(),
        );
        assert!(message.starts_with("Invalid commitment: "), "{message}");
        assert_eq!(code, expected, "{:?}", commitment);
        assert_eq!(state.leaf_index(), Some(9));
    }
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
        assert_eq!(err.message, "state saved by a pre-v1 build; run recovery");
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

#[wasm_bindgen_test]
fn decoded_account_state_updates_match() {
    let commitment = registration_state().commitment().unwrap();
    let leg_ref = |leg_id: u32| {
        let object = js_sys::Object::new();
        js_sys::Reflect::set(
            &object,
            &"settlementRef".into(),
            &JsValue::from_str(
                "0x0303030303030303030303030303030303030303030303030303030303030303",
            ),
        )
        .unwrap();
        js_sys::Reflect::set(&object, &"legId".into(), &JsValue::from(leg_id)).unwrap();
        object.into()
    };
    // The SCALE encoding of a DART affirmation action.
    use codec::{Decode, Encode};
    use polymesh_dart::{
        AccountStateNullifier, AccountStateUpdateAction as NativeAction, LegRef as NativeLegRef,
        SettlementRef as NativeSettlementRef,
    };
    let nullifier = AccountStateNullifier::decode(&mut &[0u8; 32][..]).unwrap();
    let leg_ref_native = |leg_id: u8| NativeLegRef::new(NativeSettlementRef([3u8; 32]), leg_id);
    let action =
        |native: NativeAction| JsValue::from(js_sys::Uint8Array::from(&native.encode()[..]));
    let update = |leaf_index: u64, action: JsValue| {
        DecodedAccountStateUpdate::new(
            JsValue::from(leaf_index),
            JsValue::from_str(&commitment),
            action,
        )
        .unwrap()
    };
    let updates = vec![
        update(
            5,
            action(NativeAction::SenderAffirmation {
                nullifier,
                leg_ref: leg_ref_native(0),
            }),
        ),
        update(
            7,
            action(NativeAction::InstantSenderAffirmation {
                nullifier,
                leg_ref: leg_ref_native(0),
            }),
        ),
        update(
            9,
            action(NativeAction::InstantReceiverAffirmation {
                nullifier,
                leg_ref: leg_ref_native(1),
            }),
        ),
    ];
    assert_eq!(updates[0].leaf_index(), 5);
    assert_eq!(updates[0].commitment(), commitment);
    assert_eq!(updates[1].action().len(), 66);

    let array = js_sys::Array::new();
    for update in &updates {
        array.push(&update.clone().into());
    }
    let array_value: JsValue = array.clone().into();

    let last = last_account_state_update(array_value.clone())
        .unwrap()
        .unwrap();
    assert_eq!(last.leaf_index(), 9);
    assert_eq!(last.commitment(), commitment);

    let sender =
        instant_account_state_update(array_value.clone(), JsValue::from_str("Sender"), leg_ref(0))
            .unwrap()
            .unwrap();
    assert_eq!(sender.leaf_index(), 7);
    assert!(instant_account_state_update(
        array_value.clone(),
        JsValue::from_str("Receiver"),
        leg_ref(0),
    )
    .unwrap()
    .is_none());
    let receiver = instant_account_state_update(
        array_value.clone(),
        JsValue::from_str("Receiver"),
        leg_ref(1),
    )
    .unwrap()
    .unwrap();
    assert_eq!(receiver.leaf_index(), 9);

    // The helpers read the array without consuming it: a second round of calls on the same
    // array still works, and its elements are still the caller's objects.
    assert_eq!(
        last_account_state_update(array_value.clone())
            .unwrap()
            .unwrap()
            .leaf_index(),
        9
    );
    assert_eq!(
        instant_account_state_update(array_value.clone(), JsValue::from_str("Sender"), leg_ref(0),)
            .unwrap()
            .unwrap()
            .leaf_index(),
        7
    );

    let err = instant_account_state_update(
        array_value.clone(),
        JsValue::from_str("Mediator"),
        leg_ref(0),
    )
    .err()
    .unwrap();
    assert_eq!(code(err), "InvalidInput");
    let err = instant_account_state_update(
        JsValue::from(js_sys::Array::of1(&JsValue::from_str("nope"))),
        JsValue::from_str("Sender"),
        leg_ref(0),
    )
    .err()
    .unwrap();
    assert_eq!(code(err), "InvalidInput");
    let err = DecodedAccountStateUpdate::new(
        JsValue::from(1u64),
        JsValue::from_str(&commitment),
        JsValue::from(js_sys::Uint8Array::from(&[99u8; 66][..])),
    )
    .err()
    .unwrap();
    assert_eq!(code(err), "DecodeFailed");
    let err = DecodedAccountStateUpdate::new(
        JsValue::from(1u64),
        JsValue::from_str("0x00"),
        action(NativeAction::SenderAffirmation {
            nullifier,
            leg_ref: leg_ref_native(0),
        }),
    )
    .err()
    .unwrap();
    assert_eq!(code(err), "DecodeFailed");
}
