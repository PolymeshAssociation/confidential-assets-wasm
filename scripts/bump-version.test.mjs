#!/usr/bin/env node
// Tests for bump-version.mjs (npm run release:prepare), against throwaway git repositories in the
// system temp directory.
//
//   node --test scripts/bump-version.test.mjs     (or: npm run test:release)
//
// git-cliff is $GIT_CLIFF if set, else resolved as the script does (this repository's
// node_modules/.bin/git-cliff, else `npx -y git-cliff@2.14.2`, which needs the network). The tests
// that run git-cliff are skipped if no git-cliff 2.14.2 can be run. npm must be on the PATH.

import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { copyFileSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

import { GIT_CLIFF_VERSION, cliffHeader, cliffVersion, resolveCliff } from './check-changelog.mjs';

const here = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(here, '..');
const script = path.join(here, 'bump-version.mjs');

const cliffCmd = process.env.GIT_CLIFF ? [process.env.GIT_CLIFF] : resolveCliff(repoRoot, null);
const cliffArgs = cliffCmd.length === 1 ? ['--cliff', cliffCmd[0]] : [];
const skip =
  cliffVersion(cliffCmd, repoRoot) === GIT_CLIFF_VERSION
    ? false
    : `no git-cliff ${GIT_CLIFF_VERSION} could be run (${cliffCmd.join(' ')}); set GIT_CLIFF to one`;

const gitEnv = { ...process.env, GIT_CONFIG_GLOBAL: os.devNull, GIT_CONFIG_NOSYSTEM: '1' };
const HEADER = cliffHeader(readFileSync(path.join(repoRoot, 'cliff.toml'), 'utf8'));
const TODAY = new Date().toISOString().slice(0, 10);

// Version files shaped like the real ones: the crate's version next to other versions that must
// not change.
const CARGO_TOML = `[package]
name = "polymesh-dart-wasm"
version = "0.1.0"
edition = "2021"

[dependencies]
serde = { version = "1.0.0" }
`;
const CARGO_LOCK = `version = 4

[[package]]
name = "polkadot-sdk"
version = "0.1.0"

[[package]]
name = "polymesh-dart-wasm"
version = "0.1.0"
dependencies = [
 "polkadot-sdk",
]

[[package]]
name = "zeroize"
version = "0.1.0"
`;
const PACKAGE_JSON = { name: '@polymesh/dart-wasm', version: '0.1.0', private: true };
const PACKAGE_LOCK = {
  name: '@polymesh/dart-wasm',
  version: '0.1.0',
  lockfileVersion: 3,
  requires: true,
  packages: { '': { name: '@polymesh/dart-wasm', version: '0.1.0' } },
};
const FILES = ['Cargo.toml', 'Cargo.lock', 'package.json', 'package-lock.json', 'CHANGELOG.md'];

/** A git repository with the version files, cliff.toml and the header-only CHANGELOG.md. */
function makeRepo(t) {
  const dir = mkdtempSync(path.join(os.tmpdir(), 'bump-version-'));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const git = (...args) => execFileSync('git', args, { cwd: dir, env: gitEnv, encoding: 'utf8' }).trim();
  git('init', '-q', '-b', 'main');
  git('config', 'user.name', 'Test');
  git('config', 'user.email', 'test@example.com');
  git('config', 'commit.gpgsign', 'false');
  git('config', 'tag.gpgsign', 'false');
  copyFileSync(path.join(repoRoot, 'cliff.toml'), path.join(dir, 'cliff.toml'));
  copyFileSync(path.join(repoRoot, 'CHANGELOG.md'), path.join(dir, 'CHANGELOG.md'));
  writeFileSync(path.join(dir, 'Cargo.toml'), CARGO_TOML);
  writeFileSync(path.join(dir, 'Cargo.lock'), CARGO_LOCK);
  writeFileSync(path.join(dir, 'package.json'), JSON.stringify(PACKAGE_JSON, null, 4) + '\n');
  writeFileSync(path.join(dir, 'package-lock.json'), JSON.stringify(PACKAGE_LOCK, null, 4) + '\n');
  git('add', '.');
  git('commit', '-q', '-m', 'chore: initial files');
  const commit = (message) => {
    git('commit', '-q', '--allow-empty', '-m', message);
    return git('rev-parse', '--short=7', 'HEAD');
  };
  const read = (name) => readFileSync(path.join(dir, name), 'utf8');
  const snapshot = () => Object.fromEntries(FILES.map((f) => [f, read(f)]));
  return { dir, git, commit, read, snapshot };
}

const bump = (dir, ...args) =>
  spawnSync(process.execPath, [script, '--root', dir, ...cliffArgs, ...args], { env: gitEnv, encoding: 'utf8' });

test('bumps all four version files and inserts the section under the header', { skip }, (t) => {
  const repo = makeRepo(t);
  const feat = repo.commit('feat(keys): encrypted key file');
  const fix = repo.commit('fix: keep earlier roots valid');
  const r = bump(repo.dir, '1.0.0-beta.1');
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /chore\(release\): v1\.0\.0-beta\.1/);

  assert.equal(repo.read('Cargo.toml'), CARGO_TOML.replace('version = "0.1.0"\nedition', 'version = "1.0.0-beta.1"\nedition'));
  assert.equal(
    repo.read('Cargo.lock'),
    CARGO_LOCK.replace('"polymesh-dart-wasm"\nversion = "0.1.0"', '"polymesh-dart-wasm"\nversion = "1.0.0-beta.1"'),
  );
  const pkg = JSON.parse(repo.read('package.json'));
  assert.equal(pkg.version, '1.0.0-beta.1');
  const lock = JSON.parse(repo.read('package-lock.json'));
  assert.equal(lock.version, '1.0.0-beta.1');
  assert.equal(lock.packages[''].version, '1.0.0-beta.1');

  assert.equal(
    repo.read('CHANGELOG.md'),
    `${HEADER}
## [1.0.0-beta.1] - ${TODAY}

### Features

- **keys:** encrypted key file (${feat})

### Fixes

- keep earlier roots valid (${fix})

### Build and CI

- initial files (${repo.git('rev-parse', '--short=7', 'HEAD~2')})
`,
  );
});

test('the next release goes above the previous one, with a blank line between', { skip }, (t) => {
  const repo = makeRepo(t);
  repo.commit('feat: first');
  assert.equal(bump(repo.dir, '1.0.0-beta.1').status, 0);
  repo.git('commit', '-q', '-am', 'chore(release): v1.0.0-beta.1');
  repo.git('tag', '-a', '-m', 'v1.0.0-beta.1', 'v1.0.0-beta.1');
  const previous = repo.read('CHANGELOG.md').slice(HEADER.length + 1);
  const second = repo.commit('fix: second');

  const r = bump(repo.dir, '1.0.0-beta.2');
  assert.equal(r.status, 0, r.stderr);
  assert.equal(
    repo.read('CHANGELOG.md'),
    `${HEADER}\n## [1.0.0-beta.2] - ${TODAY}\n\n### Fixes\n\n- second (${second})\n\n${previous}`,
  );
});

test('--ignore-tags beta: the stable section covers everything since the last stable tag', { skip }, (t) => {
  const repo = makeRepo(t);
  repo.commit('feat: in 0.9.0');
  repo.git('tag', '-a', '-m', 'v0.9.0', 'v0.9.0');
  const first = repo.commit('feat: in the beta');
  repo.git('tag', '-a', '-m', 'v1.0.0-beta.1', 'v1.0.0-beta.1');
  const second = repo.commit('fix: after the beta');

  const r = bump(repo.dir, '1.0.0', '--ignore-tags', 'beta');
  assert.equal(r.status, 0, r.stderr);
  assert.equal(
    repo.read('CHANGELOG.md'),
    `${HEADER}\n## [1.0.0] - ${TODAY}\n\n### Features\n\n- in the beta (${first})\n\n### Fixes\n\n- after the beta (${second})\n`,
  );

  // Without it, only the commits since the beta tag.
  repo.git('checkout', '-q', '--', '.');
  assert.equal(bump(repo.dir, '1.0.0').status, 0);
  assert.doesNotMatch(repo.read('CHANGELOG.md'), /in the beta/);
});

test('refuses a second run for the same version and changes nothing', { skip }, (t) => {
  const repo = makeRepo(t);
  repo.commit('feat: something');
  assert.equal(bump(repo.dir, '1.0.0-beta.1').status, 0);
  const before = repo.snapshot();
  const r = bump(repo.dir, '1.0.0-beta.1');
  assert.equal(r.status, 1);
  assert.match(r.stderr, /already has a section for 1\.0\.0-beta\.1\. To redo it, run `git checkout CHANGELOG\.md` first\./);
  assert.deepEqual(repo.snapshot(), before);

  // After `git checkout CHANGELOG.md` the step can be redone; the other files stay as they are.
  repo.git('checkout', '--', 'CHANGELOG.md');
  assert.equal(bump(repo.dir, '1.0.0-beta.1').status, 0);
  assert.deepEqual(repo.snapshot(), before);
});

test('no commits since the last tag: an empty section and a warning', { skip }, (t) => {
  const repo = makeRepo(t);
  repo.commit('feat: something');
  repo.git('tag', '-a', '-m', 'v1.0.0-beta.1', 'v1.0.0-beta.1');
  repo.commit('docs not conventional');
  const r = bump(repo.dir, '1.0.0-beta.2');
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stderr, /warning: git-cliff found no Conventional Commits for 1\.0\.0-beta\.2; write the section by hand\./);
  assert.equal(repo.read('CHANGELOG.md'), `${HEADER}\n## [1.0.0-beta.2] - ${TODAY}\n`);
});

test('rejects a bad version and changes nothing', (t) => {
  const repo = makeRepo(t);
  const before = repo.snapshot();
  for (const v of ['1.0.0-rc.1', '1.0.0-beta1', '1.0.0-beta.01', 'v1.0.0', '01.0.0', '1.0', '1.0.0-beta', '1.0.0+build']) {
    const r = bump(repo.dir, v);
    assert.equal(r.status, 1, v);
    assert.match(r.stderr, /is not a release version: X\.Y\.Z or X\.Y\.Z-beta\.N/, v);
  }
  assert.deepEqual(repo.snapshot(), before);
});

test('bad arguments fail with the usage', (t) => {
  const repo = makeRepo(t);
  for (const args of [[], ['--ignore-tags'], ['1.0.0', '--ignore-tags'], ['1.0.0', '1.0.1'], ['--bogus', '1.0.0']]) {
    const r = bump(repo.dir, ...args);
    assert.equal(r.status, 1, args.join(' '));
    assert.match(r.stderr, /\nusage: node scripts\/bump-version\.mjs /, args.join(' '));
  }
});

test('refuses a CHANGELOG.md that does not start with the header', (t) => {
  const repo = makeRepo(t);
  writeFileSync(path.join(repo.dir, 'CHANGELOG.md'), '# Release notes\n');
  const before = repo.snapshot();
  const r = bump(repo.dir, '1.0.0-beta.1');
  assert.equal(r.status, 1);
  assert.match(r.stderr, /does not start with the header of cliff\.toml/);
  assert.deepEqual(repo.snapshot(), before);
});
