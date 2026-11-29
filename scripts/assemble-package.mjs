#!/usr/bin/env node
// Assembles the three wasm-pack builds into the one npm package that is published, in dist/:
//
//   dist/
//     package.json   from the root package.json's metadata and Cargo.toml's version
//     node/          `--target nodejs`  (pkg-node/), CommonJS: what Node.js gets, by `require`
//                    and by `import`
//     bundler/       `--target bundler` (pkg/), ESM: what a bundler gets
//     web/           `--target web`     (pkg-web/), ESM: `@polymesh/dart-wasm/web`, for a browser
//                    with no bundler; its .wasm is exported too, for `initSync` and `init(url)`
//     README.md, LICENSE, MIGRATION.md, schemas/dart-key-file-v1.schema.json
//
// Usage, from anywhere, after `./build.sh --locked` (the release build; `npm run package` runs
// both):
//
//   node scripts/assemble-package.mjs
//
// It fails, and leaves no dist/, unless:
//   - each of pkg/, pkg-node/ and pkg-web/ has a build whose package.json version is Cargo.toml's
//     `[package]` version (so `version()` in the WASM and the npm version are the same);
//   - each is a default-features build: `./build_with_rust_client.sh` writes the same directories,
//     and the polymesh-client (or dev-helpers) API must never be published;
//   - the three `.wasm` binaries are byte-identical: the targets differ only in their JS glue.
//
// From each target it copies only the files that wasm-pack's own package.json lists in `files`
// (plus `snippets/`, if wasm-bindgen wrote one), and writes a package.json that keeps the target's
// module format. `npm pack ./dist` then makes the tarball; `scripts/smoke-package.mjs` tests it.

import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const dist = path.join(root, 'dist');
const MODULE = 'polymesh_dart_wasm';
const WASM = `${MODULE}_bg.wasm`;

const targets = [
    { dir: 'node', from: 'pkg-node' },
    { dir: 'bundler', from: 'pkg' },
    { dir: 'web', from: 'pkg-web' },
];

// Shipped at the package root, from the repository root.
// The integrator docs ship; docs/RELEASE_DESIGN.md (maintainers only) doesn't. List files, not
// directories: the copy loop copies one file per entry.
const EXTRA_FILES = [
    'README.md',
    'LICENSE',
    'MIGRATION.md',
    'QUICKSTART.md',
    'docs/BROWSER.md',
    'docs/KEY_FILE_FORMAT.md',
    'docs/RECOVERY.md',
    'schemas/dart-key-file-v1.schema.json',
];

// Classes only a polymesh-client build exports (dev-helpers implies polymesh-client).
const CLIENT_ONLY = /^export class (PolymeshClient|PolymeshSigner)\b/m;

function readJson(file) {
    return JSON.parse(fs.readFileSync(file, 'utf8'));
}

/** The `version` of Cargo.toml's `[package]` table. */
function cargoVersion() {
    const toml = fs.readFileSync(path.join(root, 'Cargo.toml'), 'utf8');
    const table = toml.split(/^\[/m).find((t) => t.startsWith('package]'));
    const m = table?.match(/^version\s*=\s*"([^"]+)"/m);
    if (!m) throw new Error('Could not read the [package] version from Cargo.toml');
    return m[1];
}

/** Checks the wasm-pack build in `src` and returns its package.json. */
function checkBuild(from, version) {
    const src = path.join(root, from);
    const pkgFile = path.join(src, 'package.json');
    if (!fs.existsSync(pkgFile) || !fs.existsSync(path.join(src, `${MODULE}.js`))) {
        throw new Error(`${from}/ is missing or incomplete. Run ./build.sh --locked first.`);
    }
    const generated = readJson(pkgFile);
    if (generated.version !== version) {
        throw new Error(
            `${from}/ is version ${generated.version}, Cargo.toml is ${version}. Run ./build.sh --locked again.`,
        );
    }
    const dts = fs.readFileSync(path.join(src, `${MODULE}.d.ts`), 'utf8');
    if (CLIENT_ONLY.test(dts)) {
        throw new Error(
            `${from}/ is a polymesh-client build (./build_with_rust_client.sh). ` +
                'Only the default features are published: run ./build.sh --locked again.',
        );
    }
    return generated;
}

fs.rmSync(dist, { recursive: true, force: true });

const version = cargoVersion();
const builds = targets.map((t) => ({ ...t, generated: checkBuild(t.from, version) }));

const [first, ...others] = builds.map(({ from }) => ({
    from,
    bytes: fs.readFileSync(path.join(root, from, WASM)),
}));
for (const other of others) {
    if (!first.bytes.equals(other.bytes)) {
        throw new Error(
            `${other.from}/${WASM} differs from ${first.from}/${WASM}: the three builds must come ` +
                'from one ./build.sh run.',
        );
    }
}

// From here on dist/ exists: a failure removes it, so that no partial package is left behind.
let pkg;
try {
    fs.mkdirSync(dist);

    const sideEffects = [];
    for (const { dir, from, generated } of builds) {
        const src = path.join(root, from);
        const out = path.join(dist, dir);
        fs.mkdirSync(out);
        const files = [...(generated.files ?? [])];
        if (fs.existsSync(path.join(src, 'snippets'))) files.push('snippets');
        assert.ok(files.includes(WASM), `${from}/package.json does not list ${WASM} in files`);
        for (const f of files) {
            fs.cpSync(path.join(src, f), path.join(out, f), { recursive: true });
        }
        // Keep each target's module format: the nodejs target is CommonJS, the others are ESM.
        fs.writeFileSync(
            path.join(out, 'package.json'),
            JSON.stringify({ type: generated.type ?? 'commonjs' }, null, 2) + '\n',
        );
        for (const p of generated.sideEffects ?? []) {
            sideEffects.push(`./${dir}/${p.replace(/^\.\//, '')}`);
        }
    }

    const rootPkg = readJson(path.join(root, 'package.json'));
    const entry = (dir) => ({
        types: `./${dir}/${MODULE}.d.ts`,
        default: `./${dir}/${MODULE}.js`,
    });

    pkg = {
        name: rootPkg.name,
        version,
        description: rootPkg.description,
        author: rootPkg.author,
        license: rootPkg.license,
        repository: rootPkg.repository,
        bugs: rootPkg.bugs,
        homepage: rootPkg.homepage,
        keywords: rootPkg.keywords,
        engines: { node: '>=22' },
        publishConfig: { access: 'public' },
        type: 'module',
        // For tools that don't read `exports`.
        main: `./node/${MODULE}.js`,
        module: `./bundler/${MODULE}.js`,
        types: `./node/${MODULE}.d.ts`,
        exports: {
            '.': {
                // Node.js, for `require` and `import` alike: one CommonJS module, so one WASM
                // instance however the package is loaded.
                node: entry('node'),
                // Bundlers (webpack, Vite, Rollup, esbuild for the browser), which load the .wasm.
                default: entry('bundler'),
            },
            './web': entry('web'),
            [`./web/${WASM}`]: `./web/${WASM}`,
            './schemas/dart-key-file-v1.schema.json': './schemas/dart-key-file-v1.schema.json',
            './package.json': './package.json',
        },
        sideEffects,
        files: [...targets.map((t) => t.dir), ...EXTRA_FILES],
    };

    for (const f of EXTRA_FILES) {
        fs.mkdirSync(path.dirname(path.join(dist, f)), { recursive: true });
        fs.copyFileSync(path.join(root, f), path.join(dist, f));
    }
    fs.writeFileSync(path.join(dist, 'package.json'), JSON.stringify(pkg, null, 2) + '\n');
} catch (err) {
    fs.rmSync(dist, { recursive: true, force: true });
    throw err;
}

console.log(`Assembled ${pkg.name}@${pkg.version} in dist/`);
