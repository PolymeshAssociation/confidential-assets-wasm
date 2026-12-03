#!/usr/bin/env node
// Smoke test of the packed npm package: installs the tarball into a new project in a temporary
// directory and loads it the ways a user does.
//
// Usage, from anywhere, after `npm run package` (or `./build.sh --locked && npm run assemble`):
//
//   npm pack ./dist                      # prints polymesh-dart-wasm-<version>.tgz
//   node scripts/smoke-package.mjs polymesh-dart-wasm-<version>.tgz
//
// It checks that:
//   - the installed package is `@polymesh/dart-wasm` at Cargo.toml's `[package]` version, holds
//     exactly the files listed in EXPECTED_FILES below, and every path in its `exports` exists;
//   - every relative link in a shipped Markdown file points to a file the package holds (links to
//     repository-only files, such as examples/ or DEVELOPMENT.md, must be absolute GitHub URLs);
//   - `require('@polymesh/dart-wasm')` resolves to the Node.js build and works, and exports no
//     polymesh-client API (`PolymeshClient`, `PolymeshSigner`);
//   - `import` of `@polymesh/dart-wasm` resolves to the same Node.js build, and gives the same
//     module instance as `require`;
//   - `@polymesh/dart-wasm/web` works after `initSync` with the bytes of the exported
//     `@polymesh/dart-wasm/web/polymesh_dart_wasm_bg.wasm`;
//   - the bundler entry: `exports['.']`, resolved with a bundler's conditions (`import`, `module`,
//     `browser`, `default`; no `node`), is the bundler build, and that build loads and works in
//     Node.js through Node's own WebAssembly ES module integration (`--experimental-wasm-modules`;
//     Node 24 has it on by default). That is the `import * as wasm from './…_bg.wasm'` a bundler
//     implements, so no shim is needed. It doesn't run a bundler;
//   - `scripts/smoke.mjs` (version, mnemonic, a proof round-trip, an error code) passes against
//     the installed package, through `DART_WASM_PKG`.
//
// Each load runs in its own `node` process whose working directory is the temporary project, so
// the package resolves from its node_modules as it would for a user. The directory is removed
// afterwards. The install is offline in practice: the package has no dependencies.

import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const NAME = '@polymesh/dart-wasm';
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');

// What `npm pack ./dist` must contain (see scripts/assemble-package.mjs), and nothing else.
// A file not listed here (for example a `snippets/` directory, if wasm-bindgen starts writing one)
// fails the check on purpose, until it is reviewed and added.
const EXPECTED_FILES = [
    'LICENSE',
    'MIGRATION.md',
    'QUICKSTART.md',
    'README.md',
    'bundler/package.json',
    'bundler/polymesh_dart_wasm.d.ts',
    'bundler/polymesh_dart_wasm.js',
    'bundler/polymesh_dart_wasm_bg.js',
    'bundler/polymesh_dart_wasm_bg.wasm',
    'docs/BROWSER.md',
    'docs/KEY_FILE_FORMAT.md',
    'docs/RECOVERY.md',
    'node/package.json',
    'node/polymesh_dart_wasm.d.ts',
    'node/polymesh_dart_wasm.js',
    'node/polymesh_dart_wasm_bg.wasm',
    'package.json',
    'schemas/dart-key-file-v1.schema.json',
    'web/package.json',
    'web/polymesh_dart_wasm.d.ts',
    'web/polymesh_dart_wasm.js',
    'web/polymesh_dart_wasm_bg.wasm',
];

const BUNDLER_CONDITIONS = new Set(['import', 'module', 'browser', 'default']);

/** The `version` of Cargo.toml's `[package]` table. */
function crateVersion() {
    const toml = fs.readFileSync(path.join(root, 'Cargo.toml'), 'utf8');
    const table = toml.split(/^\[/m).find((t) => t.startsWith('package]'));
    const m = table?.match(/^version\s*=\s*"([^"]+)"/m);
    assert.ok(m, 'Cargo.toml has a [package] version');
    return m[1];
}

/** Every file under `dir`, as sorted `/`-separated paths relative to it. */
function listFiles(dir) {
    return fs
        .readdirSync(dir, { recursive: true, withFileTypes: true })
        .filter((e) => e.isFile())
        .map((e) => path.relative(dir, path.join(e.parentPath, e.name)).split(path.sep).join('/'))
        .sort();
}

/**
 * The relative link targets in a Markdown file, without their `#anchor`: every `](target)` outside
 * fenced code blocks whose target has no URL scheme and isn't an anchor alone.
 */
function relativeLinks(markdown) {
    const prose = markdown.replace(/^```[^]*?^```/gm, '');
    return [...prose.matchAll(/\]\(([^)\s]+)\)/g)]
        .map((m) => m[1])
        .filter((t) => !/^[a-z][a-z0-9+.-]*:/i.test(t) && !t.startsWith('#'))
        .map((t) => t.split('#')[0]);
}

/** Every target path in an `exports` value (conditions included). */
function exportTargets(value) {
    if (typeof value === 'string') return [value];
    return Object.values(value).flatMap(exportTargets);
}

/**
 * Resolves a conditional `exports` value as Node.js and bundlers do: the first key, in object
 * order, that is one of `conditions`.
 */
function resolveConditions(value, conditions) {
    if (typeof value === 'string') return value;
    for (const [key, target] of Object.entries(value)) {
        if (!conditions.has(key)) continue;
        const resolved = resolveConditions(target, conditions);
        if (resolved !== undefined) return resolved;
    }
    return undefined;
}

// The checks each `node` process runs, in the temporary project. SMOKE_VERSION is the expected
// version and SMOKE_PKG the installed package's directory.
const CHECKS = {
    'require.cjs': `
const assert = require('node:assert/strict');
const path = require('node:path');
const dart = require('${NAME}');
assert.equal(require.resolve('${NAME}'), path.join(process.env.SMOKE_PKG, 'node', 'polymesh_dart_wasm.js'));
assert.equal(dart.version(), process.env.SMOKE_VERSION);
assert.equal(dart.generateMnemonic().split(' ').length, 24);
assert.equal(dart.PolymeshClient, undefined, 'no polymesh-client API');
assert.equal(dart.PolymeshSigner, undefined, 'no polymesh-client API');
console.log('require: node build');
`,
    'import.mjs': `
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import dart, { MasterSeed, generateMnemonic, version } from '${NAME}';
assert.equal(fileURLToPath(import.meta.resolve('${NAME}')), path.join(process.env.SMOKE_PKG, 'node', 'polymesh_dart_wasm.js'));
assert.equal(version(), process.env.SMOKE_VERSION);
assert.equal(dart, createRequire(import.meta.url)('${NAME}'), 'import and require share one instance');
MasterSeed.fromMnemonic(generateMnemonic()).clear();
console.log('import: node build');
`,
    'web.mjs': `
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { initSync, generateMnemonic, version } from '${NAME}/web';
assert.equal(fileURLToPath(import.meta.resolve('${NAME}/web')), path.join(process.env.SMOKE_PKG, 'web', 'polymesh_dart_wasm.js'));
const wasm = fileURLToPath(import.meta.resolve('${NAME}/web/polymesh_dart_wasm_bg.wasm'));
initSync({ module: readFileSync(wasm) });
assert.equal(version(), process.env.SMOKE_VERSION);
assert.equal(generateMnemonic().split(' ').length, 24);
console.log('web: initSync with the exported .wasm');
`,
    'bundler.mjs': `
import assert from 'node:assert/strict';
import { pathToFileURL } from 'node:url';
const dart = await import(pathToFileURL(process.env.SMOKE_BUNDLER_ENTRY).href);
assert.equal(dart.version(), process.env.SMOKE_VERSION);
const seed = dart.MasterSeed.fromMnemonic(dart.generateMnemonic());
seed.deriveAccountKeys(0).clear();
seed.clear();
console.log('bundler: loads through Node.js WebAssembly ES module integration');
`,
};

const tarballArg = process.argv[2];
if (!tarballArg || process.argv.length > 3) {
    console.error('usage: node scripts/smoke-package.mjs path/to/polymesh-dart-wasm-<version>.tgz');
    process.exit(2);
}
const tarball = path.resolve(tarballArg);
assert.ok(fs.existsSync(tarball), `${tarball} exists`);

const version = crateVersion();
const project = fs.mkdtempSync(path.join(os.tmpdir(), 'dart-wasm-smoke-'));
try {
    fs.writeFileSync(
        path.join(project, 'package.json'),
        JSON.stringify({ name: 'dart-wasm-smoke', private: true, type: 'module' }, null, 2) + '\n',
    );
    execFileSync(
        'npm',
        ['install', '--no-audit', '--no-fund', '--no-package-lock', '--ignore-scripts', tarball],
        { cwd: project, stdio: ['ignore', 'ignore', 'inherit'] },
    );
    const pkgDir = path.join(project, 'node_modules', ...NAME.split('/'));
    const pkg = JSON.parse(fs.readFileSync(path.join(pkgDir, 'package.json'), 'utf8'));
    assert.equal(pkg.name, NAME);
    assert.equal(pkg.version, version, 'the package has the Cargo.toml version');
    assert.deepEqual(listFiles(pkgDir), EXPECTED_FILES, 'the package holds exactly the expected files');
    for (const target of exportTargets(pkg.exports)) {
        assert.ok(fs.existsSync(path.join(pkgDir, target)), `exports target ${target} exists`);
    }
    for (const md of EXPECTED_FILES.filter((f) => f.endsWith('.md'))) {
        const text = fs.readFileSync(path.join(pkgDir, md), 'utf8');
        for (const target of relativeLinks(text)) {
            const resolved = path.posix.normalize(path.posix.join(path.posix.dirname(md), target));
            assert.ok(EXPECTED_FILES.includes(resolved), `${md}: the link to ${target} points to a shipped file`);
        }
    }
    for (const dir of ['node', 'bundler', 'web']) {
        const dts = fs.readFileSync(path.join(pkgDir, dir, 'polymesh_dart_wasm.d.ts'), 'utf8');
        assert.doesNotMatch(dts, /^export class (PolymeshClient|PolymeshSigner)\b/m, `${dir}: no client API`);
    }

    const bundlerEntry = resolveConditions(pkg.exports['.'], BUNDLER_CONDITIONS);
    assert.equal(bundlerEntry, './bundler/polymesh_dart_wasm.js', "a bundler resolves '.' to the bundler build");
    const bundlerTypes = resolveConditions(pkg.exports['.'], new Set(['types', ...BUNDLER_CONDITIONS]));
    assert.equal(bundlerTypes, './bundler/polymesh_dart_wasm.d.ts', "TypeScript in a bundler resolves '.' to its .d.ts");

    const env = {
        ...process.env,
        SMOKE_VERSION: version,
        SMOKE_PKG: pkgDir,
        SMOKE_BUNDLER_ENTRY: path.join(pkgDir, bundlerEntry),
    };
    for (const [file, source] of Object.entries(CHECKS)) {
        fs.writeFileSync(path.join(project, file), source);
        const flags = file === 'bundler.mjs' ? ['--experimental-wasm-modules', '--disable-warning=ExperimentalWarning'] : [];
        execFileSync(process.execPath, [...flags, file], { cwd: project, env, stdio: 'inherit' });
    }

    execFileSync(process.execPath, [path.join(root, 'scripts', 'smoke.mjs')], {
        env: { ...process.env, DART_WASM_PKG: pkgDir },
        stdio: 'inherit',
    });
    console.log(`package smoke test passed: ${pkg.name}@${pkg.version} (${path.basename(tarball)})`);
} finally {
    fs.rmSync(project, { recursive: true, force: true });
}
