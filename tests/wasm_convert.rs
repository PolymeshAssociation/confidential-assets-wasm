//! The JavaScript-boundary conversions in `polymesh_dart_wasm::convert`, and the bindings that use
//! them.

use polymesh_dart_wasm::convert::*;
use polymesh_dart_wasm::*;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_test::*;

const ABANDON_ABOUT: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

/// A valid 32-byte identity, as hex.
const VALID_DID: &str = "0x0707070707070707070707070707070707070707070707070707070707070707";

fn js(expr: &str) -> JsValue {
    js_sys::eval(expr).unwrap()
}

fn keys() -> AccountKeys {
    MasterSeed::from_mnemonic(String::from(ABANDON_ABOUT), None)
        .unwrap()
        .derive_account_keys(JsValue::from(0))
        .unwrap()
}

fn assert_invalid<T: core::fmt::Debug>(r: WasmResult<T>, what: &str) {
    match r {
        Ok(v) => panic!("{} must be rejected, got {:?}", what, v),
        Err(e) => assert_eq!(e.code, ErrorCode::InvalidInput, "{}: {}", what, e),
    }
}

/// The `code` of a thrown `DartWasmError`.
fn thrown_code(err: JsValue) -> String {
    let err: js_sys::Error = err.dyn_into().expect("errors are Error objects");
    js_sys::Reflect::get(&err, &JsValue::from_str("code"))
        .unwrap()
        .as_string()
        .expect("code is a string")
}

#[wasm_bindgen_test]
fn parse_balance_edges() {
    for (expr, expected) in [
        ("2n**53n + 1n", 9_007_199_254_740_993u64),
        ("2n**64n - 1n", u64::MAX),
        ("0n", 0),
        ("\" 12 \"", 12),
        ("\"0x3e8\"", 1000),
        ("1000", 1000),
        ("2**53 - 1", (1 << 53) - 1),
    ] {
        assert_eq!(parse_balance(&js(expr)), Ok(expected), "{}", expr);
    }
    for expr in [
        "2n**64n",
        "-1n",
        "\"\"",
        "\"-1\"",
        "1.5",
        "-1",
        "true",
        "false",
        "[5]",
        "2**53",
        "null",
        "undefined",
        "({})",
        "NaN",
    ] {
        assert_invalid(parse_balance(&js(expr)), expr);
    }
}

#[wasm_bindgen_test]
fn balance_to_js_is_always_bigint() {
    for balance in [0, 1000, (1 << 53) - 1, 1 << 53, u64::MAX] {
        let value = balance_to_js(balance);
        assert!(value.is_bigint(), "{}", balance);
        assert_eq!(parse_balance(&value), Ok(balance));
    }
}

#[wasm_bindgen_test]
fn parse_bytes_rejects_numbers() {
    // `new Uint8Array(32)` is 32 zero bytes; a number must not be read that way.
    assert_invalid(parse_bytes(&JsValue::from(32)), "32");
    for expr in [
        "null",
        "undefined",
        "true",
        "[1, 2]",
        "({})",
        "new ArrayBuffer(2)",
    ] {
        assert_invalid(parse_bytes(&js(expr)), expr);
    }
    assert_eq!(parse_bytes(&js("new Uint8Array([1, 2])")), Ok(vec![1, 2]));
    assert_eq!(
        parse_bytes(&JsValue::from_str("0xAbCd")),
        Ok(vec![0xab, 0xcd])
    );
    assert_eq!(
        parse_bytes(&JsValue::from_str("0Xabcd")),
        Ok(vec![0xab, 0xcd])
    );
    assert_eq!(
        parse_bytes(&JsValue::from_str("abcd")),
        Ok(vec![0xab, 0xcd])
    );
    assert_invalid(parse_bytes(&JsValue::from_str("hello")), "\"hello\"");
    assert_invalid(parse_bytes(&JsValue::from_str("0xabc")), "\"0xabc\"");
}

#[wasm_bindgen_test]
fn parse_did_rejects_wrong_length() {
    let did = parse_did(&JsValue::from_str(VALID_DID)).unwrap();
    assert_eq!(did.0, [7u8; 32]);
    assert_eq!(did_to_js(&did).as_string().as_deref(), Some(VALID_DID));
    let upper = VALID_DID.replace("0x", "0X");
    assert_eq!(parse_did(&JsValue::from_str(&upper)).unwrap().0, [7u8; 32]);
    assert_eq!(
        parse_did(&js_sys::Uint8Array::from(&[7u8; 32][..]))
            .unwrap()
            .0,
        [7u8; 32]
    );

    for len in [0usize, 31, 33] {
        assert_invalid(
            parse_did(&js_sys::Uint8Array::from(&vec![7u8; len][..])),
            &format!("{} bytes", len),
        );
        assert_invalid(
            parse_did(&JsValue::from_str(&format!("0x{}", "07".repeat(len)))),
            &format!("{} hex bytes", len),
        );
    }
    assert_invalid(parse_did(&JsValue::from(32)), "32");
    assert_invalid(parse_did(&js("new Array(32).fill(7)")), "number array");
    assert_invalid(
        parse_did(&JsValue::from_str(&format!("0x{}", "zz".repeat(32)))),
        "non-hex",
    );

    let settlement_ref = parse_settlement_ref(&JsValue::from_str(VALID_DID)).unwrap();
    assert_eq!(
        settlement_ref_to_js(&settlement_ref).as_string().as_deref(),
        Some(VALID_DID)
    );
    assert_invalid(parse_settlement_ref(&JsValue::from(32)), "32");
}

#[wasm_bindgen_test]
fn parse_array_checks_length() {
    assert_eq!(parse_array::<2>(&JsValue::from_str("0x0102")), Ok([1, 2]));
    assert_invalid(parse_array::<2>(&JsValue::from_str("0x010203")), "3 bytes");
    assert_invalid(parse_array::<2>(&js("new Uint8Array(3)")), "3 bytes");
}

#[wasm_bindgen_test]
fn asset_data_is_hex_with_prefix_else_utf8() {
    assert_eq!(
        parse_asset_data(&JsValue::from_str("cafe")),
        Ok(vec![0x63, 0x61, 0x66, 0x65])
    );
    for s in ["0xcafe", "0XCAFE"] {
        assert_eq!(
            parse_asset_data(&JsValue::from_str(s)),
            Ok(vec![0xca, 0xfe]),
            "{}",
            s
        );
    }
    // Invalid hex keeps v0.1's message. Only one prefix is stripped: v0.1 read `"0x0x12"` as
    // `[0x12]`, and it is now invalid.
    for s in ["0xzz", "0x0x12"] {
        let e = parse_asset_data(&JsValue::from_str(s)).unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidInput, "{}", s);
        assert!(
            e.message
                .starts_with("Failed to decode bytes from hex string: "),
            "{}: {}",
            s,
            e.message
        );
    }
    assert_eq!(
        parse_asset_data(&js("new Uint8Array([1, 2])")),
        Ok(vec![1, 2])
    );
    assert_invalid(parse_asset_data(&JsValue::from(5)), "5");
}

#[wasm_bindgen_test]
fn memo_string_is_utf8_not_hex() {
    assert_eq!(
        parse_memo(&JsValue::from_str("0x12")),
        Ok(vec![0x30, 0x78, 0x31, 0x32])
    );
    assert_eq!(
        parse_memo(&JsValue::from_str("café")),
        Ok("café".as_bytes().to_vec())
    );
    assert_eq!(
        parse_memo(&js("new Uint8Array([0, 255])")),
        Ok(vec![0, 255])
    );
    for expr in ["12", "null", "[1]", "({})"] {
        assert_invalid(parse_memo(&js(expr)), expr);
    }
}

#[wasm_bindgen_test]
fn balance_is_bigint() {
    let registration = keys()
        .register_account_asset_proof(
            JsValue::from(1),
            JsValue::from_str(VALID_DID).unchecked_into(),
            JsValue::UNDEFINED,
        )
        .unwrap();
    let state = registration.get_account_asset_state();
    let balance = state.balance();
    assert_eq!(balance.js_typeof().as_string().as_deref(), Some("bigint"));
    assert_eq!(parse_balance(&balance), Ok(0));
}

/// The bindings reject inputs that wasm-bindgen's `JsValue` coercions used to accept.
#[wasm_bindgen_test]
fn bindings_reject_coerced_inputs() {
    let keys = keys();
    // A number used to become 32 zero bytes.
    let err = keys
        .register_account_asset_proof(
            JsValue::from(1),
            JsValue::from(32).unchecked_into(),
            JsValue::UNDEFINED,
        )
        .err()
        .expect("a number DID must be rejected");
    assert_eq!(thrown_code(err), "InvalidInput");

    let public = keys.public_keys();
    let mediator = MasterSeed::from_mnemonic(String::from(ABANDON_ABOUT), None)
        .unwrap()
        .derive_account_keys(JsValue::from(1))
        .unwrap();
    let asset = AssetState::new(
        JsValue::from(7),
        js_sys::Uint8Array::from(&public.to_bytes()[..0]).into(),
        None,
    );
    // Empty asset keys are rejected; build the asset from the mediator's keys instead.
    assert!(asset.is_err());
    let keys_object = js_sys::Object::new();
    let enc = js_sys::Array::of1(&JsValue::from_str(&format!(
        "0x{}",
        hex::encode(mediator.public_keys().encryption_public_key().to_bytes())
    )));
    let med = js_sys::Array::of1(&JsValue::from_str(&format!(
        "0x{}",
        hex::encode(mediator.public_keys().account_public_key().to_bytes())
    )));
    js_sys::Reflect::set(&keys_object, &"encKeys".into(), &enc).unwrap();
    js_sys::Reflect::set(&keys_object, &"mediators".into(), &med).unwrap();
    let asset = AssetState::new(JsValue::from(7), keys_object.into(), None).unwrap();
    for bad in ["true", "[5]", "\"\"", "1.5"] {
        let err = LegBuilder::new(&public, &public, &asset, js(bad).unchecked_into())
            .err()
            .unwrap_or_else(|| panic!("amount {} must be rejected", bad));
        assert_eq!(thrown_code(err), "InvalidInput", "{}", bad);
    }
    let leg: LegBuilder =
        LegBuilder::new(&public, &public, &asset, js("5n").unchecked_into()).unwrap();
    assert_eq!(leg.amount, 5);
    assert_eq!(leg.sender.to_bytes(), public.to_bytes());
    assert_eq!(leg.receiver.to_bytes(), public.to_bytes());
    assert_eq!(leg.asset.to_bytes(), asset.to_bytes());
}

/// Calls `obj[method]()` as JavaScript does, through the class's generated glue.
fn call_method(obj: &JsValue, method: &str) -> Result<JsValue, JsValue> {
    let f: js_sys::Function = js_sys::Reflect::get(obj, &JsValue::from_str(method))?.dyn_into()?;
    f.call0(obj)
}

/// An asset whose only mediator, and auditor, is `mediator`.
fn asset_with_mediator(mediator: &AccountPublicKeys) -> AssetState {
    let keys_object = js_sys::Object::new();
    let hex = |bytes: Vec<u8>| JsValue::from_str(&format!("0x{}", hex::encode(bytes)));
    let enc = js_sys::Array::of1(&hex(mediator.encryption_public_key().to_bytes()));
    let med = js_sys::Array::of1(&hex(mediator.account_public_key().to_bytes()));
    js_sys::Reflect::set(&keys_object, &"encKeys".into(), &enc).unwrap();
    js_sys::Reflect::set(&keys_object, &"mediators".into(), &med).unwrap();
    AssetState::new(JsValue::from(7), keys_object.into(), None).unwrap()
}

/// Assigning `leg.sender`, `leg.receiver` and `leg.asset` from JavaScript copies the object: the
/// caller's object stays usable. wasm-bindgen's generated field setters freed it.
#[wasm_bindgen_test]
fn leg_builder_setters_keep_the_callers_objects() {
    let public = keys().public_keys();
    let other = MasterSeed::from_mnemonic(String::from(ABANDON_ABOUT), None)
        .unwrap()
        .derive_account_keys(JsValue::from(1))
        .unwrap()
        .public_keys();
    let asset = asset_with_mediator(&other);
    let leg: JsValue = LegBuilder::new(&public, &public, &asset, js("5n").unchecked_into())
        .unwrap()
        .into();

    let other_bytes = other.to_bytes();
    let asset_bytes = asset.to_bytes();
    let other_js: JsValue = other.into();
    let asset_js: JsValue = asset.into();
    for field in ["sender", "receiver"] {
        js_sys::Reflect::set(&leg, &field.into(), &other_js).unwrap();
        let read = js_sys::Reflect::get(&leg, &field.into()).unwrap();
        let bytes = call_method(&read, "toBytes").unwrap();
        assert_eq!(
            js_sys::Uint8Array::new(&bytes).to_vec(),
            other_bytes,
            "{}",
            field
        );
    }
    js_sys::Reflect::set(&leg, &"asset".into(), &asset_js).unwrap();
    // The caller's objects still work.
    let bytes = call_method(&other_js, "toBytes").expect("the keys object is still usable");
    assert_eq!(js_sys::Uint8Array::new(&bytes).to_vec(), other_bytes);
    let bytes = call_method(&asset_js, "toBytes").expect("the asset object is still usable");
    assert_eq!(js_sys::Uint8Array::new(&bytes).to_vec(), asset_bytes);
    let read = js_sys::Reflect::get(&leg, &"asset".into()).unwrap();
    let bytes = call_method(&read, "toBytes").unwrap();
    assert_eq!(js_sys::Uint8Array::new(&bytes).to_vec(), asset_bytes);
}

/// `parse_list` (what `createAsset` reads `mediators` and `auditors` with) reads key objects
/// without consuming them, and rejects what isn't an array of keys.
#[wasm_bindgen_test]
fn parse_list_keeps_the_callers_objects() {
    let public = keys().public_keys();
    let bytes = public.to_bytes();
    let enc_bytes = public.encryption_public_key().to_bytes();
    let keys_js: JsValue = public.into();
    let enc_js: JsValue = keys().public_keys().encryption_public_key().into();
    let list = js_sys::Array::of2(&keys_js, &keys_js);
    let parsed = parse_list(
        &list,
        "mediators",
        "AccountPublicKeys",
        parse_account_public_keys,
    )
    .expect("an array of AccountPublicKeys");
    assert_eq!(parsed.len(), 2);
    let parsed = parse_list(
        &js_sys::Array::of1(&enc_js),
        "auditors",
        "EncryptionPublicKey",
        parse_encryption_public_key,
    )
    .expect("an array of EncryptionPublicKey");
    assert_eq!(parsed.len(), 1);
    let again = call_method(&keys_js, "toBytes").expect("the keys object is still usable");
    assert_eq!(js_sys::Uint8Array::new(&again).to_vec(), bytes);
    let again = call_method(&enc_js, "toBytes").expect("the key object is still usable");
    assert_eq!(js_sys::Uint8Array::new(&again).to_vec(), enc_bytes);

    for bad in ["undefined", "null", "5", "'0x00'", "({})"] {
        let e = parse_list(
            &js(bad),
            "mediators",
            "AccountPublicKeys",
            parse_account_public_keys,
        )
        .unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidInput, "{}", bad);
        assert_eq!(
            e.message, "Invalid mediators: expected an array of AccountPublicKeys",
            "{}",
            bad
        );
    }
    // An element that isn't a key is the key parser's error.
    let e = parse_list(
        &js("[5]"),
        "auditors",
        "EncryptionPublicKey",
        parse_encryption_public_key,
    )
    .unwrap_err();
    assert_eq!(e.code, ErrorCode::InvalidInput);
}

/// The `{ encKeys, mediators }` and `{ enc_keys, mediators }` forms of `AssetState` keys accept a
/// `0X` prefix like `0x`; bad hex in them is `InvalidInput` and hex of the wrong length is
/// `DecodeFailed`, as in the key constructors.
#[wasm_bindgen_test]
fn asset_state_key_object_accepts_upper_case_prefix() {
    let public = keys().public_keys();
    let enc_bytes = public.encryption_public_key().to_bytes();
    let acct_bytes = public.account_public_key().to_bytes();
    let object = |enc_field: &str, enc: &str, med: &str| -> JsValue {
        let o = js_sys::Object::new();
        js_sys::Reflect::set(&o, &enc_field.into(), &js_sys::Array::of1(&enc.into())).unwrap();
        js_sys::Reflect::set(&o, &"mediators".into(), &js_sys::Array::of1(&med.into())).unwrap();
        o.into()
    };
    let enc = format!("0X{}", hex::encode(&enc_bytes));
    let med = format!("0X{}", hex::encode(&acct_bytes));
    for field in ["encKeys", "enc_keys"] {
        let asset = AssetState::new(JsValue::from(7), object(field, &enc, &med), None)
            .unwrap_or_else(|e| panic!("{}: 0X keys rejected: {:?}", field, e));
        assert_eq!(asset.mediator_count(), 1, "{}", field);
    }
    let lower = AssetState::new(
        JsValue::from(7),
        object(
            "encKeys",
            &enc.replacen("0X", "0x", 1),
            &med.replacen("0X", "", 1),
        ),
        None,
    )
    .unwrap();
    assert_eq!(
        lower.to_bytes(),
        AssetState::new(JsValue::from(7), object("encKeys", &enc, &med), None)
            .unwrap()
            .to_bytes()
    );

    let code = |enc: &str, med: &str| match AssetState::new(
        JsValue::from(7),
        object("encKeys", enc, med),
        None,
    ) {
        Ok(_) => panic!("{} / {} must be rejected", enc, med),
        Err(e) => thrown_code(e),
    };
    assert_eq!(code("0Xzz", &med), "InvalidInput");
    assert_eq!(code(&enc, "0X123"), "InvalidInput");
    assert_eq!(code(&enc[..enc.len() - 2], &med), "DecodeFailed");
    assert_eq!(code(&enc, &med[..med.len() - 2]), "DecodeFailed");
}

/// A fixture file of `tests/fixtures/`, without its trailing newline.
macro_rules! fixture {
    ($name:literal) => {
        include_str!(concat!("fixtures/", $name)).trim()
    };
}

/// `parse_u32` and `parse_u8` take a `number` that is an integer in range, and coerce nothing.
#[wasm_bindgen_test]
fn parse_u32_takes_only_integer_numbers() {
    for (expr, expected) in [("0", 0), ("-0", 0), ("7", 7), ("2**32 - 1", u32::MAX)] {
        assert_eq!(parse_u32(&js(expr), "assetId"), Ok(expected), "{}", expr);
    }
    assert_eq!(parse_u8(&js("255"), "legId"), Ok(255));
    for (expr, shown) in [
        ("\"1\"", "\"1\""),
        ("-1", "-1"),
        ("1.5", "1.5"),
        ("2**32", "4294967296"),
        ("NaN", "NaN"),
        ("1n", "a bigint"),
        ("null", "null"),
        ("undefined", "undefined"),
        ("true", "true"),
        ("[1]", "an array"),
    ] {
        let err = parse_u32(&js(expr), "assetId").unwrap_err();
        assert_eq!(err.code, ErrorCode::InvalidInput, "{}", expr);
        assert_eq!(
            err.message,
            format!(
                "Invalid assetId: expected an integer from 0 to 2^32 - 1, not {}",
                shown
            )
        );
    }
    let err = parse_u8(&js("256"), "legId").unwrap_err();
    assert_eq!(
        (err.code, err.message.as_str()),
        (
            ErrorCode::InvalidInput,
            "Invalid legId: expected an integer from 0 to 255, not 256"
        )
    );
}

/// Every exported integer parameter (asset ID, leg ID, block number, tree height, index) rejects
/// a string, a negative number and the other values wasm-bindgen's `u32` glue used to coerce
/// (`"1"` was 1, `-1` was 2^32 - 1), with `InvalidInput` naming the parameter.
#[wasm_bindgen_test]
fn u32_params_reject_strings_and_negatives() {
    let keys = MasterSeed::from_mnemonic(String::from(fixture!("issuer_mnemonic.txt")), None)
        .unwrap()
        .derive_account_keys(JsValue::from(1))
        .unwrap();
    let state =
        AccountAssetState::from_bytes(&hex::decode(&fixture!("receiver/state.hex")[2..]).unwrap())
            .unwrap();
    let path = AccountLeafPathAndRoot::from_hex(fixture!("receiver/path.hex")).unwrap();
    let leg = SettlementLegEncrypted::from_hex(fixture!("receiver/leg.hex")).unwrap();
    let settlement_ref = || -> BytesLike {
        JsValue::from_str(fixture!("receiver/settlement_ref.hex")).unchecked_into()
    };
    let did = || -> DidLike { JsValue::from_str(VALID_DID).unchecked_into() };
    let asset_path =
        AssetLeafPathAndRoot::from_hex(fixture!("codec/AssetLeafPathAndRoot.hex")).unwrap();
    let root = asset_path.get_root().unwrap();
    let asset_leaf_path = AssetLeafPath::from_hex(fixture!("codec/AssetLeafPath.hex")).unwrap();
    let legs = SettlementProof::from_hex(fixture!("codec/SettlementProof.hex"))
        .unwrap()
        .get_encrypted_legs();
    let decrypted: SettlementLegs = legs.try_decrypt(&keys).unwrap();
    let keys_object = || js("({ encKeys: [], mediators: [] })");
    let ok = JsValue::from(0);

    // Each call takes `bad` in one integer parameter, and `ok` in the others.
    type Call<'a> = Box<dyn Fn(JsValue) -> Result<(), JsValue> + 'a>;
    let calls: Vec<(&str, Call)> = vec![
        (
            "assetId",
            Box::new(|bad| {
                keys.register_account_asset_proof(bad, did(), JsValue::UNDEFINED)
                    .map(drop)
            }),
        ),
        (
            "assetId",
            Box::new(|bad| {
                keys.derive_account_asset_state(bad, did(), JsValue::UNDEFINED)
                    .map(drop)
            }),
        ),
        (
            "assetId",
            Box::new(|bad| AssetState::new(bad, keys_object(), None).map(drop)),
        ),
        (
            "legId",
            Box::new(|bad| {
                keys.mediator_affirmation_proof(
                    settlement_ref(),
                    bad,
                    &leg,
                    JsValue::TRUE,
                    ok.clone(),
                    None,
                    None,
                )
                .map(drop)
            }),
        ),
        (
            "assetId",
            Box::new(|bad| {
                keys.mediator_affirmation_proof(
                    settlement_ref(),
                    ok.clone(),
                    &leg,
                    JsValue::TRUE,
                    bad,
                    None,
                    None,
                )
                .map(drop)
            }),
        ),
        (
            "blockNumber",
            Box::new(|bad| {
                SettlementBuilder::new(JsValue::from_str("memo").unchecked_into(), bad, &root)
                    .map(drop)
            }),
        ),
        (
            "assetId",
            Box::new(|bad| {
                let mut builder = SettlementBuilder::new(
                    JsValue::from_str("memo").unchecked_into(),
                    ok.clone(),
                    &root,
                )
                .unwrap();
                builder.add_asset_path(bad, &asset_leaf_path)
            }),
        ),
        ("index", Box::new(|bad| legs.get_leg(bad).map(drop))),
        ("index", Box::new(|bad| decrypted.get_leg(bad).map(drop))),
        (
            "height",
            Box::new(|bad| AssetLeafPathBuilder::new(0, bad, ok.clone()).map(drop)),
        ),
        (
            "blockNumber",
            Box::new(|bad| AssetLeafPathBuilder::new(0, ok.clone(), bad).map(drop)),
        ),
        (
            "height",
            Box::new(|bad| AccountLeafPathBuilder::new(0, bad, ok.clone()).map(drop)),
        ),
        (
            "blockNumber",
            Box::new(|bad| AccountLeafPathBuilder::new(0, ok.clone(), bad).map(drop)),
        ),
        (
            "locationIndex",
            Box::new(|bad| {
                AssetLeafPathBuilder::new(0, JsValue::from(2), ok.clone())
                    .unwrap()
                    .set_node_at_index(bad, None)
            }),
        ),
        (
            "locationIndex",
            Box::new(|bad| {
                AccountLeafPathBuilder::new(0, JsValue::from(2), ok.clone())
                    .unwrap()
                    .set_node_at_index(bad, None)
            }),
        ),
    ];
    // The eight leg proofs of `AccountAssetState`, each with a bad leg ID, then a bad asset ID.
    type Proof = fn(
        &mut AccountAssetState,
        &AccountKeys,
        &AccountLeafPathAndRoot,
        BytesLike,
        JsValue,
        &SettlementLegEncrypted,
        JsValue,
    ) -> Result<(), JsValue>;
    let proofs: [Proof; 8] = [
        |s, k, p, r, l, e, a| s.sender_affirm_proof(k, p, r, l, e, a, None).map(drop),
        |s, k, p, r, l, e, a| {
            s.sender_counter_update_proof(k, p, r, l, e, a, None)
                .map(drop)
        },
        |s, k, p, r, l, e, a| s.sender_revert_proof(k, p, r, l, e, a, None).map(drop),
        |s, k, p, r, l, e, a| s.receiver_affirm_proof(k, p, r, l, e, a, None).map(drop),
        |s, k, p, r, l, e, a| s.receiver_claim_proof(k, p, r, l, e, a, None).map(drop),
        |s, k, p, r, l, e, a| s.receiver_revert_proof(k, p, r, l, e, a, None).map(drop),
        |s, k, p, r, l, e, a| {
            s.instant_sender_affirm_proof(k, p, r, l, e, a, None, None)
                .map(drop)
        },
        |s, k, p, r, l, e, a| {
            s.instant_receiver_affirm_proof(k, p, r, l, e, a, None, None)
                .map(drop)
        },
    ];
    let mut calls = calls;
    for proof in proofs {
        let (state, keys, path, leg) = (&state, &keys, &path, &leg);
        calls.push((
            "legId",
            Box::new(move |bad| {
                proof(
                    &mut state.clone(),
                    keys,
                    path,
                    settlement_ref(),
                    bad,
                    leg,
                    JsValue::from(0),
                )
            }),
        ));
        calls.push((
            "assetId",
            Box::new(move |bad| {
                proof(
                    &mut state.clone(),
                    keys,
                    path,
                    settlement_ref(),
                    JsValue::from(0),
                    leg,
                    bad,
                )
            }),
        ));
    }

    for (k, (name, call)) in calls.iter().enumerate() {
        for bad in [
            "\"1\"",
            "-1",
            "1.5",
            "2**32",
            "NaN",
            "1n",
            "null",
            "undefined",
            "true",
        ] {
            let err = call(js(bad))
                .err()
                .unwrap_or_else(|| panic!("call {} ({}): {} must be rejected", k, name, bad));
            let err: js_sys::Error = err.dyn_into().unwrap();
            assert_eq!(
                thrown_code(err.clone().into()),
                "InvalidInput",
                "call {} {}",
                k,
                bad
            );
            let message = String::from(err.message());
            assert!(
                message.starts_with(&format!("Invalid {}: expected an integer from 0 to ", name)),
                "call {} ({}) {}: {}",
                k,
                name,
                bad,
                message
            );
        }
    }
    // The largest asset ID is accepted, and read back.
    let asset: AssetState = AssetState::new(JsValue::from(u32::MAX), keys_object(), None).unwrap();
    assert_eq!(asset.asset_id(), u32::MAX);
    assert_eq!(asset.leaf_index(), u64::from(u32::MAX));
    // A u8 parameter (a leg ID, a tree height) stops at 255.
    let err = AssetLeafPathBuilder::new(0, JsValue::from(256), ok.clone())
        .err()
        .unwrap();
    assert_eq!(thrown_code(err), "InvalidInput");
}

/// The exported boolean parameters (`frozen` of `new AssetState`, `accept` of
/// `mediatorAffirmationProof`) take only a `boolean`, with `null` and `undefined` meaning `false`
/// for the optional `frozen`. A string, a number or an object such as a Polkadot.js `Option`
/// Codec, which wasm-bindgen's `bool` glue coerced, is `InvalidInput` naming the parameter.
#[wasm_bindgen_test]
fn bool_params_reject_non_booleans() {
    let keys = MasterSeed::from_mnemonic(String::from(fixture!("issuer_mnemonic.txt")), None)
        .unwrap()
        .derive_account_keys(JsValue::from(1))
        .unwrap();
    let leg = SettlementLegEncrypted::from_hex(fixture!("receiver/leg.hex")).unwrap();
    let settlement_ref = || -> BytesLike {
        JsValue::from_str(fixture!("receiver/settlement_ref.hex")).unchecked_into()
    };
    let keys_object = || js("({ encKeys: [], mediators: [] })");
    let frozen = |v: Option<JsValue>| AssetState::new(JsValue::from(7), keys_object(), v);
    let accept = |v: JsValue| {
        keys.mediator_affirmation_proof(
            settlement_ref(),
            JsValue::from(0),
            &leg,
            v,
            JsValue::from(7),
            None,
            None,
        )
        .map(drop)
    };
    for bad in [
        "\"true\"",
        "\"false\"",
        "1",
        "0",
        "1n",
        "({ isSome: true, isTrue: true })",
        "[true]",
        "new Boolean(true)",
    ] {
        for (name, result) in [
            ("frozen", frozen(Some(js(bad))).map(drop)),
            ("accept", accept(js(bad))),
        ] {
            let err: js_sys::Error = result
                .err()
                .unwrap_or_else(|| panic!("{} = {} must be rejected", name, bad))
                .dyn_into()
                .unwrap();
            assert_eq!(
                thrown_code(err.clone().into()),
                "InvalidInput",
                "{} = {}",
                name,
                bad
            );
            let message = String::from(err.message());
            assert!(
                message.starts_with(&format!("Invalid {}: expected a boolean, not ", name)),
                "{} = {}: {}",
                name,
                bad,
                message
            );
        }
    }
    let err: js_sys::Error = frozen(Some(js("({ isSome: true })")))
        .err()
        .unwrap()
        .dyn_into()
        .unwrap();
    assert_eq!(
        String::from(err.message()),
        "Invalid frozen: expected a boolean, not an object"
    );
    // `accept` is required: `null` and `undefined` are rejected too.
    for bad in ["null", "undefined"] {
        let err: js_sys::Error = accept(js(bad)).err().unwrap().dyn_into().unwrap();
        assert!(String::from(err.message()).starts_with("Invalid accept: expected a boolean"));
    }
    // A boolean, and for `frozen` a missing value, is accepted.
    assert!(frozen(Some(JsValue::TRUE)).unwrap().is_frozen());
    assert!(!frozen(Some(JsValue::FALSE)).unwrap().is_frozen());
    for absent in [None, Some(JsValue::NULL), Some(JsValue::UNDEFINED)] {
        assert!(!frozen(absent).unwrap().is_frozen());
    }
    // `accept: true` or `false` passes the parsing; this account isn't the leg's mediator, so
    // the call fails later, with another error.
    for ok in [JsValue::TRUE, JsValue::FALSE] {
        let err: js_sys::Error = accept(ok).err().unwrap().dyn_into().unwrap();
        assert!(!String::from(err.message()).starts_with("Invalid accept"));
    }
}

/// A getter or `Proxy` trap of the `AssetState` keys object that throws, on the object, a field or
/// an element of a field, is an `InvalidInput` `DartWasmError` (it was the value thrown, escaping
/// as a plain `Error`), and the instance stays usable.
#[wasm_bindgen_test]
fn asset_state_throwing_getter_is_coded_error() {
    for source in [
        "({ encKeys: [], get mediators() { throw new Error('boom'); } })",
        "({ get enc_keys() { throw 1; }, mediators: [] })",
        "({ encKeys: Object.defineProperty([], 0, { get() { throw 1; } }), mediators: [] })",
        "({ encKeys: [], mediators: new Proxy([], { get() { throw 1; } }) })",
        "({ encKeys: (() => { const r = Proxy.revocable([], {}); r.revoke(); return r.proxy; })(), mediators: [] })",
        "new Proxy({}, { get() { throw 1; } })",
        "new Proxy({}, { get() { return undefined; }, has() { throw 1; } })",
    ] {
        let err = AssetState::new(JsValue::from(1), js(source), None)
            .err()
            .unwrap_or_else(|| panic!("{} must be rejected", source));
        let err: js_sys::Error = err.dyn_into().expect("errors are Error objects");
        assert_eq!(String::from(err.name()), "DartWasmError", "{}", source);
        assert_eq!(thrown_code(err.clone().into()), "InvalidInput", "{}", source);
        assert_eq!(String::from(err.message()), "Asset keys could not be read");
    }
    // Still usable, and the shape errors keep their serde messages.
    let empty = js("({ encKeys: [], mediators: [] })");
    assert!(AssetState::new(JsValue::from(1), empty, None).is_ok());
    assert!(AssetState::new(
        JsValue::from(1),
        js("({ encKeys: new Set(), mediators: [] })"),
        None
    )
    .is_ok());
    for (source, cause) in [
        ("({ mediators: [] })", "Error: missing field `enc_keys`"),
        ("({ encKeys: [] })", "Error: missing field `mediators`"),
        (
            "({ enc_keys: [], encKeys: [], mediators: [] })",
            "Error: duplicate field `enc_keys`",
        ),
        (
            "({ enc_keys: undefined, mediators: [] })",
            "TypeError: Reflect.get called on non-object",
        ),
        (
            "({ encKeys: [5], mediators: [] })",
            "Error: invalid type: floating point `5.0`, expected a string",
        ),
        (
            "({ encKeys: [,], mediators: [] })",
            "Error: invalid type: unit value, expected a string",
        ),
        (
            "({ encKeys: {}, mediators: [] })",
            "Error: invalid type: JsValue(Object({})), expected a sequence",
        ),
    ] {
        let err: js_sys::Error = AssetState::new(JsValue::from(1), js(source), None)
            .err()
            .unwrap_or_else(|| panic!("{} must be rejected", source))
            .dyn_into()
            .unwrap();
        assert_eq!(
            thrown_code(err.clone().into()),
            "DecodeFailed",
            "{}",
            source
        );
        assert_eq!(
            String::from(err.message()),
            format!("Failed to decode asset keys from object: {}", cause)
        );
    }
}

/// `parse_roles`: the client's `roles` argument, an array of strings.
#[wasm_bindgen_test]
fn parse_roles_reads_an_array_of_strings() {
    assert_eq!(
        parse_roles(&js(r#"["AssetCreator", "Mediator"]"#)).unwrap(),
        vec![String::from("AssetCreator"), String::from("Mediator")]
    );
    // Empty is read as is; the role-claim mapping rejects it.
    assert_eq!(parse_roles(&js("[]")).unwrap(), Vec::<String>::new());
}

#[wasm_bindgen_test]
fn parse_roles_rejects_a_non_array() {
    for (expr, what) in [
        (r#""AssetCreator""#, "a string"),
        ("({ length: 1, 0: 'Auditor' })", "an array-like object"),
        ("undefined", "undefined"),
        ("5", "a number"),
    ] {
        let e = parse_roles(&js(expr)).unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidInput, "{}", what);
        assert_eq!(
            e.message, "Invalid roles: expected an array of strings",
            "{}",
            what
        );
    }
}

#[wasm_bindgen_test]
fn parse_roles_rejects_a_non_string_element() {
    let e = parse_roles(&js(r#"["AssetCreator", 5]"#)).unwrap_err();
    assert_eq!(e.code, ErrorCode::InvalidInput);
    assert_eq!(e.message, "Invalid role: expected a string");
}

#[wasm_bindgen_test]
fn parse_roles_catches_a_throwing_proxy() {
    for (expr, what) in [
        (
            "new Proxy([], { get(t, k) { if (k === 'length') throw new Error('boom'); return Reflect.get(t, k); } })",
            "a throwing length",
        ),
        (
            "new Proxy(['Auditor'], { get(t, k) { if (k === '0') throw new Error('boom'); return Reflect.get(t, k); } })",
            "a throwing element",
        ),
    ] {
        let e = parse_roles(&js(expr)).unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidInput, "{}", what);
        assert_eq!(
            e.message, "Invalid roles: expected an array of strings",
            "{}",
            what
        );
    }
}
