#!/usr/bin/env node
// Smoke test of the built Node.js package (`pkg-node`, from `./build.sh` or
// `wasm-pack build --release --target nodejs --out-dir pkg-node --scope polymesh`), or of the
// package directory in `DART_WASM_PKG` (scripts/smoke-package.mjs sets it to the installed
// `@polymesh/dart-wasm`): it loads, and a few calls through the main paths work.
//
// - `version()` is the crate version in Cargo.toml, read when this runs (not a literal), and so is
//   the version in the package's package.json;
// - `generateMnemonic()` gives 24 words, and `MasterSeed.fromMnemonic` takes them;
// - a `registerAccountAssetProof` proof round-trips through `toHex`/`fromHex`;
// - a bad mnemonic throws an `Error` with `name` `"DartWasmError"` and `code` `"InvalidInput"`
//   (src/error.rs).
//
// Run with `node scripts/smoke.mjs`, or `DART_WASM_PKG=path/to/package node scripts/smoke.mjs`.
// The package is loaded with `require(<directory>)`, through its package.json `main`.

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const require = createRequire(import.meta.url);
const pkgDir = path.resolve(process.env.DART_WASM_PKG ?? fileURLToPath(new URL('../pkg-node', import.meta.url)));
const dart = require(pkgDir);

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
const pkg = JSON.parse(readFileSync(path.join(pkgDir, 'package.json'), 'utf8'));
assert.equal(pkg.version, expected, `${pkgDir}/package.json has the Cargo.toml version`);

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
assert.equal(thrown.code, 'InvalidInput', 'a bad mnemonic is InvalidInput');

console.log(`smoke test passed: ${pkg.name}@${dart.version()}`);
