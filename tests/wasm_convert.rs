//! The JavaScript-boundary conversions in `polymesh_dart_wasm::convert`, and the bindings that use
//! them.

mod common;

use common::{code, dart_error};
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
        assert_eq!(parse_balance(&js(expr), "amount"), Ok(expected), "{}", expr);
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
        assert_invalid(parse_balance(&js(expr), "amount"), expr);
    }
}

/// Every balance error names the argument, whichever form the value has.
#[wasm_bindgen_test]
fn parse_balance_errors_name_the_argument() {
    for (expr, message) in [
        (
            "-1n",
            "Invalid maxAmount: expected a bigint from 0 to 2^64 - 1, not -1n",
        ),
        (
            "2n**64n",
            "Invalid maxAmount: expected a bigint from 0 to 2^64 - 1, not 18446744073709551616n",
        ),
        (
            "1.5",
            "Invalid maxAmount: expected a non-negative integer no greater than \
             Number.MAX_SAFE_INTEGER (use a bigint for larger values), not 1.5",
        ),
        (
            "\"-1\"",
            "Invalid maxAmount: expected a decimal or 0x-hex string of an integer from 0 to \
             2^64 - 1, not \"-1\"",
        ),
        (
            "true",
            "Invalid maxAmount: expected a bigint, a number, or a decimal or 0x-hex string, not \
             true",
        ),
        (
            "[5]",
            "Invalid maxAmount: expected a bigint, a number, or a decimal or 0x-hex string, not \
             an array",
        ),
    ] {
        let e = parse_balance(&js(expr), "maxAmount").unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidInput, "{}", expr);
        assert_eq!(e.message, message, "{}", expr);
    }
}

#[wasm_bindgen_test]
fn balance_to_js_is_always_bigint() {
    for balance in [0, 1000, (1 << 53) - 1, 1 << 53, u64::MAX] {
        let value = balance_to_js(balance);
        assert!(value.is_bigint(), "{}", balance);
        assert_eq!(parse_balance(&value, "amount"), Ok(balance));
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
    // Invalid hex is `InvalidInput`. Only one prefix is stripped, so `"0x0x12"` is invalid.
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
        .account_asset_registration(
            JsValue::from(1),
            JsValue::from_str(VALID_DID).unchecked_into(),
            None,
            None,
        )
        .unwrap();
    let state = registration.account_asset_state();
    let balance = state.balance();
    assert_eq!(balance.js_typeof().as_string().as_deref(), Some("bigint"));
    assert_eq!(parse_balance(&balance, "amount"), Ok(0));
}

/// The bindings reject inputs that wasm-bindgen's own `JsValue` conversions would coerce.
#[wasm_bindgen_test]
fn bindings_reject_coerced_inputs() {
    let keys = keys();
    // wasm-bindgen's conversion would read a number as 32 zero bytes.
    let err = keys
        .account_asset_registration(
            JsValue::from(1),
            JsValue::from(32).unchecked_into(),
            None,
            None,
        )
        .err()
        .expect("a number DID must be rejected");
    assert_eq!(code(err), "InvalidInput");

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
        assert_eq!(code(err.clone()), "InvalidInput", "{}", bad);
        assert!(dart_error(err).1.starts_with("Invalid amount: "), "{}", bad);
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

    let rejection = |enc: &str, med: &str| match AssetState::new(
        JsValue::from(7),
        object("encKeys", enc, med),
        None,
    ) {
        Ok(_) => panic!("{} / {} must be rejected", enc, med),
        Err(e) => code(e),
    };
    assert_eq!(rejection("0Xzz", &med), "InvalidInput");
    assert_eq!(rejection(&enc, "0X123"), "InvalidInput");
    assert_eq!(rejection(&enc[..enc.len() - 2], &med), "DecodeFailed");
    assert_eq!(rejection(&enc, &med[..med.len() - 2]), "DecodeFailed");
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
        ("1n", "1n"),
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

/// `parse_optional_u32` reads `null` and `undefined` as absent, and anything else as `parse_u32`.
#[wasm_bindgen_test]
fn parse_optional_u32_reads_absent_as_none() {
    for absent in [None, Some(JsValue::NULL), Some(JsValue::UNDEFINED)] {
        assert_eq!(parse_optional_u32(absent, "blockNumber"), Ok(None));
    }
    assert_eq!(
        parse_optional_u32(Some(js("7")), "blockNumber"),
        Ok(Some(7))
    );
    let err = parse_optional_u32(Some(js("1n")), "blockNumber").unwrap_err();
    assert_eq!(
        (err.code, err.message.as_str()),
        (
            ErrorCode::InvalidInput,
            "Invalid blockNumber: expected an integer from 0 to 2^32 - 1, not 1n"
        )
    );
}

/// Every exported integer parameter (asset ID, leg ID, block number, tree height, index) rejects
/// a string, a negative number and the other values wasm-bindgen's `u32` glue coerces (`"1"` to
/// 1, `-1` to 2^32 - 1), with `InvalidInput` naming the parameter.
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
    // A `LegRef` of the receiver's leg with the leg ID `leg_id`, and a `LegCheck` of `asset_id`.
    let leg_ref = |leg_id: JsValue| -> JsValue {
        let leg_ref = js(&format!(
            "({{ settlementRef: '{}' }})",
            fixture!("receiver/settlement_ref.hex")
        ));
        js_sys::Reflect::set(&leg_ref, &"legId".into(), &leg_id).unwrap();
        leg_ref
    };
    let check = |asset_id: JsValue| -> JsValue {
        let check = js("({})");
        js_sys::Reflect::set(&check, &"assetId".into(), &asset_id).unwrap();
        check
    };
    let did = || -> DidLike { JsValue::from_str(VALID_DID).unchecked_into() };
    let asset_path =
        AssetLeafPathAndRoot::from_hex(fixture!("codec/AssetLeafPathAndRoot.hex")).unwrap();
    let root = asset_path.root().unwrap();
    let asset_leaf_path = AssetLeafPath::from_hex(fixture!("codec/AssetLeafPath.hex")).unwrap();
    let legs = SettlementProof::from_hex(fixture!("codec/SettlementProof.hex"))
        .unwrap()
        .encrypted_legs();
    let decrypted: SettlementLegs = legs.try_decrypt(&keys).unwrap();
    let keys_object = || js("({ encKeys: [], mediators: [] })");
    let ok = JsValue::from(0);

    // Each call takes `bad` in one integer parameter, and `ok` in the others.
    type Call<'a> = Box<dyn Fn(JsValue) -> Result<(), JsValue> + 'a>;
    let calls: Vec<(&str, Call)> = vec![
        (
            "assetId",
            Box::new(|bad| {
                keys.account_asset_registration(bad, did(), None, None)
                    .map(drop)
            }),
        ),
        (
            "assetId",
            Box::new(|bad| keys.derive_account_asset_state(bad, did(), None).map(drop)),
        ),
        (
            "assetId",
            Box::new(|bad| AssetState::new(bad, keys_object(), None).map(drop)),
        ),
        (
            "legId",
            Box::new(|bad| {
                keys.mediator_affirmation_proof(
                    leg_ref(bad),
                    &leg,
                    JsValue::TRUE,
                    check(ok.clone()),
                    None,
                )
                .map(drop)
            }),
        ),
        (
            "assetId",
            Box::new(|bad| {
                keys.mediator_affirmation_proof(
                    leg_ref(ok.clone()),
                    &leg,
                    JsValue::TRUE,
                    check(bad),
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
            Box::new(|bad| {
                AssetLeafPathBuilder::new(JsValue::from(0u64), bad, ok.clone()).map(drop)
            }),
        ),
        (
            "blockNumber",
            Box::new(|bad| {
                AssetLeafPathBuilder::new(JsValue::from(0u64), ok.clone(), bad).map(drop)
            }),
        ),
        (
            "height",
            Box::new(|bad| {
                AccountLeafPathBuilder::new(JsValue::from(0u64), bad, ok.clone()).map(drop)
            }),
        ),
        (
            "blockNumber",
            Box::new(|bad| {
                AccountLeafPathBuilder::new(JsValue::from(0u64), ok.clone(), bad).map(drop)
            }),
        ),
        (
            "locationIndex",
            Box::new(|bad| {
                AssetLeafPathBuilder::new(JsValue::from(0u64), JsValue::from(2), ok.clone())
                    .unwrap()
                    .set_node_at_index(bad, None)
            }),
        ),
        (
            "locationIndex",
            Box::new(|bad| {
                AccountLeafPathBuilder::new(JsValue::from(0u64), JsValue::from(2), ok.clone())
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
        JsValue,
        &SettlementLegEncrypted,
        JsValue,
    ) -> Result<(), JsValue>;
    let proofs: [Proof; 8] = [
        |s, k, p, r, e, c| s.sender_affirmation_proof(k, p, r, e, c, None).map(drop),
        |s, k, p, r, e, c| s.sender_counter_update_proof(k, p, r, e, c, None).map(drop),
        |s, k, p, r, e, c| {
            s.sender_revert_affirmation_proof(k, p, r, e, c, None)
                .map(drop)
        },
        |s, k, p, r, e, c| s.receiver_affirmation_proof(k, p, r, e, c, None).map(drop),
        |s, k, p, r, e, c| s.receiver_claim_proof(k, p, r, e, c, None).map(drop),
        |s, k, p, r, e, c| {
            s.receiver_revert_affirmation_proof(k, p, r, e, c, None)
                .map(drop)
        },
        |s, k, p, r, e, c| {
            s.instant_sender_affirmation_proof(k, p, r, e, c, None)
                .map(drop)
        },
        |s, k, p, r, e, c| {
            s.instant_receiver_affirmation_proof(k, p, r, e, c, None)
                .map(drop)
        },
    ];
    let mut calls = calls;
    for proof in proofs {
        let (state, keys, path, leg) = (&state, &keys, &path, &leg);
        let (leg_ref, check) = (&leg_ref, &check);
        calls.push((
            "legId",
            Box::new(move |bad| {
                proof(
                    &mut state.clone(),
                    keys,
                    path,
                    leg_ref(bad),
                    leg,
                    check(JsValue::from(0)),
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
                    leg_ref(JsValue::from(0)),
                    leg,
                    check(bad),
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
            assert_eq!(code(err.clone()), "InvalidInput", "call {} {}", k, bad);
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
    let err = AssetLeafPathBuilder::new(JsValue::from(0u64), JsValue::from(256), ok.clone())
        .err()
        .unwrap();
    assert_eq!(code(err), "InvalidInput");
}

/// `parse_u64` takes a `bigint` from 0 to 2^64 - 1, and coerces or wraps nothing.
#[wasm_bindgen_test]
fn parse_u64_takes_only_bigints_in_range() {
    for (expr, expected) in [
        ("0n", 0),
        ("-0n", 0),
        ("7n", 7),
        ("2n ** 53n + 1n", (1 << 53) + 1),
        ("2n ** 64n - 1n", u64::MAX),
    ] {
        assert_eq!(parse_u64(&js(expr), "leafIndex"), Ok(expected), "{}", expr);
    }
    for (expr, shown) in [
        ("-1n", "-1n"),
        ("2n ** 64n", "18446744073709551616n"),
        ("-(2n ** 63n)", "-9223372036854775808n"),
        ("\"7\"", "\"7\""),
        ("7", "7"),
        ("1.5", "1.5"),
        ("true", "true"),
        ("null", "null"),
        ("undefined", "undefined"),
        ("[7n]", "an array"),
        ("({ toString: () => '7' })", "an object"),
    ] {
        let err = parse_u64(&js(expr), "leafIndex").unwrap_err();
        assert_eq!(err.code, ErrorCode::InvalidInput, "{}", expr);
        assert_eq!(
            err.message,
            format!(
                "Invalid leafIndex: expected a bigint from 0 to 2^64 - 1, not {}",
                shown
            )
        );
    }
}

/// The leaf path builders' `leafIndex` (the constructor's and `setLeaf`'s) is read with
/// `parse_u64`: a value wasm-bindgen's `u64` glue wrapped or coerced is `InvalidInput` naming
/// `leafIndex`, before the other arguments are read.
#[wasm_bindgen_test]
fn leaf_path_builder_leaf_index_is_a_strict_bigint() {
    let ok = || JsValue::from(1);
    type Call = Box<dyn Fn(JsValue) -> Result<(), JsValue>>;
    let calls: Vec<(&str, Call)> = vec![
        (
            "new AssetLeafPathBuilder",
            Box::new(move |bad| AssetLeafPathBuilder::new(bad, js("256"), ok()).map(drop)),
        ),
        (
            "new AccountLeafPathBuilder",
            Box::new(move |bad| AccountLeafPathBuilder::new(bad, js("256"), ok()).map(drop)),
        ),
        (
            "AssetLeafPathBuilder.setLeaf",
            Box::new(move |bad| {
                AssetLeafPathBuilder::new(JsValue::from(0u64), js("2"), ok())
                    .unwrap()
                    .set_leaf(bad, Some(js("5")))
            }),
        ),
        (
            "AccountLeafPathBuilder.setLeaf",
            Box::new(move |bad| {
                AccountLeafPathBuilder::new(JsValue::from(0u64), js("2"), ok())
                    .unwrap()
                    .set_leaf(bad, Some(js("5")))
            }),
        ),
    ];
    for (name, call) in &calls {
        for (expr, shown) in [
            ("-1n", "-1n"),
            ("2n ** 64n", "18446744073709551616n"),
            ("\"7\"", "\"7\""),
            ("0", "0"),
            ("true", "true"),
        ] {
            let (code, message) = dart_error(call(js(expr)).unwrap_err());
            assert_eq!(code, "InvalidInput", "{}({})", name, expr);
            // Named `leafIndex`, so it was read before the bad height (or leaf) that follows.
            assert_eq!(
                message,
                format!(
                    "Invalid leafIndex: expected a bigint from 0 to 2^64 - 1, not {}",
                    shown
                ),
                "{}({})",
                name,
                expr
            );
        }
    }
    // A `bigint` leaf index is read as is (the builder checks its range against the tree).
    let mut builder = AssetLeafPathBuilder::new(js("3n"), js("2"), JsValue::from(1)).unwrap();
    assert!(builder.leaf_indices().contains(&3));
    builder.set_leaf(js("3n"), None).expect("removing leaf 3");
    let builder = AccountLeafPathBuilder::new(js("3n"), js("2"), JsValue::from(1)).unwrap();
    assert!(builder.leaf_indices().contains(&3));
}

/// `leg.amount = v` reads `v` as the constructor reads its amount, a `BalanceLike`: a `bigint`,
/// a safe-integer `number` or a decimal or hex string. wasm-bindgen's generated `u64` field
/// setter wrapped `-1n` to 2^64 - 1 and `2n ** 64n` to 0, and read `true` as 1. A rejected value
/// throws `InvalidInput` from the assignment and leaves the amount unchanged.
#[wasm_bindgen_test]
fn leg_builder_amount_setter_is_a_strict_balance() {
    let public = keys().public_keys();
    let asset = asset_with_mediator(&public);
    let leg: JsValue = LegBuilder::new(&public, &public, &asset, js("5n").unchecked_into())
        .unwrap()
        .into();
    let amount = || js_sys::Reflect::get(&leg, &"amount".into()).unwrap();
    assert_eq!(amount(), js("5n"));

    for bad in [
        "-1n",
        "2n ** 64n",
        "true",
        "1.5",
        "-1",
        "2**53",
        "\"\"",
        "null",
        "[5]",
    ] {
        // `Reflect.set` runs the generated setter, which throws what the Rust setter returns.
        let err = js_sys::Reflect::set(&leg, &"amount".into(), &js(bad))
            .expect_err(&format!("leg.amount = {} must throw", bad));
        assert_eq!(code(err.clone()), "InvalidInput", "leg.amount = {}", bad);
        assert!(
            dart_error(err).1.starts_with("Invalid amount: "),
            "leg.amount = {}",
            bad
        );
        assert_eq!(
            amount(),
            js("5n"),
            "leg.amount = {} changed the amount",
            bad
        );
    }
    for (good, expected) in [
        ("7n", "7n"),
        ("1000", "1000n"),
        ("\"250\"", "250n"),
        ("\"0x3e8\"", "1000n"),
        ("2n ** 64n - 1n", "2n ** 64n - 1n"),
    ] {
        js_sys::Reflect::set(&leg, &"amount".into(), &js(good)).unwrap();
        assert_eq!(amount(), js(expected), "leg.amount = {}", good);
        assert!(amount().is_bigint(), "leg.amount reads back a bigint");
    }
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
    let leg_ref = || {
        js(&format!(
            "({{ settlementRef: '{}', legId: 0 }})",
            fixture!("receiver/settlement_ref.hex")
        ))
    };
    let keys_object = || js("({ encKeys: [], mediators: [] })");
    let frozen = |v: Option<JsValue>| AssetState::new(JsValue::from(7), keys_object(), v);
    let accept = |v: JsValue| {
        keys.mediator_affirmation_proof(leg_ref(), &leg, v, js("({ assetId: 7 })"), None)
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
            assert_eq!(code(err.clone()), "InvalidInput", "{} = {}", name, bad);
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

/// Every `submitter` parameter (`SettlementBuilder.build`, the two instant affirmation proofs and
/// `mediatorAffirmationProof`) takes an `AccountIdLike`: a 32-byte account ID, as a `Uint8Array`
/// or a hex string, or an SS58 address of one, with any network prefix; or `null` or `undefined`
/// for none. Anything else is `InvalidInput` naming `submitter`.
#[wasm_bindgen_test]
fn submitter_params_reject_non_account_ids() {
    let seed =
        MasterSeed::from_mnemonic(String::from(fixture!("issuer_mnemonic.txt")), None).unwrap();
    let account = |n: u32| seed.derive_account_keys(JsValue::from(n)).unwrap();
    let state =
        |hex: &str| AccountAssetState::from_bytes(&hex::decode(&hex[2..]).unwrap()).unwrap();
    // The leg arguments of a fixture's leg 0: its `LegRef`, its leg, and a check of asset 0.
    let leg = |settlement_ref: &str, leg: &str| {
        (
            js(&format!(
                "({{ settlementRef: '{}', legId: 0 }})",
                settlement_ref
            )),
            SettlementLegEncrypted::from_hex(leg).unwrap(),
            js("({ assetId: 0 })"),
        )
    };
    let asset_path =
        AssetLeafPathAndRoot::from_hex(fixture!("codec/AssetLeafPathAndRoot.hex")).unwrap();

    // Each call builds with `submitter`; the other arguments are valid for the fixture's party.
    type Call<'a> = Box<dyn Fn(JsValue) -> Result<(), JsValue> + 'a>;
    let calls: Vec<(&str, Call)> = vec![
        (
            "SettlementBuilder.build",
            Box::new(|submitter| {
                SettlementBuilder::new(
                    JsValue::from_str("memo").unchecked_into(),
                    JsValue::from(asset_path.root_block()),
                    &asset_path.root().unwrap(),
                )
                .unwrap()
                .build(Some(submitter))
                .map(drop)
            }),
        ),
        (
            "instantSenderAffirmationProof",
            Box::new(|submitter| {
                let (leg_ref, leg, check) = leg(
                    fixture!("sender/settlement_ref.hex"),
                    fixture!("sender/leg.hex"),
                );
                state(fixture!("sender/state.hex"))
                    .instant_sender_affirmation_proof(
                        &account(0),
                        &AccountLeafPathAndRoot::from_hex(fixture!("sender/path.hex")).unwrap(),
                        leg_ref,
                        &leg,
                        check,
                        Some(submitter),
                    )
                    .map(drop)
            }),
        ),
        (
            "instantReceiverAffirmationProof",
            Box::new(|submitter| {
                let (leg_ref, leg, check) = leg(
                    fixture!("receiver/settlement_ref.hex"),
                    fixture!("receiver/leg.hex"),
                );
                state(fixture!("receiver/state.hex"))
                    .instant_receiver_affirmation_proof(
                        &account(1),
                        &AccountLeafPathAndRoot::from_hex(fixture!("receiver/path.hex")).unwrap(),
                        leg_ref,
                        &leg,
                        check,
                        Some(submitter),
                    )
                    .map(drop)
            }),
        ),
        (
            "mediatorAffirmationProof",
            Box::new(|submitter| {
                let (leg_ref, leg, check) = leg(
                    fixture!("sender_affirmed/settlement_ref.hex"),
                    fixture!("sender_affirmed/leg.hex"),
                );
                account(2)
                    .mediator_affirmation_proof(
                        leg_ref,
                        &leg,
                        JsValue::TRUE,
                        check,
                        Some(submitter),
                    )
                    .map(drop)
            }),
        ),
    ];

    for (name, call) in &calls {
        for bad in [
            "'0x1234'",
            "'0x' + '00'.repeat(33)",
            "'0x' + 'zz'.repeat(32)",
            // 31 bytes of bare hex: not hex at that length, so read as SS58, which it isn't. The
            // SS58 decoder's own cases are tested in `core::account_id`.
            "'07'.repeat(31)",
            "new Uint8Array(31)",
            "new Uint8Array(33)",
            "Array(32).fill(7)",
            "5",
            "5n",
            "true",
            "({})",
        ] {
            let (code, message) = dart_error(
                call(js(bad))
                    .err()
                    .unwrap_or_else(|| panic!("{}: submitter {} must be rejected", name, bad)),
            );
            assert_eq!(code, "InvalidInput", "{} {}: {}", name, bad, message);
            assert!(
                message.starts_with("Invalid submitter: "),
                "{} {}: {}",
                name,
                bad,
                message
            );
        }
        for ok in [
            "new Uint8Array(32).fill(7)",
            "'0x' + '07'.repeat(32)",
            "'07'.repeat(32)",
            // `//Alice`'s account ID on Polymesh (prefix 12).
            "'2HFAAoz9ZGHnLL84ytDhVBXggYv4avQCiS5ajtKLudRhUFrh'",
            "null",
            "undefined",
        ] {
            if let Err(e) = call(js(ok)) {
                panic!(
                    "{}: submitter {} is accepted: {:?}",
                    name,
                    ok,
                    dart_error(e)
                );
            }
        }
    }
}

/// The `AssetState` keys object is read through `Reflect`, so nothing it throws escapes as a plain
/// `Error`, and the instance stays usable. A `Proxy` whose every read throws, or a revoked one, is
/// the `InvalidInput` of a value that isn't `AssetKeysLike`. Any other error names the field (or
/// the element, `encKeys[0]`), and keeps the code the key would have on its own: a missing,
/// unreadable or duplicated field is `InvalidInput`.
#[wasm_bindgen_test]
fn asset_state_object_form_errors() {
    let invalid = "Invalid AssetKeys input. Expected hex string, Uint8Array, ArrayBuffer, \
                   Polkadot.js Codec with toU8a() method, or an object with encKeys (or enc_keys) \
                   and mediators";
    // (source, the start of the message): every case is `InvalidInput`.
    let cases = [
        (
            "({ encKeys: [], get mediators() { throw new Error('boom'); } })",
            "Invalid AssetKeys: reading mediators threw",
        ),
        (
            "({ get enc_keys() { throw 1; }, mediators: [] })",
            "Invalid AssetKeys: reading enc_keys threw",
        ),
        ("new Proxy({}, { get() { throw 1; } })", invalid),
        (
            "(() => { const r = Proxy.revocable({}, {}); r.revoke(); return r.proxy; })()",
            invalid,
        ),
        ("[0, 0]", invalid),
        ("null", invalid),
        ("5", invalid),
        ("new Map()", invalid),
        (
            "({ encKeys: Object.defineProperty([], 0, { get() { throw 1; } }), mediators: [] })",
            "Invalid encKeys: ",
        ),
        (
            "({ encKeys: [], mediators: new Proxy([], { get() { throw 1; } }) })",
            "Invalid mediators: ",
        ),
        (
            "({ encKeys: (() => { const r = Proxy.revocable([], {}); r.revoke(); return r.proxy; })(), mediators: [] })",
            "Invalid encKeys: ",
        ),
        ("({ mediators: [] })", "Invalid encKeys: "),
        ("({ encKeys: [] })", "Invalid mediators: "),
        ("({ encKeys: [], mediators: null })", "Invalid mediators: "),
        ("({ enc_keys: undefined, mediators: [] })", "Invalid encKeys: "),
        (
            "({ enc_keys: [], encKeys: [], mediators: [] })",
            "Invalid AssetKeys: give encKeys or enc_keys, not both",
        ),
        ("({ encKeys: [5], mediators: [] })", "Invalid encKeys[0]: "),
        ("({ enc_keys: [,], mediators: [] })", "Invalid enc_keys[0]: "),
        ("({ encKeys: {}, mediators: [] })", "Invalid encKeys: "),
        ("({ encKeys: new Set(), mediators: [] })", "Invalid encKeys: "),
        ("({ encKeys: [], mediators: '0x00' })", "Invalid mediators: "),
    ];
    for (source, message) in cases {
        let err: js_sys::Error = AssetState::new(JsValue::from(1), js(source), None)
            .err()
            .unwrap_or_else(|| panic!("{} must be rejected", source))
            .dyn_into()
            .expect("errors are Error objects");
        assert_eq!(String::from(err.name()), "DartWasmError", "{}", source);
        assert_eq!(code(err.clone()), "InvalidInput", "{}", source);
        let text = String::from(err.message());
        assert!(text.starts_with(message), "{}: {}", source, text);
    }
    // Still usable.
    let empty = js("({ encKeys: [], mediators: [] })");
    assert!(AssetState::new(JsValue::from(1), empty, None).is_ok());
}

/// `parse_list` reads a caller's array through `Reflect`: a throwing `length` or element trap and
/// a revoked `Proxy` are its `InvalidInput`, never an exception through the wasm frames.
#[wasm_bindgen_test]
fn parse_list_catches_a_throwing_or_revoked_proxy() {
    let strings = |v: &JsValue| parse_list(v, "roles", "strings", |r| parse_string(r, "role"));
    assert_eq!(
        strings(&js("['a', 'b']")).unwrap(),
        vec![String::from("a"), String::from("b")]
    );
    for (expr, what) in [
        (
            "new Proxy([], { get(t, k) { if (k === 'length') throw new Error('boom'); return Reflect.get(t, k); } })",
            "a throwing length",
        ),
        (
            "new Proxy(['Auditor'], { get(t, k) { if (k === '0') throw new Error('boom'); return Reflect.get(t, k); } })",
            "a throwing element",
        ),
        (
            "(() => { const r = Proxy.revocable([], {}); r.revoke(); return r.proxy; })()",
            "a revoked Proxy",
        ),
        ("({ length: 1, 0: 'Auditor' })", "an array-like object"),
    ] {
        let e = strings(&js(expr)).unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidInput, "{}", what);
        assert_eq!(
            e.message, "Invalid roles: expected an array of strings",
            "{}",
            what
        );
    }
    // A hole is `undefined`, which the element parser sees and refuses.
    let e = strings(&js("['a', , 'b']")).unwrap_err();
    assert_eq!(e.code, ErrorCode::InvalidInput);
    assert!(e.message.starts_with("Invalid role"), "{}", e.message);
    // An empty array-like object isn't an array.
    assert_eq!(
        strings(&js("({ length: 0 })")).unwrap_err().message,
        "Invalid roles: expected an array of strings"
    );
}

/// An array argument longer than 65,536 elements is `InvalidInput`, refused before any element
/// is read, so a sparse `new Array(2 ** 32 - 1)` or a `Proxy` with a huge `length` costs nothing.
#[wasm_bindgen_test]
fn parse_list_refuses_more_than_65536_elements() {
    let read = std::cell::Cell::new(0);
    let count = |_: &JsValue| {
        read.set(read.get() + 1);
        Ok(())
    };
    for (expr, n) in [
        ("new Array(65537)", 65_537u64),
        ("new Array(2 ** 32 - 1)", 4_294_967_295),
    ] {
        let e = parse_list(&js(expr), "mediators", "AccountPublicKeys", count).unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidInput, "{}", expr);
        assert_eq!(
            e.message,
            format!(
                "Invalid mediators: expected at most 65536 elements, not {}",
                n
            ),
            "{}",
            expr
        );
    }
    assert_eq!(read.get(), 0, "no element was read");
    // The bound itself is accepted.
    let all = parse_list(
        &js("new Array(65536).fill(0)"),
        "mediators",
        "numbers",
        count,
    )
    .unwrap();
    assert_eq!(all.len(), 65_536);
}

/// Elements are read and parsed one at a time, and the first one that fails stops the read: the
/// elements after it are never read.
#[wasm_bindgen_test]
fn parse_list_stops_at_the_first_bad_element() {
    let numbers = |v: &JsValue| {
        v.as_f64()
            .ok_or_else(|| WasmError::invalid_input("not a number"))
    };
    let list = js(
        "(() => { const a = [1, 'x']; globalThis.__readThird = false; \
         Object.defineProperty(a, 2, { get() { globalThis.__readThird = true; return 3; } }); \
         return a; })()",
    );
    let e = parse_list(&list, "values", "numbers", numbers).unwrap_err();
    assert_eq!(e.message, "not a number");
    assert_eq!(
        js("globalThis.__readThird"),
        JsValue::FALSE,
        "the element after the bad one is not read"
    );
}

/// A list field of an options or keys object has the same bound.
#[wasm_bindgen_test]
fn object_list_fields_refuse_more_than_65536_elements() {
    let keys_object = js("({ encKeys: new Array(65537), mediators: [] })");
    let e = AssetState::new(JsValue::from(7), keys_object, None).unwrap_err();
    let (code, message) = (code(&e), dart_error(e).1);
    assert_eq!(code, "InvalidInput");
    assert!(
        message.contains("Invalid encKeys: expected at most 65536 elements, not 65537"),
        "{}",
        message
    );
}
