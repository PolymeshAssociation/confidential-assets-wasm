//! Reading the errors the bindings throw, shared by the test files.
//!
//! Each test file includes this module and uses only some of it.
#![allow(dead_code)]

use wasm_bindgen::{JsCast, JsValue};

/// The thrown value as an `Error`, after checking that it is a `DartWasmError`.
pub fn thrown(err: impl Into<JsValue>) -> js_sys::Error {
    let err: js_sys::Error = err.into().dyn_into().expect("errors are Error objects");
    assert_eq!(String::from(err.name()), "DartWasmError");
    err
}

/// The `code` and `message` of a thrown `DartWasmError`.
pub fn dart_error(err: impl Into<JsValue>) -> (String, String) {
    let err = thrown(err);
    let code = js_sys::Reflect::get(&err, &JsValue::from_str("code"))
        .unwrap()
        .as_string()
        .expect("code is a string");
    (code, String::from(err.message()))
}

/// The `code` of a thrown `DartWasmError`.
pub fn code(err: impl Into<JsValue>) -> String {
    dart_error(err).0
}
