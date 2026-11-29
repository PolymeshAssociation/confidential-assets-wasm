#!/usr/bin/env node
// Reads the report of `npm pack ./dist --json` and prints the tarball's file name and npm
// integrity as GitHub step outputs:
//
//   tarball=polymesh-dart-wasm-<version>.tgz
//   integrity=sha512-<base64>
//
// Usage (ci.yml's package job and release.yml's build job):
//
//   npm pack ./dist --json > pack.json
//   node scripts/pack-output.mjs pack.json >> "$GITHUB_OUTPUT"
//
// It fails unless the report lists exactly one tarball, with a file name and a sha512 integrity.

import fs from 'node:fs';

const [file] = process.argv.slice(2);
if (!file) {
    console.error('usage: node scripts/pack-output.mjs <npm pack --json report>');
    process.exit(2);
}

const report = JSON.parse(fs.readFileSync(file, 'utf8'));
if (!Array.isArray(report) || report.length !== 1) {
    throw new Error(`${file}: expected npm pack to report one tarball, got ${JSON.stringify(report)}`);
}
const { filename, integrity } = report[0];
if (typeof filename !== 'string' || !/^[\w.@-]+\.tgz$/.test(filename)) {
    throw new Error(`${file}: no usable tarball file name (${JSON.stringify(filename)})`);
}
if (typeof integrity !== 'string' || !/^sha512-[A-Za-z0-9+/]+={0,2}$/.test(integrity)) {
    throw new Error(`${file}: no sha512 integrity (${JSON.stringify(integrity)})`);
}
console.log(`tarball=${filename}`);
console.log(`integrity=${integrity}`);
