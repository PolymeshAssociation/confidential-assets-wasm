pub fn not_a_test() {}

#[cfg(test)]
mod tests {
    // A native test: it runs DART directly, not the bindings.
    #[test]
    fn leaf_index() {
        let w = Widget::new();
        assert_eq!(w.leaf_index, 0);
    }
}
