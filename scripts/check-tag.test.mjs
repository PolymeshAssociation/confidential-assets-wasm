#!/usr/bin/env node
// Tests for check-tag.mjs (the release workflow's verify job), against throwaway git repositories
// in the system temp directory. Tags are signed with throwaway SSH keys; origin's branches are
// local refs/remotes/origin/* refs; the ci.yml runs come from a file (--ci-runs), or from a stub
// `gh` for the --repo path. Nothing touches the network.
//
//   node --test scripts/check-tag.test.mjs     (or: npm run test:release)
//
// Needs git and ssh-keygen. Uses node:test; no npm dependencies.

import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { chmodSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { after, before, test } from 'node:test';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const script = path.join(here, 'check-tag.mjs');

const gitEnv = { ...process.env, GIT_CONFIG_GLOBAL: os.devNull, GIT_CONFIG_NOSYSTEM: '1' };
const sshKeygen = spawnSync('ssh-keygen', ['-?'], { encoding: 'utf8' }).error ? 'ssh-keygen is not available' : false;

// Two throwaway keys: `allowed` is in the allowed signers file, `other` isn't.
let keys;
before(() => {
  if (sshKeygen) return;
  const dir = mkdtempSync(path.join(os.tmpdir(), 'check-tag-keys-'));
  const make = (name) => {
    const key = path.join(dir, name);
    execFileSync('ssh-keygen', ['-q', '-t', 'ed25519', '-N', '', '-C', name, '-f', key]);
    return key;
  };
  const allowed = make('allowed');
  const other = make('other');
  const signers = path.join(dir, 'allowed_signers');
  writeFileSync(signers, `# release maintainers\nmaintainer@example.com namespaces="git" ${readFileSync(`${allowed}.pub`, 'utf8')}`);
  keys = { dir, allowed, other, signers };
});
after(() => keys && rmSync(keys.dir, { recursive: true, force: true }));

const versionFiles = (version) => ({
  'Cargo.toml': `[package]\nname = "polymesh-dart-wasm"\nversion = "${version}"\n\n[dependencies]\nserde = { version = "1.0.0" }\n`,
  'package.json': JSON.stringify({ name: '@polymesh/dart-wasm', version }, null, 4) + '\n',
  'package-lock.json':
    JSON.stringify({ name: '@polymesh/dart-wasm', version, lockfileVersion: 3, packages: { '': { version } } }, null, 4) + '\n',
});

/**
 * A repository whose HEAD is the release commit for `version`, with origin/main at its parent and
 * origin/release/v1 at HEAD (so a beta is on its branch and a stable release isn't, until
 * `onMain()`), and a ci-runs file with a green ci.yml run on HEAD.
 */
function makeRepo(t, version) {
  const dir = mkdtempSync(path.join(os.tmpdir(), 'check-tag-'));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const git = (...args) => execFileSync('git', args, { cwd: dir, env: gitEnv, encoding: 'utf8' }).trim();
  git('init', '-q', '-b', 'main');
  git('config', 'user.name', 'Maintainer');
  git('config', 'user.email', 'maintainer@example.com');
  git('config', 'commit.gpgsign', 'false');
  git('config', 'tag.gpgsign', 'false');
  git('config', 'gpg.format', 'ssh');
  git('commit', '-q', '--allow-empty', '-m', 'feat: a feature');
  for (const [name, text] of Object.entries(versionFiles(version))) writeFileSync(path.join(dir, name), text);
  git('add', '.');
  git('commit', '-q', '-m', `chore(release): v${version}`);
  const sha = git('rev-parse', 'HEAD');
  git('update-ref', 'refs/remotes/origin/main', 'HEAD~1');
  git('update-ref', 'refs/remotes/origin/release/v1', 'HEAD');

  const ciRuns = path.join(dir, '.git', 'ci-runs.json');
  const setRuns = (runs) => writeFileSync(ciRuns, JSON.stringify({ total_count: runs.length, workflow_runs: runs }));
  setRuns([{ head_sha: sha, conclusion: 'success', path: '.github/workflows/ci.yml' }]);

  /** Tags HEAD (or `at`): signed with `key` unless it is null, annotated unless `lightweight`. */
  const tag = (name, { key = keys.allowed, lightweight = false, at = 'HEAD' } = {}) => {
    if (lightweight) return git('tag', name, at);
    const sign = key ? ['-c', `user.signingkey=${key}`] : [];
    return execFileSync('git', [...sign, 'tag', ...(key ? ['-s'] : []), '-a', '-m', name, name, at], {
      cwd: dir,
      env: gitEnv,
      encoding: 'utf8',
    });
  };
  const onMain = () => git('update-ref', 'refs/remotes/origin/main', 'HEAD');
  return { dir, git, sha, tag, setRuns, ciRuns, onMain };
}

const run = (args, env = {}) =>
  spawnSync(process.execPath, [script, ...args], { env: { ...gitEnv, ...env }, encoding: 'utf8' });

/** Runs the check for `tag` on `repo`, with any overrides of the default arguments. */
function check(repo, tag, { sha = repo.sha, signers = keys.signers, ci = ['--ci-runs', repo.ciRuns] } = {}) {
  return run(['--root', repo.dir, '--tag', tag, '--sha', sha, '--allowed-signers', signers, ...ci]);
}

const opts = { skip: sshKeygen };

test('passes: a signed beta tag on release/v1 gets dist-tag beta', opts, (t) => {
  const repo = makeRepo(t, '1.0.0-beta.1');
  repo.tag('v1.0.0-beta.1');
  const r = check(repo, 'v1.0.0-beta.1');
  assert.equal(r.status, 0, r.stderr);
  assert.equal(r.stdout, 'version=1.0.0-beta.1\ndist-tag=beta\nprerelease=true\n');
});

test('passes: a signed stable tag on main gets dist-tag latest', opts, (t) => {
  const repo = makeRepo(t, '1.0.0');
  repo.onMain();
  repo.tag('v1.0.0');
  const r = check(repo, 'v1.0.0');
  assert.equal(r.status, 0, r.stderr);
  assert.equal(r.stdout, 'version=1.0.0\ndist-tag=latest\nprerelease=false\n');
});

test('fails: tags that are not vX.Y.Z or vX.Y.Z-beta.N', opts, (t) => {
  const repo = makeRepo(t, '1.0.0-beta.1');
  for (const tag of ['v1.0.0-rc.1', 'v1.0.0-beta1', 'v1.0.0-beta.01', 'v01.0.0', '1.0.0', 'v1.0', 'v1.0.0-beta', 'v1.0.0+1']) {
    repo.tag(tag);
    const r = check(repo, tag);
    assert.equal(r.status, 1, tag);
    assert.equal(r.stderr, `${tag} is not a release tag: vX.Y.Z or vX.Y.Z-beta.N, no leading zeros.\n`, tag);
    assert.equal(r.stdout, '', tag);
  }
});

test('fails: an unsigned annotated tag', opts, (t) => {
  const repo = makeRepo(t, '1.0.0-beta.1');
  repo.tag('v1.0.0-beta.1', { key: null });
  const r = check(repo, 'v1.0.0-beta.1');
  assert.equal(r.status, 1);
  assert.match(r.stderr, /^v1\.0\.0-beta\.1 is not signed by an allowed key: error: no signature found$/m);
});

test('fails: a tag signed by a key that is not allowed', opts, (t) => {
  const repo = makeRepo(t, '1.0.0-beta.1');
  repo.tag('v1.0.0-beta.1', { key: keys.other });
  const r = check(repo, 'v1.0.0-beta.1');
  assert.equal(r.status, 1);
  assert.match(r.stderr, /v1\.0\.0-beta\.1 is not signed by an allowed key: .*\n?.*No principal matched/);
});

test('fails: an allowed signers file with no keys', opts, (t) => {
  const repo = makeRepo(t, '1.0.0-beta.1');
  repo.tag('v1.0.0-beta.1');
  const empty = path.join(repo.dir, '.git', 'empty_signers');
  writeFileSync(empty, '# nobody\n\n');
  const r = check(repo, 'v1.0.0-beta.1', { signers: empty });
  assert.equal(r.status, 1);
  assert.match(r.stderr, /The allowed signers file .*empty_signers has no keys\./);
});

test('fails: a lightweight tag', opts, (t) => {
  const repo = makeRepo(t, '1.0.0-beta.1');
  repo.tag('v1.0.0-beta.1', { lightweight: true });
  const r = check(repo, 'v1.0.0-beta.1');
  assert.equal(r.status, 1);
  assert.match(r.stderr, /^v1\.0\.0-beta\.1 is a lightweight tag \(a commit\); a release tag is annotated and signed/m);
});

test('fails: a tag whose commit is not the workflow commit', opts, (t) => {
  const repo = makeRepo(t, '1.0.0-beta.1');
  repo.tag('v1.0.0-beta.1');
  const parent = repo.git('rev-parse', 'HEAD~1');
  const r = check(repo, 'v1.0.0-beta.1', { sha: parent });
  assert.equal(r.status, 1);
  assert.match(r.stderr, new RegExp(`^v1\\.0\\.0-beta\\.1 points at ${repo.sha}, not at the workflow's commit ${parent}\\.$`, 'm'));
});

test('fails: a tag ref whose tag object has another name', opts, (t) => {
  const repo = makeRepo(t, '1.0.0-beta.1');
  repo.tag('v1.0.0-beta.2');
  repo.git('update-ref', 'refs/tags/v1.0.0-beta.1', repo.git('rev-parse', 'refs/tags/v1.0.0-beta.2'));
  const r = check(repo, 'v1.0.0-beta.1');
  assert.equal(r.status, 1);
  assert.match(r.stderr, /^The tag object of refs\/tags\/v1\.0\.0-beta\.1 is named v1\.0\.0-beta\.2, not v1\.0\.0-beta\.1\.$/m);
});

test('fails: a missing tag, and a SHA that is not a full commit id', opts, (t) => {
  const repo = makeRepo(t, '1.0.0-beta.1');
  let r = check(repo, 'v1.0.0-beta.1');
  assert.equal(r.status, 1);
  assert.match(r.stderr, /^refs\/tags\/v1\.0\.0-beta\.1 does not exist\.$/m);
  r = check(repo, 'v1.0.0-beta.1', { sha: repo.sha.slice(0, 12) });
  assert.equal(r.status, 1);
  assert.match(r.stderr, /is not a full commit SHA/);
});

test('fails: a stable tag that is not on main, and a beta that is not on release/v1', opts, (t) => {
  const stable = makeRepo(t, '1.0.0');
  stable.tag('v1.0.0');
  let r = check(stable, 'v1.0.0');
  assert.equal(r.status, 1);
  assert.match(r.stderr, /^[0-9a-f]{12} is not on origin\/main: a stable release is tagged on main\.$/m);

  const beta = makeRepo(t, '1.0.0-beta.1');
  beta.git('update-ref', 'refs/remotes/origin/release/v1', 'HEAD~1');
  beta.tag('v1.0.0-beta.1');
  r = check(beta, 'v1.0.0-beta.1');
  assert.equal(r.status, 1);
  assert.match(r.stderr, /^[0-9a-f]{12} is not on origin\/release\/v1: a beta is tagged on release\/v1\.$/m);

  beta.git('update-ref', '-d', 'refs/remotes/origin/release/v1');
  r = check(beta, 'v1.0.0-beta.1');
  assert.match(r.stderr, /^origin\/release\/v1 is not in the clone/m);
});

test('fails: each version file that does not match the tag', opts, (t) => {
  const repo = makeRepo(t, '1.0.0-beta.1');
  const files = versionFiles('1.0.0-beta.1');
  writeFileSync(path.join(repo.dir, 'Cargo.toml'), files['Cargo.toml'].replace('1.0.0-beta.1', '1.0.0-beta.2'));
  const lock = JSON.parse(files['package-lock.json']);
  lock.packages[''].version = '0.1.0';
  writeFileSync(path.join(repo.dir, 'package-lock.json'), JSON.stringify(lock));
  repo.git('commit', '-q', '-am', 'chore(release): v1.0.0-beta.1, half bumped');
  const sha = repo.git('rev-parse', 'HEAD');
  repo.git('update-ref', 'refs/remotes/origin/release/v1', 'HEAD');
  repo.setRuns([{ head_sha: sha, conclusion: 'success', path: '.github/workflows/ci.yml' }]);
  repo.tag('v1.0.0-beta.1');
  const r = check(repo, 'v1.0.0-beta.1', { sha });
  assert.equal(r.status, 1);
  assert.equal(
    r.stderr,
    'Cargo.toml [package] version is 1.0.0-beta.2, not 1.0.0-beta.1.\n' +
      'package-lock.json packages[""].version is 0.1.0, not 1.0.0-beta.1.\n',
  );
});

test('fails: no successful ci.yml run on the commit', opts, (t) => {
  const repo = makeRepo(t, '1.0.0-beta.1');
  repo.tag('v1.0.0-beta.1');
  const parent = repo.git('rev-parse', 'HEAD~1');
  for (const runs of [
    [],
    [{ head_sha: repo.sha, conclusion: 'failure', path: '.github/workflows/ci.yml' }],
    [{ head_sha: parent, conclusion: 'success', path: '.github/workflows/ci.yml' }],
    [{ head_sha: repo.sha, conclusion: 'success', path: '.github/workflows/commitlint.yml' }],
  ]) {
    repo.setRuns(runs);
    const r = check(repo, 'v1.0.0-beta.1');
    assert.equal(r.status, 1, JSON.stringify(runs));
    assert.match(r.stderr, /^No successful \.github\/workflows\/ci\.yml run on [0-9a-f]{12}: wait for CI to pass before tagging\.$/m);
  }
});

test('reports every problem at once', opts, (t) => {
  const repo = makeRepo(t, '1.0.0');
  repo.tag('v1.0.0', { key: keys.other });
  repo.setRuns([]);
  const r = check(repo, 'v1.0.0');
  assert.equal(r.status, 1);
  const lines = r.stderr.trim().split('\n').filter((l) => !l.startsWith('Good') && !l.startsWith('No principal'));
  assert.equal(lines.length, 3, r.stderr);
  assert.match(lines[0], /not signed by an allowed key/);
  assert.match(lines[1], /not on origin\/main/);
  assert.match(lines[2], /No successful/);
});

test('--repo asks gh api for the successful ci.yml runs on the commit', opts, (t) => {
  const repo = makeRepo(t, '1.0.0-beta.1');
  repo.tag('v1.0.0-beta.1');
  const bin = mkdtempSync(path.join(os.tmpdir(), 'check-tag-gh-'));
  t.after(() => rmSync(bin, { recursive: true, force: true }));
  const log = path.join(bin, 'args');
  writeFileSync(path.join(bin, 'gh'), `#!/bin/sh\nprintf '%s\\n' "$@" > '${log}'\ncat '${repo.ciRuns}'\n`);
  chmodSync(path.join(bin, 'gh'), 0o755);
  const env = { PATH: `${bin}${path.delimiter}${process.env.PATH}` };
  const args = ['--root', repo.dir, '--tag', 'v1.0.0-beta.1', '--sha', repo.sha, '--allowed-signers', keys.signers];
  let r = run([...args, '--repo', 'PolymeshAssociation/confidential-assets-wasm'], env);
  assert.equal(r.status, 0, r.stderr);
  assert.equal(
    readFileSync(log, 'utf8'),
    `api\nrepos/PolymeshAssociation/confidential-assets-wasm/actions/workflows/ci.yml/runs?head_sha=${repo.sha}&status=success&per_page=100\n`,
  );

  writeFileSync(path.join(bin, 'gh'), '#!/bin/sh\necho "HTTP 403: Resource not accessible by integration" >&2\nexit 1\n');
  r = run([...args, '--repo', 'PolymeshAssociation/confidential-assets-wasm'], env);
  assert.equal(r.status, 1);
  assert.match(r.stderr, /^The ci\.yml runs: gh api .* exited 1: HTTP 403/m);
});

test('bad arguments fail with the usage', () => {
  for (const args of [
    [],
    ['--tag', 'v1.0.0'],
    ['--tag', 'v1.0.0', '--sha', 'x', '--allowed-signers', 'f'],
    ['--tag', 'v1.0.0', '--sha', 'x', '--allowed-signers', 'f', '--repo', 'a/b', '--ci-runs', 'c'],
    ['--tag'],
    ['--bogus', 'x'],
  ]) {
    const r = run(args);
    assert.equal(r.status, 1, args.join(' '));
    assert.match(r.stderr, /\nusage: node scripts\/check-tag\.mjs /, args.join(' '));
  }
});
