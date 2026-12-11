#!/usr/bin/env node
// Tests for check-changelog.mjs, against throwaway git repositories in the system temp directory.
//
//   node --test scripts/check-changelog.test.mjs
//
// git-cliff is $GIT_CLIFF if set, else resolved as the script does (this repository's
// node_modules/.bin/git-cliff, else `npx -y git-cliff@2.14.2`, which needs the network). The
// git-cliff tests are skipped if no git-cliff 2.14.2 can be run. Uses node:test; no npm
// dependencies.

import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { copyFileSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

import {
  BREAKING_GROUP,
  GIT_CLIFF_VERSION,
  GROUPS,
  cliffVersion,
  compare,
  expectedEntries,
  resolveCliff,
} from './check-changelog.mjs';

const here = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(here, '..');
const script = path.join(here, 'check-changelog.mjs');

const cliffCmd = process.env.GIT_CLIFF ? [process.env.GIT_CLIFF] : resolveCliff(repoRoot, null);
// --cliff takes one executable; for npx, the script's own fallback is the same command.
const cliffArgs = cliffCmd.length === 1 ? ['--cliff', cliffCmd[0]] : [];
const skip =
  cliffVersion(cliffCmd, repoRoot) === GIT_CLIFF_VERSION
    ? false
    : `no git-cliff ${GIT_CLIFF_VERSION} could be run (${cliffCmd.join(' ')}); set GIT_CLIFF to one`;

// Git with no user or system config, so a global signing or hook setting can't leak in.
const gitEnv = { ...process.env, GIT_CONFIG_GLOBAL: os.devNull, GIT_CONFIG_NOSYSTEM: '1' };
let clock = Date.UTC(2026, 0, 1) / 1000;

/** A git repository with cliff.toml and CHANGELOG.md copied in, and helpers to add history. */
function makeRepo(t) {
  const dir = mkdtempSync(path.join(os.tmpdir(), 'check-changelog-'));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const git = (...args) => {
    const date = `${clock++} +0000`;
    const env = { ...gitEnv, GIT_AUTHOR_DATE: date, GIT_COMMITTER_DATE: date };
    return execFileSync('git', args, { cwd: dir, env, encoding: 'utf8' }).trim();
  };
  git('init', '-q', '-b', 'main');
  git('config', 'user.name', 'Test');
  git('config', 'user.email', 'test@example.com');
  git('config', 'commit.gpgsign', 'false');
  git('config', 'tag.gpgsign', 'false');
  copyFileSync(path.join(repoRoot, 'cliff.toml'), path.join(dir, 'cliff.toml'));
  copyFileSync(path.join(repoRoot, 'CHANGELOG.md'), path.join(dir, 'CHANGELOG.md'));
  const commit = (message) => {
    git('commit', '-q', '--allow-empty', '-m', message);
    return git('rev-parse', '--short=7', 'HEAD');
  };
  return { dir, git, commit };
}

/** Runs the script on `dir` with the isolated git config, plus any `env`. */
const runScript = (args, env = {}) =>
  spawnSync(process.execPath, [script, ...args], { env: { ...gitEnv, ...env }, encoding: 'utf8' });
const check = (dir, ...args) => runScript(['--root', dir, ...cliffArgs, ...args]);

/** The history of the pass case; returns the short ids of the FIXUP and test commits. */
function mixedHistory({ git, commit }) {
  const fixup = commit('FIXUP: build with client script.');
  commit('feat(keys): encrypted key file');
  commit('fix(core): keep earlier roots valid');
  commit('docs: name the target chain');
  commit('style: fix clippy lints');
  const testCommit = commit('test(keys): freeze derivation vectors');
  commit('ci: run the browser tests');
  commit('feat(state)!: versioned byte format');
  commit('fix(keys): reject the identity\n\nStricter checks.\n\nBREAKING CHANGE: identity keys now throw.');
  git('checkout', '-q', '-b', 'side');
  commit('feat(settlement): instant affirmations');
  git('checkout', '-q', 'main');
  commit('docs(keys): key file format');
  git('merge', '-q', '--no-ff', '-m', "Merge branch 'side'", 'side');
  return { fixup, testCommit };
}

test('expected entries: grammar, release commits, ! headers and both footer spellings', () => {
  const c = (id, subject, body = '') => ({ id, subject, body });
  const got = expectedEntries([
    c('a', 'feat(x)!: breaking header'),
    c('b', 'fix: footer', 'Text.\n\nBREAKING CHANGE: gone'),
    c('c', 'fix: hyphen footer', 'BREAKING-CHANGE: gone'),
    c('d', 'fix: mid-line mention', 'Not a BREAKING CHANGE: footer.'),
    c('e', 'chore(release): v0.1.0'),
    c('f', 'FIXUP: build with client script.'),
    c('g', 'Feat: capitalised type'),
    c('h', 'feat:no space'),
    c('i', 'revert: undo'),
  ]);
  assert.deepEqual(
    [...got].map(([id, e]) => [id, e.type, e.breaking]),
    [
      ['a', 'feat', true],
      ['b', 'fix', true],
      ['c', 'fix', true],
      ['d', 'fix', false],
      ['i', 'revert', false],
    ],
  );
});

test('compare: reports misplaced breaking commits, misfiled commits and duplicates', () => {
  const ids = ['a1', 'b2', 'c3', 'd4'].map((x) => x.padEnd(40, '0'));
  const [brk, plain, misfiled, dup] = ids;
  const expected = new Map([
    [brk, { type: 'feat', breaking: true }],
    [plain, { type: 'fix', breaking: false }],
    [misfiled, { type: 'docs', breaking: false }],
    [dup, { type: 'test', breaking: false }],
  ]);
  const subjects = new Map(ids.map((id, k) => [id, `subject ${k}`]));
  const problems = compare(
    [
      { id: brk, group: GROUPS.feat },
      { id: plain, group: BREAKING_GROUP },
      { id: misfiled, group: GROUPS.test },
      { id: dup, group: GROUPS.test },
      { id: dup, group: GROUPS.test },
    ],
    expected,
    subjects,
  );
  assert.deepEqual(problems, [
    'Commits git-cliff emits more than once:',
    '  d400000 subject 3',
    'Breaking commits outside the breaking group:',
    '  a100000 subject 0',
    'Non-breaking commits in the breaking group:',
    '  b200000 subject 1',
    'Commits in the wrong group:',
    `  c300000 subject 2: in "${GROUPS.test}", expected "${GROUPS.docs}"`,
  ]);
});

test('compare: the exact entries pass', () => {
  const id = 'e5'.padEnd(40, '0');
  assert.deepEqual(compare([{ id, group: GROUPS.ci }], new Map([[id, { type: 'ci', breaking: false }]])), []);
});

test('bad arguments fail with the usage', () => {
  for (const args of [['--root'], ['--cliff'], ['--root', '--cliff', 'x'], ['--bogus'], ['HEAD', 'main']]) {
    const r = runScript(args);
    assert.equal(r.status, 1, args.join(' '));
    assert.match(r.stderr, /\nusage: node scripts\/check-changelog\.mjs /, args.join(' '));
    assert.doesNotMatch(r.stderr, /TypeError/);
  }
});

test('passes: drops the merge and the non-conventional first commit', { skip }, (t) => {
  const repo = makeRepo(t);
  mixedHistory(repo);
  const r = check(repo.dir);
  assert.equal(r.status, 0, r.stderr);
  assert.equal(r.stdout, 'changelog check: 10 entries, 2 breaking, range HEAD\n');
});

test('passes: a v* tag starts the range and chore(release) commits are skipped', { skip }, (t) => {
  const repo = makeRepo(t);
  repo.commit('feat: before the release');
  repo.commit('chore(release): v0.1.0');
  repo.git('tag', '-a', '-m', 'v0.1.0', 'v0.1.0');
  repo.git('tag', 'dart-v1');
  repo.commit('fix: after the release');
  repo.commit('chore(release): v0.2.0');
  const r = check(repo.dir, 'main');
  assert.equal(r.status, 0, r.stderr);
  assert.equal(r.stdout, 'changelog check: 1 entries, 0 breaking, range v0.1.0..main\n');
});

test('passes: a release tag on another branch does not end the range', { skip }, (t) => {
  const repo = makeRepo(t);
  repo.commit('feat: on both branches');
  repo.git('checkout', '-q', '-b', 'release/v1');
  repo.commit('chore(release): v1.0.0-beta.1');
  repo.git('tag', '-a', '-m', 'v1.0.0-beta.1', 'v1.0.0-beta.1');
  repo.git('checkout', '-q', 'main');
  repo.commit('fix: on main only');
  const r = check(repo.dir, 'main');
  assert.equal(r.status, 0, r.stderr);
  assert.equal(r.stdout, 'changelog check: 2 entries, 0 breaking, range main\n');
});

// With log.showSignature, git log prints verification lines for signed commits into its output.
const sshKeygen = spawnSync('ssh-keygen', ['-?'], { encoding: 'utf8' }).error ? 'ssh-keygen is not available' : false;

test('passes on SSH-signed commits with log.showSignature set', { skip: skip || sshKeygen }, (t) => {
  const repo = makeRepo(t);
  const key = path.join(mkdtempSync(path.join(os.tmpdir(), 'check-changelog-key-')), 'key');
  t.after(() => rmSync(path.dirname(key), { recursive: true, force: true }));
  execFileSync('ssh-keygen', ['-q', '-t', 'ed25519', '-N', '', '-C', 'test', '-f', key]);
  repo.git('config', 'gpg.format', 'ssh');
  repo.git('config', 'user.signingkey', key);
  repo.git('config', 'commit.gpgsign', 'true');
  mixedHistory(repo);
  const r = runScript(['--root', repo.dir, ...cliffArgs], {
    GIT_CONFIG_COUNT: '1',
    GIT_CONFIG_KEY_0: 'log.showSignature',
    GIT_CONFIG_VALUE_0: 'true',
  });
  assert.equal(r.status, 0, r.stderr);
  assert.equal(r.stdout, 'changelog check: 10 entries, 2 breaking, range HEAD\n');
});

test('fails: filter_commits = false leaks the FIXUP commit', { skip }, (t) => {
  const repo = makeRepo(t);
  const { fixup } = mixedHistory(repo);
  const toml = path.join(repo.dir, 'cliff.toml');
  writeFileSync(toml, readFileSync(toml, 'utf8').replace('filter_commits = true', 'filter_commits = false'));
  const r = check(repo.dir);
  assert.equal(r.status, 1);
  assert.match(r.stderr, new RegExp(`should not be \\(leaked\\):\\n  ${fixup} FIXUP: build with client script\\.`));
});

test('fails: without the ^test parser the test commit goes missing', { skip }, (t) => {
  const repo = makeRepo(t);
  const { testCommit } = mixedHistory(repo);
  const toml = path.join(repo.dir, 'cliff.toml');
  const src = readFileSync(toml, 'utf8');
  const parser = '  { message = "^test[(!:]", group = "<!-- 6 -->Tests" },\n';
  assert.ok(src.includes(parser));
  writeFileSync(toml, src.replace(parser, ''));
  const r = check(repo.dir);
  assert.equal(r.status, 1);
  assert.match(r.stderr, new RegExp(`missing from the changelog:\\n  ${testCommit} test\\(keys\\): freeze`));
});

test('fails: CHANGELOG.md with a different header', { skip }, (t) => {
  const repo = makeRepo(t);
  repo.commit('feat: something');
  writeFileSync(path.join(repo.dir, 'CHANGELOG.md'), '# Release notes\n');
  const r = check(repo.dir);
  assert.equal(r.status, 1);
  assert.match(r.stderr, /CHANGELOG\.md does not start with the header of cliff\.toml/);
});

test('fails: a missing CHANGELOG.md is reported along with the other problems', { skip }, (t) => {
  const repo = makeRepo(t);
  const { fixup } = mixedHistory(repo);
  const toml = path.join(repo.dir, 'cliff.toml');
  writeFileSync(toml, readFileSync(toml, 'utf8').replace('filter_commits = true', 'filter_commits = false'));
  rmSync(path.join(repo.dir, 'CHANGELOG.md'));
  const r = check(repo.dir);
  assert.equal(r.status, 1);
  assert.match(r.stderr, new RegExp(`\\(leaked\\):\\n  ${fixup} FIXUP`));
  assert.match(r.stderr, /Header file: ENOENT[^\n]*CHANGELOG\.md/);
});
