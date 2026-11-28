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
