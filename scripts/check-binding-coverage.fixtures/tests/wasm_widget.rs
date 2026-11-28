use fixture::*;
use wasm_bindgen_test::*;

#[wasm_bindgen_test]
fn widget_commits() {
    let w: Widget = make_widget();
    w.commit_pending_state();
    // w.to_bytes() is only in this comment.
    /* Gadget is only named in this comment, /* nested */ so Gadget.commitPendingState stays
    uncovered; w.to_bytes() */
    let s = "Widget::from_bytes(w.to_bytes()) \" w.spin()";
    let r = r#"w.from_bytes("x")"#;
    let c = '"';
    let _ = (s, r, c);
}

#[wasm_bindgen_test]
fn ranges_and_loop_variables() {
    let w: Widget = make_widget();
    let bytes = [1u8, 2, 3];
    let end = 2;
    // `..end` and `..=end` are ranges, not accesses of `Widget.end`.
    let _ = (&bytes[..end], &bytes[1..=end], w);
    // A loop variable doesn't call `version()`.
    for version in [1, 2] {
        let _ = version;
    }
}
