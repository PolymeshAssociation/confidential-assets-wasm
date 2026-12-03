#[cfg(test)]
mod helpers;

// The item above has no body. Read up to the next column-0 `}`, it would make this non-test code
// part of the corpus.
#[cfg(feature = "hooks")]
use wasm_bindgen_test::console_log;

pub fn spin_all(w: &Widget) {
    w.spin();
}

#[cfg(test)]
mod tests {
    use wasm_bindgen_test::*;

    fn lifetime<'a>(g: &'a Gadget) -> &'a Gadget {
        g
    }

    #[wasm_bindgen_test]
    fn gadget_resets() {
        let sender = "alice";
        let brace = '{';
        lifetime(&Gadget::new()).reset();
        let _ = (sender, brace);
    }
}
