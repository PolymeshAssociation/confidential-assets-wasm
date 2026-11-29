#!/usr/bin/env node
// The public API snapshot: api/dart-wasm.d.ts is the generated `.d.ts` of the Node.js build
// (pkg-node/, default features), checked in so that every change to the published types shows up
// in a pull request's diff.
//
// Usage, from anywhere, after `./build.sh --locked` (or the Node.js build alone):
//
//   node scripts/api-snapshot.mjs --check    # npm run api:check: CI's check
//   node scripts/api-snapshot.mjs --update   # npm run api:snapshot: rewrites the snapshot
//
// `--check` fails, and prints the diff from the snapshot to the build, when they differ.
// Both fail on a polymesh-client build (./build_with_rust_client.sh), whose API isn't published.
//
// The snapshot is the build's `.d.ts` byte for byte, after a header and with CRLF line endings
// made LF. wasm-bindgen writes no build-specific lines into it (no paths, hashes or private
// symbols): two builds from the same Cargo.lock give the same file, so nothing else is stripped.
// The bundler build's `.d.ts` is the same file. The web build's adds only `init`/`initSync` and
// their `InitInput`/`InitOutput` types, which list the raw WASM exports.

import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const BUILD = 'pkg-node/polymesh_dart_wasm.d.ts';
const SNAPSHOT = 'api/dart-wasm.d.ts';

const HEADER = `\
// The public API of @polymesh/dart-wasm: the generated .d.ts of the Node.js build (pkg-node/,
// default features). Don't edit it: rebuild and run \`npm run api:snapshot\`. CI fails when the
// build differs from it. A breaking change here needs a MIGRATION.md entry (DEVELOPMENT.md).

`;

// Classes only a polymesh-client build exports (dev-helpers implies polymesh-client).
const CLIENT_ONLY = /^export class (PolymeshClient|PolymeshSigner)\b/m;

const mode = process.argv[2];
if (process.argv.length !== 3 || !['--check', '--update'].includes(mode)) {
    console.error('usage: node scripts/api-snapshot.mjs --check | --update');
    process.exit(2);
}

const buildFile = path.join(root, BUILD);
if (!fs.existsSync(buildFile)) {
    console.error(`api-snapshot: ${BUILD} is missing. Run ./build.sh --locked first.`);
    process.exit(1);
}
const dts = fs.readFileSync(buildFile, 'utf8').replace(/\r\n/g, '\n');
if (CLIENT_ONLY.test(dts)) {
    console.error(
        `api-snapshot: ${BUILD} is a polymesh-client build (./build_with_rust_client.sh). ` +
            'The snapshot is of the default features: run ./build.sh --locked again.',
    );
    process.exit(1);
}
const expected = HEADER + dts;
const snapshotFile = path.join(root, SNAPSHOT);

if (mode === '--update') {
    fs.mkdirSync(path.dirname(snapshotFile), { recursive: true });
    fs.writeFileSync(snapshotFile, expected);
    console.log(`api-snapshot: wrote ${SNAPSHOT} from ${BUILD}`);
    process.exit(0);
}

const actual = fs.existsSync(snapshotFile) ? fs.readFileSync(snapshotFile, 'utf8') : null;
if (actual === expected) {
    console.log(`api-snapshot: ${BUILD} matches ${SNAPSHOT}`);
    process.exit(0);
}

if (actual === null) {
    console.error(`api-snapshot: ${SNAPSHOT} is missing. Run npm run api:snapshot and commit it.`);
    process.exit(1);
}

// The diff from the snapshot to what it would be now, through git (which CI has).
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'api-snapshot-'));
try {
    const built = path.join(tmp, 'dart-wasm.d.ts');
    fs.writeFileSync(built, expected);
    spawnSync(
        'git',
        ['diff', '--no-index', '--no-prefix', '--', SNAPSHOT, built],
        { cwd: root, stdio: 'inherit' },
    );
} finally {
    fs.rmSync(tmp, { recursive: true, force: true });
}
console.error(
    `\napi-snapshot: ${BUILD} differs from ${SNAPSHOT} (diff above: - snapshot, + build).\n` +
        'If the change is intended, run npm run api:snapshot and commit the snapshot; a breaking\n' +
        'change also needs a MIGRATION.md entry. See "The API snapshot" in DEVELOPMENT.md.',
);
process.exit(1);
