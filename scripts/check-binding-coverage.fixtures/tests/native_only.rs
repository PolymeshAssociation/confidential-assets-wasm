// No wasm_bindgen_test in this file, so it covers nothing.
#[test]
fn native() {
    let w = Widget::new();
    w.spin();
    w.leaf_index;
}
