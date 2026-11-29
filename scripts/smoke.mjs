#!/usr/bin/env node
// Smoke test of the built Node.js package (`pkg-node`, from `./build.sh` or
// `wasm-pack build --release --target nodejs --out-dir pkg-node --scope polymesh`): it loads, and
// a few calls through the main paths work.
//
// - `version()` is the crate version in Cargo.toml, read when this runs (not a literal), and so is
//   the version in pkg-node/package.json;
// - `generateMnemonic()` gives 24 words, and `MasterSeed.fromMnemonic` takes them;
// - a `registerAccountAssetProof` proof round-trips through `toHex`/`fromHex`;
// - a bad input throws an `Error` with `name` `"DartWasmError"` and a `code`.
//
// Run with `node scripts/smoke.mjs`.

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);
const dart = require('../pkg-node/polymesh_dart_wasm.js');

/** The `version` of Cargo.toml's `[package]` table. */
function crateVersion() {
    const toml = readFileSync(new URL('../Cargo.toml', import.meta.url), 'utf8');
    const table = toml.split(/^\[/m).find((t) => t.startsWith('package]'));
    const m = table?.match(/^version\s*=\s*"([^"]+)"/m);
    assert.ok(m, 'Cargo.toml has a [package] version');
    return m[1];
}

const expected = crateVersion();
assert.equal(dart.version(), expected, 'version() is the Cargo.toml version');
const pkg = JSON.parse(readFileSync(new URL('../pkg-node/package.json', import.meta.url), 'utf8'));
assert.equal(pkg.version, expected, 'pkg-node/package.json has the Cargo.toml version');

const mnemonic = dart.generateMnemonic();
assert.equal(mnemonic.split(' ').length, 24, 'generateMnemonic() gives 24 words');
const seed = dart.MasterSeed.fromMnemonic(mnemonic);
const keys = seed.deriveAccountKeys(0);
seed.clear();

const did = '0x' + '07'.repeat(32);
const proof = keys.registerAccountAssetProof(1, did).getProof();
const hex = proof.toHex();
assert.match(hex, /^0x[0-9a-f]+$/);
assert.equal(dart.AccountAssetRegistrationProof.fromHex(hex).toHex(), hex, 'the proof round-trips');
keys.clear();

let thrown;
try {
    dart.MasterSeed.fromMnemonic('not a mnemonic');
} catch (e) {
    thrown = e;
}
assert.ok(thrown instanceof Error, 'a bad mnemonic throws an Error');
assert.equal(thrown.name, 'DartWasmError');
assert.equal(typeof thrown.code, 'string');

console.log(`smoke test passed: ${pkg.name}@${dart.version()}`);
