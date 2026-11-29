//! The `polymesh-client` bindings that throw before any network I/O.
//!
//! Every other client binding needs a connected `PolymeshClient`, so a live node: they are in
//! scripts/binding-coverage-allow-client.json, each with its reason.
//!
//! Run with `npm run test:wasm:client`.
#![cfg(feature = "polymesh-client")]

use polymesh_dart_wasm::*;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_test::*;

/// The `code` and `message` of a thrown `DartWasmError`, after checking its `name`.
fn code_and_message(err: JsValue) -> (String, String) {
    let err: js_sys::Error = err.dyn_into().expect("errors are Error objects");
    assert_eq!(String::from(err.name()), "DartWasmError");
    let code = js_sys::Reflect::get(&err, &JsValue::from_str("code"))
        .unwrap()
        .as_string()
        .expect("code is a string");
    (code, String::from(err.message()))
}

#[wasm_bindgen_test]
async fn connect_rejects_a_url_that_is_not_a_string() {
    let not_strings = [
        JsValue::from(42),
        JsValue::UNDEFINED,
        JsValue::NULL,
        JsValue::from(true),
        js_sys::Object::new().into(),
        js_sys::Array::of1(&JsValue::from_str("ws://localhost:9944")).into(),
    ];
    for url in not_strings {
        let err = match PolymeshClient::connect(url.clone()).await {
            Ok(_) => panic!("connect({:?}) must throw", url),
            Err(err) => err,
        };
        assert_eq!(
            code_and_message(err),
            (
                "InvalidInput".to_string(),
                "Invalid url: expected a string".to_string()
            ),
            "connect({:?})",
            url
        );
    }
}

/// The client's integer arguments are read before any RPC, with the strict parsers: `assetId`
/// (`getAssetState`) and `blockNumber` (the leaf, inner node and tree root getters) with
/// `parse_u32`, the optional `blockNumber` (`getLeafPathAndRoot`, the tree heights) with
/// `parse_optional_u32`, and `decimals` (`createAsset`) with `parse_u8`. The bindings themselves
/// need a connected `PolymeshClient`, so this checks what each one throws first, by name.
#[wasm_bindgen_test]
fn integer_params_are_strict_before_any_rpc() {
    use polymesh_dart_wasm::convert::{parse_optional_u32, parse_u32, parse_u8};

    let js = |expr: &str| js_sys::eval(expr).unwrap();
    let bad = [
        ("\"1\"", "\"1\""),
        ("-1", "-1"),
        ("1.5", "1.5"),
        ("2**32", "4294967296"),
        ("NaN", "NaN"),
        ("1n", "a bigint"),
        ("true", "true"),
        ("({ toNumber: () => 1 })", "an object"),
    ];
    for (expr, shown) in bad {
        let expected = |name: &str, max: &str| {
            format!(
                "Invalid {}: expected an integer from 0 to {}, not {}",
                name, max, shown
            )
        };
        for (name, result) in [
            ("assetId", parse_u32(&js(expr), "assetId").map(drop)),
            ("blockNumber", parse_u32(&js(expr), "blockNumber").map(drop)),
            (
                "blockNumber",
                parse_optional_u32(Some(js(expr)), "blockNumber").map(drop),
            ),
        ] {
            let err = result.unwrap_err();
            assert_eq!(err.code, ErrorCode::InvalidInput, "{} = {}", name, expr);
            assert_eq!(
                err.message,
                expected(name, "2^32 - 1"),
                "{} = {}",
                name,
                expr
            );
        }
        let err = parse_u8(&js(expr), "decimals").unwrap_err();
        assert_eq!(err.code, ErrorCode::InvalidInput, "decimals = {}", expr);
        // `2**32` is also above 255, so its message is the u8 one.
        assert_eq!(
            err.message,
            expected("decimals", "255"),
            "decimals = {}",
            expr
        );
    }

    // A required one rejects `null` and `undefined`, which v0.1's glue read as 0.
    for (expr, shown) in [("null", "null"), ("undefined", "undefined")] {
        let err = parse_u32(&js(expr), "blockNumber").unwrap_err();
        assert_eq!(
            err.message,
            format!(
                "Invalid blockNumber: expected an integer from 0 to 2^32 - 1, not {}",
                shown
            )
        );
        let err = parse_u8(&js(expr), "decimals").unwrap_err();
        assert_eq!(
            err.message,
            format!(
                "Invalid decimals: expected an integer from 0 to 255, not {}",
                shown
            )
        );
    }
    // `decimals` is a u8: 256 is rejected, where v0.1's glue kept the low 8 bits (0).
    let err = parse_u8(&js("256"), "decimals").unwrap_err();
    assert_eq!(
        err.message,
        "Invalid decimals: expected an integer from 0 to 255, not 256"
    );

    // In range, each is read as is; an omitted or `null` optional block number is `None` (the
    // tree's last update for `getLeafPathAndRoot`, the best block for the tree heights).
    assert_eq!(parse_u32(&js("2**32 - 1"), "assetId"), Ok(u32::MAX));
    assert_eq!(parse_u32(&js("12345"), "blockNumber"), Ok(12345));
    assert_eq!(parse_u8(&js("255"), "decimals"), Ok(255));
    assert_eq!(parse_u8(&js("0"), "decimals"), Ok(0));
    assert_eq!(
        parse_optional_u32(Some(js("2**32 - 1")), "blockNumber"),
        Ok(Some(u32::MAX))
    );
    assert_eq!(
        parse_optional_u32(Some(js("-0")), "blockNumber"),
        Ok(Some(0))
    );
    for absent in [None, Some(JsValue::NULL), Some(JsValue::UNDEFINED)] {
        assert_eq!(parse_optional_u32(absent, "blockNumber"), Ok(None));
    }
}

/// The client's five `leafIndex` arguments (`getAccountLeaf`, `getAssetLeaf` and the three curve
/// trees' `getLeafPathAndRoot`) are read first, before any RPC, with `parse_u64`: only a `bigint`
/// from 0 to 2^64 - 1. wasm-bindgen's `u64` glue wrapped `-1n` to 2^64 - 1 and `2n ** 64n` to 0,
/// and read `"7"` as 7. The bindings need a connected `PolymeshClient`, so this checks what each
/// one throws first, by name.
#[wasm_bindgen_test]
fn leaf_index_params_are_strict_before_any_rpc() {
    use polymesh_dart_wasm::convert::parse_u64;

    let js = |expr: &str| js_sys::eval(expr).unwrap();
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
        let err = parse_u64(&js(expr), "leafIndex").unwrap_err();
        assert_eq!(err.code, ErrorCode::InvalidInput, "leafIndex = {}", expr);
        assert_eq!(
            err.message,
            format!(
                "Invalid leafIndex: expected a bigint from 0 to 2^64 - 1, not {}",
                shown
            ),
            "leafIndex = {}",
            expr
        );
    }
    assert_eq!(parse_u64(&js("0n"), "leafIndex"), Ok(0));
    assert_eq!(parse_u64(&js("2n ** 64n - 1n"), "leafIndex"), Ok(u64::MAX));
}

/// The `finalize` setters of `PolymeshClient` and `PolymeshSigner` read their value with
/// `parse_bool` before storing it: only a `boolean`. wasm-bindgen's `bool` glue used truthiness,
/// so `"false"` or a Polkadot.js `bool` Codec turned finalization on. The setters need a
/// connected client, so this checks what each one throws, by name.
#[wasm_bindgen_test]
fn finalize_flag_is_strict() {
    use polymesh_dart_wasm::convert::parse_bool;

    let js = |expr: &str| js_sys::eval(expr).unwrap();
    for (expr, shown) in [
        ("\"false\"", "\"false\""),
        ("0", "0"),
        ("1", "1"),
        ("null", "null"),
        ("undefined", "undefined"),
        ("({ isTrue: false })", "an object"),
    ] {
        let err = parse_bool(&js(expr), "finalize").unwrap_err();
        assert_eq!(err.code, ErrorCode::InvalidInput, "finalize = {}", expr);
        assert_eq!(
            err.message,
            format!("Invalid finalize: expected a boolean, not {}", shown),
            "finalize = {}",
            expr
        );
    }
    assert_eq!(parse_bool(&JsValue::TRUE, "finalize"), Ok(true));
    assert_eq!(parse_bool(&JsValue::FALSE, "finalize"), Ok(false));
}

/// The `roles` argument of `addConfidentialRoleClaims` and `onboardConfidentialRoles`, read with
/// `signer::parse_role_claim_scopes` before any RPC. It goes through the Proxy-safe `parse_list`,
/// so a revoked `Proxy` or a throwing trap is `InvalidInput`, not an exception through the wasm
/// frames that would leave the signer's borrow held.
#[wasm_bindgen_test]
fn roles_are_read_proxy_safely_before_any_rpc() {
    use polymesh_dart_wasm::signer::parse_role_claim_scopes;

    let js = |expr: &str| js_sys::eval(expr).unwrap();
    assert_eq!(
        parse_role_claim_scopes(&js(r#"["AssetCreator", "Mediator"]"#)),
        Ok(vec![
            b"DART:AssetCreator".to_vec(),
            b"DART:Mediator".to_vec()
        ])
    );
    let not_array = "Invalid roles: expected an array of strings";
    for (expr, message) in [
        (
            "(() => { const r = Proxy.revocable([], {}); r.revoke(); return r.proxy; })()",
            not_array,
        ),
        (
            "new Proxy([], { get(t, k) { if (k === 'length') throw new Error('boom'); return Reflect.get(t, k); } })",
            not_array,
        ),
        (
            "new Proxy(['Auditor'], { get(t, k) { if (k === '0') throw new Error('boom'); return Reflect.get(t, k); } })",
            not_array,
        ),
        (r#""AssetCreator""#, not_array),
        ("({ length: 1, 0: 'Auditor' })", not_array),
        ("undefined", not_array),
        (r#"["AssetCreator", 5]"#, "Invalid role: expected a string"),
        ("[]", "No confidential roles given"),
        (r#"["Issuer"]"#, "Unknown confidential role: Issuer"),
    ] {
        let e = parse_role_claim_scopes(&js(expr)).unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidInput, "{}", expr);
        assert_eq!(e.message, message, "{}", expr);
    }
}
