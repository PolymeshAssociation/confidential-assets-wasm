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
