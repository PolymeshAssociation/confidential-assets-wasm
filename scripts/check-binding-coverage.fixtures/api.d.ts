/* tslint:disable */
/* eslint-disable */
/**
 * A widget.
 */
export class Widget {
    free(): void;
    [Symbol.dispose](): void;
    constructor(id: number);
    /**
     * Covered: tests/wasm_widget.rs names `Widget` and calls `commit_pending_state`.
     */
    commitPendingState(): void;
    /**
     * Not covered: only src/native.rs, a `#[cfg(test)]` module without `wasm_bindgen_test`.
     */
    readonly leafIndex: number;
    /**
     * Not covered: only in comments.
     */
    toBytes(): Uint8Array;
    /**
     * Not covered: only in string literals.
     */
    static fromBytes(bytes: Uint8Array): Widget;
    /**
     * Not covered: only in the non-test code after `#[cfg(test)] mod helpers;` in src/lib.rs.
     */
    spin(): void;
    /**
     * Not covered: only after a Rust `..` range in tests/wasm_widget.rs and a JS `...` spread in
     * scripts/demo.mjs.
     */
    readonly end: number;
    /**
     * Covered: tests/wasm_receivers.rs calls `make_widget().rotate()` (`makeWidget` returns a
     * `Widget`), and scripts/demo.mjs calls `w.rotate()` on a `new dart.Widget()`.
     */
    rotate(): void;
    /**
     * Not covered: scripts/demo.mjs only reads `w.flip`, without calling it.
     */
    flip(): void;
}
export class Gadget {
    free(): void;
    /**
     * Not covered: tests/wasm_widget.rs calls `commit_pending_state` but never names `Gadget`, and
     * tests/wasm_receivers.rs names `Gadget` but calls it on a `Widget`.
     */
    commitPendingState(): void;
    /**
     * Covered: scripts/demo.mjs names `Gadget` and calls `render()`.
     */
    render(): void;
    /**
     * Covered: the wasm test module of src/lib.rs.
     */
    reset(): void;
    /**
     * Not covered: `sender` is only a local variable name, never accessed as `.sender`.
     */
    readonly sender: string;
    /**
     * Not covered: tests/wasm_receivers.rs and scripts/demo.mjs name `Gadget`, but call `rotate`
     * only on a `Widget`.
     */
    rotate(): void;
}
/**
 * Covered: tests/wasm_widget.rs calls `make_widget()`.
 */
export function makeWidget(): Widget;
/**
 * Not covered: only in a comment and strings of scripts/demo.mjs.
 */
export function helperOnlyInComment(): void;
/**
 * Not covered: only a loop variable in tests/wasm_widget.rs and an object key in
 * scripts/demo.mjs, never called.
 */
export function version(): string;
/**
 * Covered: scripts/demo.mjs reads `dart.ping` (JS member access counts for a free function).
 */
export function ping(): void;
/**
 * Not covered: tests/wasm_receivers.rs only defines a `fn tick()`, and never calls it.
 */
export function tick(): void;
