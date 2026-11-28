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
            1,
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
        .register_account_asset_proof(1, JsValue::from(32).unchecked_into(), JsValue::UNDEFINED)
        .err()
        .expect("a number DID must be rejected");
    assert_eq!(thrown_code(err), "InvalidInput");

    let public = keys.public_keys();
    let mediator = MasterSeed::from_mnemonic(String::from(ABANDON_ABOUT), None)
        .unwrap()
        .derive_account_keys(JsValue::from(1))
        .unwrap();
    let asset = AssetState::new(
        7,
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
    let asset = AssetState::new(7, keys_object.into(), None).unwrap();
    for bad in ["true", "[5]", "\"\"", "1.5"] {
        let err = LegBuilder::new(&public, &public, &asset, js(bad).unchecked_into())
            .err()
            .unwrap_or_else(|| panic!("amount {} must be rejected", bad));
        assert_eq!(thrown_code(err), "InvalidInput", "{}", bad);
    }
    assert!(LegBuilder::new(&public, &public, &asset, js("5n").unchecked_into()).is_ok());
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
        let asset = AssetState::new(7, object(field, &enc, &med), None)
            .unwrap_or_else(|e| panic!("{}: 0X keys rejected: {:?}", field, e));
        assert_eq!(asset.mediator_count(), 1, "{}", field);
    }
    let lower = AssetState::new(
        7,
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
        AssetState::new(7, object("encKeys", &enc, &med), None)
            .unwrap()
            .to_bytes()
    );

    let code = |enc: &str, med: &str| match AssetState::new(7, object("encKeys", enc, med), None) {
        Ok(_) => panic!("{} / {} must be rejected", enc, med),
        Err(e) => thrown_code(e),
    };
    assert_eq!(code("0Xzz", &med), "InvalidInput");
    assert_eq!(code(&enc, "0X123"), "InvalidInput");
    assert_eq!(code(&enc[..enc.len() - 2], &med), "DecodeFailed");
    assert_eq!(code(&enc, &med[..med.len() - 2]), "DecodeFailed");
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
