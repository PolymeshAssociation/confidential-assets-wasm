#!/usr/bin/env node
// Tests for check-binding-coverage.mjs, against the corpus in check-binding-coverage.fixtures/.
//
//   node scripts/check-binding-coverage.test.mjs     (or: npm run test:scripts)
//
// Uses node:test; it exits non-zero if any test fails. No npm dependencies.

import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

import { allowListIds, check, stripJs, stripRust, testItems } from './check-binding-coverage.mjs';

const here = path.dirname(fileURLToPath(import.meta.url));
const script = path.join(here, 'check-binding-coverage.mjs');
const fixtures = path.join(here, 'check-binding-coverage.fixtures');
const dts = readFileSync(path.join(fixtures, 'api.d.ts'), 'utf8');
const allow = JSON.parse(readFileSync(path.join(fixtures, 'allow.json'), 'utf8'));

const run = (...allowFiles) =>
  spawnSync(
    process.execPath,
    [script, '--root', fixtures, ...allowFiles.flatMap((f) => ['--allow', f]), 'api.d.ts'],
    { encoding: 'utf8' },
  );

/** The fixture allow-list as a `{ binding: reason }` object. */
const withReasons = (ids) => Object.fromEntries(ids.map((id) => [id, 'needs a live node']));

test('covers exactly the bindings a wasm test or script calls', () => {
  const { covered } = check({ dts, root: fixtures, allow });
  assert.deepEqual([...covered].sort(), [
    'Gadget.render', // scripts/demo.mjs
    'Gadget.reset', // the wasm test module of src/lib.rs
    'Widget.commitPendingState', // tests/wasm_widget.rs, which names Widget
    'Widget.rotate', // tests/wasm_receivers.rs and scripts/demo.mjs, on a Widget
    'makeWidget()', // tests/wasm_widget.rs, as make_widget
    'ping()', // scripts/demo.mjs, as dart.ping
  ]);
});

test('a name used only in comments or strings is not covered', () => {
  const { untested } = check({ dts, root: fixtures, allow: [] });
  assert.ok(untested.includes('Widget.toBytes'));
  assert.ok(untested.includes('Widget.fromBytes'));
  assert.ok(untested.includes('helperOnlyInComment()'));
});

test('a name used only in a non-wasm #[cfg(test)] module or test file is not covered', () => {
  const { untested } = check({ dts, root: fixtures, allow: [] });
  assert.ok(untested.includes('Widget.leafIndex'));
});

test('a method is covered only where its class is named', () => {
  const { untested } = check({ dts, root: fixtures, allow: [] });
  assert.ok(untested.includes('Gadget.commitPendingState'));
});

test('a method called on a receiver of another class is not covered', () => {
  const { untested } = check({ dts, root: fixtures, allow: [] });
  assert.ok(untested.includes('Gadget.commitPendingState')); // Rust: `w: Widget`
  assert.ok(untested.includes('Gadget.rotate')); // Rust `make_widget().rotate()`, JS `new dart.Widget()`
});

test('a method is covered only when called, not when only read', () => {
  const { untested } = check({ dts, root: fixtures, allow: [] });
  assert.ok(untested.includes('Widget.flip'));
});

test('a function definition is not a call', () => {
  const { untested } = check({ dts, root: fixtures, allow: [] });
  assert.ok(untested.includes('tick()'));
});

test('a member is covered only when accessed, not by a variable of the same name', () => {
  const { untested } = check({ dts, root: fixtures, allow: [] });
  assert.ok(untested.includes('Gadget.sender'));
});

test('a free function is covered only by a call, not a loop variable or an object key', () => {
  const { untested, covered } = check({ dts, root: fixtures, allow: [] });
  assert.ok(untested.includes('version()'));
  assert.ok(covered.has('ping()'));
});

test('a name after a Rust `..` range or a JS `...` spread is not a member access', () => {
  const { untested } = check({ dts, root: fixtures, allow: [] });
  assert.ok(untested.includes('Widget.end'));
});

test('#[cfg(test)] mod x; has no body', () => {
  const src = readFileSync(path.join(fixtures, 'src/lib.rs'), 'utf8');
  const items = testItems(stripRust(src));
  assert.equal(items.length, 1);
  assert.match(items[0], /mod tests/);
  assert.doesNotMatch(items[0], /spin/);
  const { untested } = check({ dts, root: fixtures, allow: [] });
  assert.ok(untested.includes('Widget.spin'));
});

test('the exact allow-list passes', () => {
  const r = run('allow.json');
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /18 exported bindings, 6 tested, 12 allow-listed/);
});

test('stale allow-list entries fail', () => {
  const r = run('allow-stale.json');
  assert.equal(r.status, 1);
  assert.match(r.stderr, /Remove these from the allow-list[^\n]*\n {2}Nope\.gone\n {2}Widget\.commitPendingState\n/);
});

test('an untested binding missing from the allow-list fails', () => {
  const { problems } = check({ dts, root: fixtures, allow: allow.filter((id) => id !== 'Widget.spin') });
  assert.deepEqual(problems, ['1 exported binding(s) appear in no wasm test:', '  Widget.spin']);
});

test('an unsorted allow-list fails', () => {
  const { problems } = check({ dts, root: fixtures, allow: [...allow].reverse() });
  assert.ok(problems.includes('The allow-list must be a sorted array without duplicates.'));
});

test('an allow-list object with a reason per binding passes', () => {
  const { problems } = check({ dts, root: fixtures, allow: withReasons(allow) });
  assert.deepEqual(problems, []);
});

test('an allow-list object entry without a reason fails', () => {
  const json = { ...withReasons(allow), 'Widget.spin': '', 'version()': null };
  const { problems } = check({ dts, root: fixtures, allow: json });
  assert.deepEqual(problems, [
    'The allow-list must give each binding a reason (a non-empty string); these have none:',
    '  Widget.spin',
    '  version()',
  ]);
});

test('an allow-list object with unsorted keys fails', () => {
  const json = withReasons([...allow].reverse());
  assert.deepEqual(allowListIds(json).problems, ['The allow-list must have sorted keys.']);
});

test('several allow-lists: their union, each binding in one', () => {
  const r = run('allow-split-array.json', 'allow-split-reasons.json');
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /18 exported bindings, 6 tested, 12 allow-listed/);

  const both = run('allow.json', 'allow-split-reasons.json');
  assert.equal(both.status, 1);
  assert.match(both.stderr, /These are in more than one allow-list:\n {2}Widget\.spin\n/);

  const missing = run('allow-split-array.json');
  assert.equal(missing.status, 1);
  assert.match(missing.stderr, /appear in no wasm test:\n {2}Widget\.spin\n/);
});

test('stripRust blanks comments and literals, keeps lifetimes and line structure', () => {
  const src = "a // b\n/* c /* d */ e */ f \"g\\\"h\" r#\"i\"j\"# 'k' '\\n' &'l m";
  const out = stripRust(src);
  assert.equal(out.length, src.length);
  assert.deepEqual(out.match(/\w+/g), ['a', 'f', 'l', 'm']);
  assert.equal(out.split('\n').length, 2);
});

test('stripJs blanks comments and literals, keeps template expressions', () => {
  const src = "a // b\n/* c */ 'd' \"e\" `f ${g + `h ${i}`} j` k = /l\\/m[/]/g; n / o / p";
  assert.deepEqual(stripJs(src).match(/\w+/g), ['a', 'g', 'i', 'k', 'n', 'o', 'p']);
});
