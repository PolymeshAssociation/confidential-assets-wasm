use fixture::*;
use wasm_bindgen_test::*;

fn tick() {}

#[wasm_bindgen_test]
fn receivers_have_types() {
    let g: Gadget = Gadget::new();
    // `w` is a `Widget`, which `makeWidget` returns: neither call reaches a `Gadget`.
    let w = make_widget();
    w.commit_pending_state();
    make_widget().rotate();
    let _ = g;
}

#[wasm_bindgen_test]
fn same_name_in_another_fn() {
    // Variables are typed per `fn`: this `w` doesn't make the one above a `Gadget` too.
    let w: Gadget = Gadget::new();
    let _ = w;
}
