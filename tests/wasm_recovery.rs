//! Account state recovery bindings: `AccountKeys.deriveAccountAssetState` and the optional
//! registration counter of `AccountKeys.accountAssetRegistration`.

mod common;

use common::code;
use polymesh_dart_wasm::*;
use serde::Deserialize;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_test::*;

const VECTORS: &str = include_str!("vectors/derivation-v1.json");

const ABANDON_ABOUT: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

const VALID_DID: &str = "0x0707070707070707070707070707070707070707070707070707070707070707";

/// An `initialState` entry of `derivation-v1.json`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct InitialStateVector {
    mnemonic: String,
    account: u32,
    did: String,
    asset_id: u32,
    counter: u16,
    commitment: String,
    nullifier: String,
}

fn initial_state_vectors() -> Vec<InitialStateVector> {
    let all: Vec<serde_json::Value> = serde_json::from_str(VECTORS).unwrap();
    all.into_iter()
        .filter(|e| e["kind"] == "initialState")
        .map(|e| serde_json::from_value(e).unwrap())
        .collect()
}

fn keys_of(mnemonic: &str, account: u32) -> AccountKeys {
    MasterSeed::from_mnemonic(mnemonic.to_string(), Some(String::new()))
        .unwrap()
        .derive_account_keys(JsValue::from(account))
        .unwrap()
}

fn did(hex: &str) -> DidLike {
    JsValue::from_str(hex).unchecked_into()
}

#[wasm_bindgen_test]
fn derived_state_matches_vectors() {
    let vectors = initial_state_vectors();
    assert_eq!(vectors.len(), 5);
    for v in vectors {
        let keys: AccountKeys = keys_of(&v.mnemonic, v.account);
        let state: AccountAssetState = keys
            .derive_account_asset_state(
                JsValue::from(v.asset_id),
                did(&v.did),
                Some(JsValue::from(v.counter)),
            )
            .unwrap();
        assert_eq!(state.commitment().unwrap(), v.commitment);
        assert_eq!(state.nullifier().unwrap(), v.nullifier);
        assert_eq!(state.asset_id(), v.asset_id);
    }
}

#[wasm_bindgen_test]
fn derived_state_equals_registered_state() {
    let keys: AccountKeys = keys_of(ABANDON_ABOUT, 0);
    for counter in [0u16, 1] {
        let registered = keys
            .account_asset_registration(
                JsValue::from(1),
                did(VALID_DID),
                Some(JsValue::from(counter)),
                None,
            )
            .unwrap()
            .account_asset_state();
        let derived: AccountAssetState = keys
            .derive_account_asset_state(
                JsValue::from(1),
                did(VALID_DID),
                Some(JsValue::from(counter)),
            )
            .unwrap();
        assert_eq!(
            registered.commitment().unwrap(),
            derived.commitment().unwrap()
        );
        assert_eq!(
            registered.nullifier().unwrap(),
            derived.nullifier().unwrap()
        );
    }
    // An omitted or `null` counter is 0, for both.
    let registered = keys
        .account_asset_registration(JsValue::from(1), did(VALID_DID), None, None)
        .unwrap()
        .account_asset_state();
    let derived = keys
        .derive_account_asset_state(JsValue::from(1), did(VALID_DID), None)
        .unwrap();
    let zero = keys
        .derive_account_asset_state(JsValue::from(1), did(VALID_DID), Some(JsValue::from(0)))
        .unwrap();
    assert_eq!(
        registered.commitment().unwrap(),
        derived.commitment().unwrap()
    );
    assert_eq!(derived.commitment().unwrap(), zero.commitment().unwrap());
    let null = keys
        .derive_account_asset_state(JsValue::from(1), did(VALID_DID), Some(JsValue::NULL))
        .unwrap();
    assert_eq!(null.commitment().unwrap(), zero.commitment().unwrap());
    // Counter 1 is a different state.
    let one = keys
        .derive_account_asset_state(JsValue::from(1), did(VALID_DID), Some(JsValue::from(1)))
        .unwrap();
    assert_ne!(one.commitment().unwrap(), zero.commitment().unwrap());
}

#[wasm_bindgen_test]
fn derived_state_has_no_leaf_index_or_pending_state() {
    let keys: AccountKeys = keys_of(ABANDON_ABOUT, 0);
    let state: AccountAssetState = keys
        .derive_account_asset_state(JsValue::from(1), did(VALID_DID), None)
        .unwrap();
    assert_eq!(state.leaf_index(), None);
    assert!(!state.has_pending_state());
    assert_eq!(state.pending_commitment().unwrap(), None);
}

#[wasm_bindgen_test]
fn derived_state_with_wrong_did_differs() {
    let keys: AccountKeys = keys_of(ABANDON_ABOUT, 0);
    let right = keys
        .derive_account_asset_state(JsValue::from(1), did(VALID_DID), None)
        .unwrap();
    let wrong_did = "0x0707070707070707070707070707070707070707070707070707070707070706";
    let wrong = keys
        .derive_account_asset_state(JsValue::from(1), did(wrong_did), None)
        .unwrap();
    assert_ne!(right.commitment().unwrap(), wrong.commitment().unwrap());
    assert_ne!(right.nullifier().unwrap(), wrong.nullifier().unwrap());
}

#[wasm_bindgen_test]
fn counter_out_of_range_rejected() {
    let keys: AccountKeys = keys_of(ABANDON_ABOUT, 0);
    let bad: Vec<JsValue> = vec![
        JsValue::from(65536),
        JsValue::from(-1),
        JsValue::from(1.5),
        JsValue::from(f64::NAN),
        JsValue::from(f64::INFINITY),
        JsValue::from(false),
        JsValue::from_str("1"),
        js_sys::BigInt::from(1u32).into(),
    ];
    for counter in bad {
        let what = format!("{:?}", counter);
        let err = keys
            .derive_account_asset_state(JsValue::from(1), did(VALID_DID), Some(counter.clone()))
            .expect_err(&what);
        assert_eq!(code(err), "InvalidInput", "{}", what);
        let err = keys
            .account_asset_registration(JsValue::from(1), did(VALID_DID), Some(counter), None)
            .err()
            .expect(&what);
        assert_eq!(code(err), "InvalidInput", "{}", what);
    }
    // The bounds are accepted.
    assert!(keys
        .derive_account_asset_state(JsValue::from(1), did(VALID_DID), Some(JsValue::from(65535)))
        .is_ok());
    // And a bad DID is still rejected.
    let err = keys
        .derive_account_asset_state(JsValue::from(1), did("zz"), None)
        .expect_err("a bad DID");
    assert_eq!(code(err), "InvalidInput");
}

// Nullifier lookahead and prefix: `AccountAssetState.upcomingNullifiers` and `nullifierPrefix`.

const RECOVERY_VECTORS: &str = include_str!("vectors/recovery-v1.json");

/// `nullifierPrefix(hex)`.
fn prefix_of(hex: &str) -> Result<u16, JsValue> {
    nullifier_prefix(JsValue::from_str(hex))
}

#[wasm_bindgen_test]
fn upcoming_nullifiers_match_recovery_vectors() {
    let file: serde_json::Value = serde_json::from_str(RECOVERY_VECTORS).unwrap();
    assert_eq!(file["version"], 1);
    let states = file["states"].as_array().unwrap();
    assert_eq!(states.len(), 5);
    for s in states {
        let keys: AccountKeys = keys_of(
            s["mnemonic"].as_str().unwrap(),
            s["account"].as_u64().unwrap() as u32,
        );
        let state: AccountAssetState = keys
            .derive_account_asset_state(
                JsValue::from(s["assetId"].as_u64().unwrap() as u32),
                did(s["did"].as_str().unwrap()),
                Some(JsValue::from(s["counter"].as_u64().unwrap() as u32)),
            )
            .unwrap();
        assert_eq!(state.commitment().unwrap(), s["commitmentHex"]);
        let entries = s["nullifiers"].as_array().unwrap();
        let upcoming: Vec<String> = state
            .upcoming_nullifiers(JsValue::from(entries.len() as u32))
            .unwrap();
        assert_eq!(upcoming.len(), entries.len());
        assert_eq!(upcoming[0], state.nullifier().unwrap());
        for (e, n) in entries.iter().zip(&upcoming) {
            assert_eq!(e["nullifierHex"], n.as_str());
            assert_eq!(
                u64::from(prefix_of(n).unwrap()),
                e["prefix"].as_u64().unwrap()
            );
        }
    }
}

#[wasm_bindgen_test]
fn upcoming_nullifiers_count_is_strict() {
    let keys: AccountKeys = keys_of(ABANDON_ABOUT, 0);
    let state: AccountAssetState = keys
        .derive_account_asset_state(JsValue::from(1), did(VALID_DID), None)
        .unwrap();
    assert_eq!(
        state.upcoming_nullifiers(JsValue::from(1)).unwrap().len(),
        1
    );
    let all = state.upcoming_nullifiers(JsValue::from(256)).unwrap();
    assert_eq!(all.len(), 256);
    assert!(all.iter().all(|n| n.len() == 66 && n.starts_with("0x")));
    assert!(all.iter().all(|n| *n == n.to_lowercase()));
    let bad: Vec<JsValue> = vec![
        JsValue::from(0),
        JsValue::from(257),
        JsValue::from(-1),
        JsValue::from(5.5),
        JsValue::from(f64::NAN),
        JsValue::from(f64::INFINITY),
        JsValue::UNDEFINED,
        JsValue::NULL,
        JsValue::from(true),
        JsValue::from_str("5"),
        js_sys::BigInt::from(5u32).into(),
    ];
    for count in bad {
        let what = format!("{:?}", count);
        let err = state.upcoming_nullifiers(count).expect_err(&what);
        assert_eq!(code(err), "InvalidInput", "{}", what);
    }
    // The message names the argument, as every integer argument's does.
    let message = |err: JsValue| -> String {
        js_sys::Reflect::get(&err, &"message".into())
            .unwrap()
            .as_string()
            .unwrap()
    };
    assert_eq!(
        message(state.upcoming_nullifiers(JsValue::from(257)).unwrap_err()),
        "Invalid count: expected an integer from 1 to 256, not 257"
    );
    assert_eq!(
        message(state.upcoming_nullifiers(JsValue::UNDEFINED).unwrap_err()),
        "Invalid count: expected an integer from 1 to 256, not undefined"
    );
    assert_eq!(
        message(
            keys.derive_account_asset_state(
                JsValue::from(1),
                did(VALID_DID),
                Some(JsValue::from(-1))
            )
            .unwrap_err()
        ),
        "Invalid counter: expected an integer from 0 to 65535, not -1"
    );
    // The state is still usable.
    assert_eq!(
        state.upcoming_nullifiers(JsValue::from(2)).unwrap().len(),
        2
    );
}

#[wasm_bindgen_test]
fn nullifier_hex_input_is_case_and_prefix_insensitive() {
    let hex = "0x27f4167151c43b748e7416d8e88287b9ddca8041c412fa4d7eec2b55727c5020";
    let bare = &hex[2..];
    let forms = [
        hex.to_string(),
        format!("0X{}", bare),
        format!("0x{}", bare.to_uppercase()),
        hex.to_uppercase(),
        bare.to_string(),
        bare.to_uppercase(),
    ];
    for form in forms {
        assert_eq!(prefix_of(&form).unwrap(), 0x27f4, "{}", form);
    }
}

#[wasm_bindgen_test]
fn nullifier_prefix_rejects_bad_input() {
    // Not hex: InvalidInput.
    for bad in ["zz", "0x0", "0xg0", "0x0x00"] {
        let err = prefix_of(bad).expect_err(bad);
        assert_eq!(code(err), "InvalidInput", "{:?}", bad);
    }
    // Hex of the wrong length, the empty string included: DecodeFailed.
    for len in [0usize, 1, 2, 31, 33] {
        let hex = format!("0x{}", "ab".repeat(len));
        let err = prefix_of(&hex).expect_err(&hex);
        assert_eq!(code(err), "DecodeFailed", "{} bytes", len);
    }
    // Not a string: InvalidInput, nothing coerced. A 64-digit decimal bigint would otherwise
    // stringify to valid hex.
    let not_strings: Vec<JsValue> = vec![
        JsValue::UNDEFINED,
        JsValue::NULL,
        JsValue::from(10228),
        js_sys::BigInt::from(1u32).into(),
        js_sys::Uint8Array::new_with_length(32).into(),
    ];
    for v in not_strings {
        let what = format!("{:?}", v);
        let err = nullifier_prefix(v).expect_err(&what);
        assert_eq!(code(err), "InvalidInput", "{}", what);
    }
}

// Replaying an observed update: `AccountAssetState.applyObservedTransition`.

/// The commitment of `deriveAccountAssetState(1, VALID_DID)` for `ABANDON_ABOUT` account 0 after
/// minting 1000. The native test `js_shape_commitments_are_dart` in `src/recovery/mod.rs` checks
/// it, and `THEN_RECEIVED`, against DART.
const MINTED_1000: &str = "0xa91f4eaa04c70712a9aa3dcbb83883ea47c8851ad4e5928d162892f9b915c190";
/// The commitment after `MINTED_1000` and then a receiver affirmation.
const THEN_RECEIVED: &str = "0xe14f45efd846ee283959653b5c99d6a619757fa85d64ccf1b551f5fc691d923f";

/// `{ kind, amount?, newCommitment, leafIndex }`, with `amount` left out when `None`.
fn observed(kind: JsValue, amount: Option<JsValue>, commitment: JsValue, leaf: JsValue) -> JsValue {
    let t = js_sys::Object::new();
    let set = |k: &str, v: &JsValue| {
        js_sys::Reflect::set(&t, &JsValue::from_str(k), v).unwrap();
    };
    set("kind", &kind);
    if let Some(amount) = amount {
        set("amount", &amount);
    }
    set("newCommitment", &commitment);
    set("leafIndex", &leaf);
    t.into()
}

fn bigint(n: u64) -> JsValue {
    js_sys::BigInt::from(n).into()
}

fn fresh_state() -> AccountAssetState {
    keys_of(ABANDON_ABOUT, 0)
        .derive_account_asset_state(JsValue::from(1), did(VALID_DID), None)
        .unwrap()
}

/// `applyObservedTransition(t)` must throw `expected`, leaving the state as it was.
fn rejects(state: &mut AccountAssetState, t: JsValue, expected: &str) {
    let what = format!("{:?}", t);
    let before = state.to_bytes();
    let err = state.apply_observed_transition(t).expect_err(&what);
    assert_eq!(code(err), expected, "{}", what);
    assert_eq!(state.to_bytes(), before, "{}", what);
}

/// An options object may be a plain object of any realm: an object literal, `Object.create(null)`,
/// or an object of another realm (a `vm` context, an iframe), whose `Object.prototype` isn't
/// this realm's. A class instance, or an object that inherits from another object, is
/// `InvalidInput`.
#[wasm_bindgen_test]
fn observed_transition_is_any_plain_object() {
    let mint = observed(
        "AssetMinting".into(),
        Some(bigint(1000)),
        MINTED_1000.into(),
        bigint(7),
    );
    let copies = |body: &str| -> js_sys::Array {
        js_sys::Function::new_with_args("t", body)
            .call1(&JsValue::NULL, &mint)
            .unwrap()
            .unchecked_into()
    };
    let accepted = copies(
        "const of = (o) => Object.assign(o, t); \
         const realm = globalThis.process?.getBuiltinModule?.('vm'); \
         return [ \
           of({}), \
           of(Object.create(null)), \
           of(Object.create(Object.create(null))), \
           ...(realm ? [of(realm.runInNewContext('({})'))] : []), \
         ];",
    );
    // Node runs the real other-realm case too.
    let node = js_sys::eval("typeof globalThis.process?.getBuiltinModule === 'function'")
        .unwrap()
        .is_truthy();
    assert_eq!(accepted.length(), if node { 4 } else { 3 });
    for t in accepted.iter() {
        let mut state = fresh_state();
        state.apply_observed_transition(t).unwrap();
        assert_eq!(state.leaf_index(), Some(7));
    }
    let rejected = copies(
        "const of = (o) => Object.assign(o, t); \
         return [of(new (class Transition {})()), of(Object.create({})), \
                 of(Object.create(Object.create(Object.create(null))))];",
    );
    let mut state = fresh_state();
    for t in rejected.iter() {
        let err: js_sys::Error = state
            .apply_observed_transition(t)
            .unwrap_err()
            .dyn_into()
            .unwrap();
        assert_eq!(
            String::from(err.message()),
            "Invalid transition: expected a plain object such as { kind, amount?, newCommitment, \
             leafIndex }, not a class instance (a key, a Uint8Array or another object)"
        );
    }
}

#[wasm_bindgen_test]
fn apply_observed_transition_js_shape() {
    let mint = |amount: JsValue| {
        observed(
            "AssetMinting".into(),
            Some(amount),
            MINTED_1000.into(),
            bigint(7),
        )
    };
    // The amount is a BalanceLike: a bigint, a number or a string.
    for amount in [
        bigint(1000),
        JsValue::from(1000),
        JsValue::from_str("0x3e8"),
    ] {
        let mut state: AccountAssetState = fresh_state();
        state.apply_observed_transition(mint(amount)).unwrap();
        assert_eq!(state.leaf_index(), Some(7));
        assert_eq!(state.balance(), bigint(1000));
        assert_eq!(state.commitment().unwrap(), MINTED_1000);
        assert!(!state.has_pending_state());
    }

    // No amount; `0X` and upper-case hex; extra properties ignored; a leaf index up to u64::MAX.
    let mut state: AccountAssetState = fresh_state();
    state.apply_observed_transition(mint(bigint(1000))).unwrap();
    let t = observed(
        "ReceiverAffirmation".into(),
        None,
        format!("0X{}", THEN_RECEIVED[2..].to_uppercase()).into(),
        bigint(u64::MAX),
    );
    js_sys::Reflect::set(&t, &"extra".into(), &JsValue::from(1)).unwrap();
    state.apply_observed_transition(t).unwrap();
    assert_eq!(state.leaf_index(), Some(u64::MAX));
    assert_eq!(state.counter().unwrap(), 1);
    assert_eq!(state.commitment().unwrap(), THEN_RECEIVED);

    // `amount: null`, as the indexer's rows carry for the kinds without an amount, is no amount.
    let mut state: AccountAssetState = fresh_state();
    state.apply_observed_transition(mint(bigint(1000))).unwrap();
    let t = observed(
        "ReceiverAffirmation".into(),
        Some(JsValue::NULL),
        THEN_RECEIVED.into(),
        bigint(8),
    );
    state.apply_observed_transition(t).unwrap();
    assert_eq!(state.leaf_index(), Some(8));
    assert_eq!(state.commitment().unwrap(), THEN_RECEIVED);

    let mut state: AccountAssetState = fresh_state();
    state.set_leaf_index(3);
    let good = |f: &dyn Fn(&js_sys::Object)| {
        let t: js_sys::Object = mint(bigint(1000)).unchecked_into();
        f(&t);
        JsValue::from(t)
    };
    let with = |key: &'static str, v: JsValue| {
        good(&move |t: &js_sys::Object| {
            js_sys::Reflect::set(t, &key.into(), &v).unwrap();
        })
    };
    let without = |key: &'static str| {
        good(&move |t: &js_sys::Object| {
            js_sys::Reflect::delete_property(t, &key.into()).unwrap();
        })
    };

    // Not a plain object, or one whose reads throw.
    for t in [
        JsValue::UNDEFINED,
        JsValue::NULL,
        JsValue::from(5),
        JsValue::from_str("AssetMinting"),
        js_sys::Array::new().into(),
        js_sys::Uint8Array::new_with_length(32).into(),
    ] {
        rejects(&mut state, t, "InvalidInput");
    }
    // A `Proxy` whose trap throws, or a revoked one (not given to `rejects`, whose `{:?}` would
    // run the trap).
    for source in [
        "new Proxy({}, { get() { throw new Error('trap'); } })",
        "(() => { const r = Proxy.revocable({}, {}); r.revoke(); return r.proxy; })()",
    ] {
        let before = state.to_bytes();
        let err = state
            .apply_observed_transition(js_sys::eval(source).unwrap())
            .expect_err(source);
        assert_eq!(code(err), "InvalidInput", "{}", source);
        assert_eq!(state.to_bytes(), before, "{}", source);
    }
    // Each error names the argument or the field.
    let message = |state: &mut AccountAssetState, t: JsValue| {
        let err: js_sys::Error = state
            .apply_observed_transition(t)
            .unwrap_err()
            .dyn_into()
            .unwrap();
        String::from(err.message())
    };
    assert_eq!(
        message(&mut state, JsValue::from(5)),
        "Invalid transition: expected an object such as { kind, amount?, newCommitment, \
         leafIndex }, not 5"
    );
    assert_eq!(
        message(&mut state, with("kind", JsValue::from(1))),
        "Invalid kind: expected a string"
    );
    assert_eq!(
        message(&mut state, with("newCommitment", JsValue::NULL)),
        "Invalid newCommitment: expected a string"
    );
    assert!(message(&mut state, with("amount", JsValue::TRUE)).starts_with("Invalid amount: "));
    // The wrong type for a field, or a missing required field: InvalidInput, nothing coerced.
    let bad_fields: Vec<JsValue> = vec![
        without("kind"),
        with("kind", JsValue::from(1)),
        with("kind", JsValue::NULL),
        with("amount", JsValue::from(true)),
        with("amount", JsValue::from(-1)),
        with("amount", JsValue::from_str("")),
        without("newCommitment"),
        with(
            "newCommitment",
            js_sys::Uint8Array::new_with_length(32).into(),
        ),
        with("newCommitment", JsValue::from_str("0xzz")),
        without("leafIndex"),
        with("leafIndex", JsValue::from(7)),
        with("leafIndex", JsValue::from_str("7")),
        with("leafIndex", js_sys::BigInt::from(-1i64).into()),
        with(
            "leafIndex",
            js_sys::BigInt::from(u128::from(u64::MAX) + 1).into(),
        ),
        // An amount where none is taken, and none where one is.
        with("kind", JsValue::from_str("ReceiverAffirmation")),
        without("amount"),
        // A null amount is no amount: AssetMinting is still missing its amount.
        with("amount", JsValue::NULL),
        with("kind", JsValue::from_str("AccountAssetRegistration")),
    ];
    for t in bad_fields {
        rejects(&mut state, t, "InvalidInput");
    }
    // Hex of the wrong length.
    rejects(
        &mut state,
        with("newCommitment", JsValue::from_str("0x1234")),
        "DecodeFailed",
    );
    // Names are case-sensitive.
    for kind in ["assetMinting", "Mint", ""] {
        rejects(
            &mut state,
            with("kind", kind.into()),
            "UnknownTransitionKind",
        );
    }
    // The wrong amount: the commitment doesn't match, and nothing changes.
    rejects(
        &mut state,
        with("amount", bigint(999)),
        "CommitmentMismatch",
    );
    rejects(
        &mut state,
        with("newCommitment", THEN_RECEIVED.into()),
        "CommitmentMismatch",
    );
    assert_eq!(state.leaf_index(), Some(3));
    // Still usable, and the right update applies.
    state.apply_observed_transition(mint(bigint(1000))).unwrap();
    assert_eq!(state.leaf_index(), Some(7));
}

const FEE_VECTORS: &str = include_str!("vectors/fee-recovery-v1.json");

#[wasm_bindgen_test]
fn fee_recovery_vectors_match() {
    let file: serde_json::Value = serde_json::from_str(FEE_VECTORS).unwrap();
    assert_eq!(file["version"], 1);
    let keys: AccountKeys = keys_of(
        file["mnemonic"].as_str().unwrap(),
        file["account"].as_u64().unwrap() as u32,
    );
    let mut state: FeeAccountState = keys
        .derive_fee_account_state(
            JsValue::from(file["amount"].as_u64().unwrap()),
            did(file["did"].as_str().unwrap()),
        )
        .unwrap();
    let states = file["states"].as_array().unwrap();
    assert_eq!(states.len(), 3);
    assert_eq!(state.commitment().unwrap(), states[0]["commitmentHex"]);
    assert_eq!(state.nullifier().unwrap(), states[0]["nullifierHex"]);
    // The top-up publishes the initial nullifier; the payment publishes the next one.
    let upcoming = state.upcoming_nullifiers(JsValue::from(3)).unwrap();
    assert_eq!(upcoming[1], states[1]["nullifierHex"].as_str().unwrap());
    assert_eq!(upcoming[2], states[2]["nullifierHex"].as_str().unwrap());

    let transition = |kind: &str, amount: u64, new_commitment: &str, leaf_index: u64| {
        let object = js_sys::Object::new();
        js_sys::Reflect::set(&object, &"kind".into(), &kind.into()).unwrap();
        js_sys::Reflect::set(&object, &"amount".into(), &JsValue::from(amount)).unwrap();
        js_sys::Reflect::set(&object, &"newCommitment".into(), &new_commitment.into()).unwrap();
        js_sys::Reflect::set(&object, &"leafIndex".into(), &JsValue::from(leaf_index)).unwrap();
        object.into()
    };
    state
        .apply_observed_transition(transition(
            "FeeAccountTopup",
            file["topupAmount"].as_u64().unwrap(),
            states[1]["commitmentHex"].as_str().unwrap(),
            1,
        ))
        .unwrap();
    assert_eq!(state.commitment().unwrap(), states[1]["commitmentHex"]);
    assert_eq!(state.nullifier().unwrap(), states[1]["nullifierHex"]);
    state
        .apply_observed_transition(transition(
            "FeePayment",
            file["paymentAmount"].as_u64().unwrap(),
            states[2]["commitmentHex"].as_str().unwrap(),
            2,
        ))
        .unwrap();
    assert_eq!(state.commitment().unwrap(), states[2]["commitmentHex"]);
    assert_eq!(state.nullifier().unwrap(), states[2]["nullifierHex"]);
}
