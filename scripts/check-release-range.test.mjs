#!/usr/bin/env node
// Tests for check-release-range.sh (the maintainer's local range check), against throwaway git
// repositories in the system temp directory. Commits are signed with throwaway SSH keys; the pull
// requests and collaborator permissions come from a stub `gh` on PATH, which applies the script's
// own --jq expressions to fixture JSON with jq. Nothing touches the network. Two tests run the
// runbook's own range-check command (RELEASING.md, 3.1 step 1c), extracted from RELEASING.md.
//
//   node --test scripts/check-release-range.test.mjs     (or: npm run test:release)
//
// Needs git, ssh-keygen and jq. Uses node:test; no npm dependencies.

import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { chmodSync, copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { after, before, test } from 'node:test';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const script = path.join(here, 'check-release-range.sh');
const REPO = 'PolymeshAssociation/confidential-assets-wasm';

const gitEnv = { ...process.env, GIT_CONFIG_GLOBAL: os.devNull, GIT_CONFIG_NOSYSTEM: '1' };
delete gitEnv.GH_REPO;
delete gitEnv.RELEASE_BRANCHES;
const missing = (cmd, args) => spawnSync(cmd, args, { encoding: 'utf8' }).error;
const skip = missing('ssh-keygen', ['-?'])
  ? 'ssh-keygen is not available'
  : missing('jq', ['--version'])
    ? 'jq is not available'
    : false;

// A stub gh. `pr list` returns the fixture's pull requests for --base and --search, `pr view` the
// fixture's pull request, and `api repos/<repo>/collaborators/<login>/permission` the fixture's
// permission for the login (default `read`), each filtered through --jq with jq, as gh does.
// Every call's arguments are appended to $GH_STUB_LOG. `fail` in the fixture fails every call,
// `failView` only `pr view`, `failApi` only `api`, as gh does.
const ghStub = `#!/usr/bin/env node
const { appendFileSync, readFileSync } = require('node:fs');
const { spawnSync } = require('node:child_process');
const args = process.argv.slice(2);
appendFileSync(process.env.GH_STUB_LOG, JSON.stringify(args) + '\\n');
const fx = JSON.parse(readFileSync(process.env.GH_STUB_FIXTURE, 'utf8'));
const fail = (m) => { process.stderr.write(m + '\\n'); process.exit(1); };
if (fx.fail) fail('HTTP 502: Bad Gateway');
const opt = (name) => args[args.indexOf(name) + 1];
let json;
if (args[0] === 'pr' && args[1] === 'list') {
  json = ((fx.merged[opt('--base')] || {})[opt('--search')] || []).map((number) => ({ number }));
} else if (args[0] === 'pr' && args[1] === 'view') {
  if (fx.failView) fail('GraphQL: Could not resolve to a PullRequest');
  json = fx.prs[args[2]];
  if (!json) fail('no pull requests found');
} else if (args[0] === 'api') {
  if (fx.failApi) fail('HTTP 403: Must have push access to view collaborator permission.');
  const m = /^repos\\/[^/]+\\/[^/]+\\/collaborators\\/([^/]+)\\/permission$/.exec(args[1]);
  if (!m) fail('unexpected gh api call');
  json = { permission: fx.perms[m[1]] || 'read' };
} else fail('unexpected gh call');
const r = spawnSync('jq', ['-r', opt('--jq')], { input: JSON.stringify(json), encoding: 'utf8' });
process.stdout.write(r.stdout); process.stderr.write(r.stderr); process.exit(r.status);
`;

// Two throwaway keys: `allowed` is in the commit signers file, `other` isn't.
let keys;
before(() => {
  if (skip) return;
  const dir = mkdtempSync(path.join(os.tmpdir(), 'check-release-range-keys-'));
  const make = (name) => {
    const key = path.join(dir, name);
    execFileSync('ssh-keygen', ['-q', '-t', 'ed25519', '-N', '', '-C', name, '-f', key]);
    return key;
  };
  const allowed = make('allowed');
  const other = make('other');
  const signers = path.join(dir, 'commit-signers');
  writeFileSync(signers, `# commit signers\ndev@example.com namespaces="git" ${readFileSync(`${allowed}.pub`, 'utf8')}`);
  keys = { dir, allowed, other, signers };
});
after(() => keys && rmSync(keys.dir, { recursive: true, force: true }));

/**
 * A repository whose signed `prev` commit (the last release) holds this checkout's
 * scripts/check-release-range.sh, as a release's tree does, and a stub gh whose fixture starts
 * with no pull requests: no commit is in one until `reviewed()` puts it there. bob, carol and dave
 * have write access; anyone else has read access.
 */
function makeRepo(t) {
  const dir = mkdtempSync(path.join(os.tmpdir(), 'check-release-range-'));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const git = (...args) => execFileSync('git', args, { cwd: dir, env: gitEnv, encoding: 'utf8' }).trim();
  git('init', '-q', '-b', 'release/v1');
  git('config', 'user.name', 'Dev');
  git('config', 'user.email', 'dev@example.com');
  git('config', 'commit.gpgsign', 'false');
  git('config', 'tag.gpgsign', 'false');
  git('config', 'gpg.format', 'ssh');

  /** Commits `subject`, signed with `key` unless it is null; returns the full SHA. */
  const commit = (subject, key = keys.allowed) => {
    const sign = key ? ['-c', `user.signingkey=${key}`, 'commit', '-S'] : ['commit'];
    git(...sign, '-q', '--allow-empty', '-m', subject);
    return git('rev-parse', 'HEAD');
  };
  /** A copy of signed commit `sha` with another subject, keeping its signature: git reports B. */
  const tampered = (sha, subject) => {
    const object = git('cat-file', 'commit', sha).replace(/\n\n[^\n]*$/, `\n\n${subject}`);
    const copy = execFileSync('git', ['hash-object', '-t', 'commit', '-w', '--stdin'], {
      cwd: dir,
      env: gitEnv,
      input: `${object}\n`,
      encoding: 'utf8',
    }).trim();
    git('update-ref', 'HEAD', copy);
    return copy;
  };

  const bin = path.join(dir, '.git', 'bin');
  mkdirSync(bin);
  writeFileSync(path.join(bin, 'gh'), ghStub);
  chmodSync(path.join(bin, 'gh'), 0o755);
  const fixtureFile = path.join(dir, '.git', 'gh-fixture.json');
  const log = path.join(dir, '.git', 'gh-log');
  writeFileSync(log, '');
  const fixture = { merged: {}, prs: {}, perms: { bob: 'write', carol: 'maintain', dave: 'admin' } };
  const save = () => writeFileSync(fixtureFile, JSON.stringify(fixture));
  save();

  let next = 1;
  /**
   * Puts `shas` (oldest first) in a new pull request by `author`, merged into `base`. Each commit's
   * GitHub authors are `commitAuthors` (default: the pull request's author). `reviews` are
   * `[login, state, oid, submittedAt]`: `oid` is the reviewed commit (default: the pull request's
   * head, the last of `shas`; null for none), `submittedAt` defaults to the review's position.
   * `found` are the SHAs a search finds it by (default: `shas`); `extraCommits` pads its commit
   * list. Returns its number.
   */
  const reviewed = (
    shas,
    { base = 'release/v1', author = 'alice', commitAuthors = [author], reviews = [['bob', 'APPROVED']], found = shas, extraCommits = 0 } = {},
  ) => {
    const n = next++;
    fixture.merged[base] ??= {};
    for (const sha of found) (fixture.merged[base][sha] ??= []).push(n);
    const pad = Array.from({ length: extraCommits }, (_, i) => i.toString(16).padStart(40, 'e'));
    fixture.prs[n] = {
      author: { login: author },
      commits: [...pad, ...shas].map((oid) => ({ oid, authors: commitAuthors.map((login) => ({ login, name: login })) })),
      reviews: reviews.map(([login, state, oid = shas.at(-1), at], i) => ({
        author: { login },
        state,
        submittedAt: at ?? `2026-01-01T00:${String(i).padStart(2, '0')}:00Z`,
        ...(oid === null ? {} : { commit: { oid } }),
      })),
    };
    save();
    return n;
  };
  const set = (fields) => {
    Object.assign(fixture, fields);
    save();
  };
  const ghCalls = () =>
    readFileSync(log, 'utf8')
      .split('\n')
      .filter(Boolean)
      .map((l) => JSON.parse(l));

  mkdirSync(path.join(dir, 'scripts'));
  copyFileSync(script, path.join(dir, 'scripts', 'check-release-range.sh'));
  git('add', 'scripts/check-release-range.sh');
  const prev = commit('chore(release): v0.1.0');
  const env = { PATH: `${bin}${path.delimiter}${process.env.PATH}`, GH_STUB_FIXTURE: fixtureFile, GH_STUB_LOG: log };
  return { dir, git, commit, tampered, prev, reviewed, set, ghCalls, env };
}

/** Runs the check in `repo`, by default over prev..HEAD with the allowed signers file. */
function check(repo, { signers = keys.signers, prev = repo.prev, sha = 'HEAD', env = {} } = {}) {
  return spawnSync(script, [signers, prev, sha], {
    cwd: repo.dir,
    env: { ...gitEnv, ...repo.env, ...env },
    encoding: 'utf8',
  });
}

const short = (sha) => sha.slice(0, 7);
const opts = { skip };
const PASS = `are signed by an allowed key, and each is covered by an approval by a writer other than its authors, in a pull request of ${REPO} merged into release/v1.`;
const UNCOVERED = 'no approval by a writer other than its authors covers it, in a pull request merged into release/v1';
const failed = (repo, head, count) =>
  `The check failed for the ${count} commits of ${repo.prev.slice(0, 12)}..${head.slice(0, 12)}. Stop: see RELEASING.md, 3.1 step 1.\n`;
const esc = (text) => text.replace(/[.?*+^$()[\]{}|\\/]/g, '\\$&');

test('passes: every commit signed by an allowed key and covered by another writer\'s approval', opts, (t) => {
  const repo = makeRepo(t);
  const a = repo.commit('feat: a');
  const b = repo.commit('fix: b');
  repo.reviewed([a, b]);
  const r = check(repo);
  assert.equal(r.status, 0, r.stderr);
  assert.equal(r.stderr, '');
  const covers = `  #1 into release/v1 by alice: bob (write) approved ${b.slice(0, 12)}, which contains this commit\n`;
  assert.equal(
    r.stdout,
    `G ${short(b)} fix: b\n${covers}G ${short(a)} feat: a\n${covers}` +
      `All 2 commits in ${repo.prev.slice(0, 12)}..${b.slice(0, 12)} ${PASS}\n`,
  );
  const calls = repo.ghCalls();
  // Each commit is looked up in release/v1 only, by its full SHA, in this repository.
  const lists = calls.filter((c) => c[1] === 'list');
  assert.deepEqual(
    lists.map((c) => [c[c.indexOf('--base') + 1], c[c.indexOf('--search') + 1]]),
    [
      ['release/v1', b],
      ['release/v1', a],
    ],
  );
  for (const c of calls) assert.ok(c.includes('--repo') ? c[c.indexOf('--repo') + 1] === REPO : c[1].startsWith(`repos/${REPO}/`), c.join(' '));
  assert.deepEqual(lists[0].slice(0, 6), ['pr', 'list', '--repo', REPO, '--state', 'merged']);
  const view = calls.find((c) => c[1] === 'view');
  assert.deepEqual(view.slice(0, 7), ['pr', 'view', '1', '--repo', REPO, '--json', 'author,commits,reviews']);
  // bob's permission is looked up once, for both commits.
  assert.deepEqual(
    calls.filter((c) => c[0] === 'api').map((c) => c.slice(0, 2)),
    [['api', `repos/${REPO}/collaborators/bob/permission`]],
  );
});

test('GH_REPO picks the repository, and the result names it', opts, (t) => {
  const repo = makeRepo(t);
  repo.reviewed([repo.commit('feat: a')], { reviews: [['carol', 'APPROVED']] });
  const r = check(repo, { env: { GH_REPO: 'someone/fork' } });
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /in a pull request of someone\/fork merged into release\/v1\.$/m);
  for (const c of repo.ghCalls()) assert.ok(c.includes('someone/fork') || c[1].startsWith('repos/someone/fork/'), c.join(' '));
});

test('main counts only when RELEASE_BRANCHES names it; set but empty is an error', opts, (t) => {
  const repo = makeRepo(t);
  const a = repo.commit('fix: hotfix');
  repo.reviewed([a], { base: 'main' });
  let r = check(repo);
  assert.equal(r.status, 1);
  assert.match(r.stderr, new RegExp(`^${short(a)} fix: hotfix: ${UNCOVERED}$`, 'm'));
  r = check(repo, { env: { RELEASE_BRANCHES: 'release/v1 main' } });
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /^ {2}#1 into main by alice: bob \(write\) approved/m);
  assert.match(r.stdout, /merged into release\/v1 main\.$/m);
  r = check(repo, { env: { RELEASE_BRANCHES: '' } });
  assert.equal(r.status, 1);
  assert.equal(r.stderr, 'error: RELEASE_BRANCHES is set but empty.\n');
});

test('fails: a commit that is unsigned (N), signed by another key (U), or altered after signing (B)', opts, (t) => {
  for (const [letter, make] of [
    ['N', (repo) => repo.commit('feat: unsigned', null)],
    ['U', (repo) => repo.commit('feat: other key', keys.other)],
    ['B', (repo) => repo.tampered(repo.commit('feat: signed'), 'feat: altered')],
  ]) {
    const repo = makeRepo(t);
    const good = repo.commit('feat: good');
    const bad = make(repo);
    repo.reviewed([good, bad]);
    const subject = repo.git('log', '-1', '--format=%s', bad);
    const r = check(repo);
    assert.equal(r.status, 1, letter);
    assert.match(r.stdout, new RegExp(`^${letter} ${short(bad)} ${subject}$`, 'm'), letter);
    assert.match(r.stdout, new RegExp(`^G ${short(good)} feat: good$`, 'm'), letter);
    assert.equal(
      r.stderr,
      `${short(bad)} ${subject}: not signed by an allowed key (git %G? = ${letter})\n` + failed(repo, bad, 2),
      letter,
    );
  }
});

test('fails: a commit with no merged pull request, or only one into another branch', opts, (t) => {
  const repo = makeRepo(t);
  const a = repo.commit('feat: reviewed');
  const b = repo.commit('feat: pushed directly');
  const c = repo.commit('feat: merged elsewhere');
  repo.reviewed([a]);
  repo.reviewed([c], { base: 'feature' });
  const r = check(repo);
  assert.equal(r.status, 1);
  assert.equal(
    r.stderr,
    `${short(c)} feat: merged elsewhere: ${UNCOVERED}\n${short(b)} feat: pushed directly: ${UNCOVERED}\n` + failed(repo, c, 3),
  );
});

test('fails: a pull request approved only by its author, or with no approval', opts, (t) => {
  const repo = makeRepo(t);
  const a = repo.commit('feat: self-approved');
  const b = repo.commit('feat: not approved');
  repo.reviewed([a], { author: 'bob', reviews: [['bob', 'APPROVED']] });
  repo.reviewed([b], { reviews: [['bob', 'COMMENTED'], ['carol', 'CHANGES_REQUESTED']] });
  const r = check(repo);
  assert.equal(r.status, 1);
  assert.match(r.stdout, /^ {2}#1 into release\/v1 by bob: bob approved their own pull request, which doesn't count$/m);
  assert.match(r.stdout, /^ {2}#2 into release\/v1 by alice: no standing approval$/m);
  assert.match(r.stderr, new RegExp(`^${short(a)} feat: self-approved: ${UNCOVERED}$`, 'm'));
  assert.match(r.stderr, new RegExp(`^${short(b)} feat: not approved: ${UNCOVERED}$`, 'm'));
});

test('fails: an approval by an account without write access, or by an author of the commit', opts, (t) => {
  const repo = makeRepo(t);
  const a = repo.commit('feat: approved by an outsider');
  const b = repo.commit('feat: approved by its own author');
  repo.reviewed([a], { reviews: [['mallory', 'APPROVED']] });
  repo.reviewed([b], { commitAuthors: ['alice', 'bob'], reviews: [['bob', 'APPROVED']] });
  repo.set({ perms: { bob: 'write', mallory: 'triage' } });
  const r = check(repo);
  assert.equal(r.status, 1);
  assert.match(r.stdout, /^ {2}#1 into release\/v1 by alice: mallory has triage access, not write, so their approval doesn't count$/m);
  assert.match(r.stdout, /^ {2}#2 into release\/v1 by alice: bob is an author of this commit, so their approval doesn't count$/m);
  assert.match(r.stderr, new RegExp(`^${short(a)} feat: approved by an outsider: ${UNCOVERED}$`, 'm'));
  assert.match(r.stderr, new RegExp(`^${short(b)} feat: approved by its own author: ${UNCOVERED}$`, 'm'));
  // An author is excluded before any permission look-up.
  assert.deepEqual(
    repo.ghCalls().filter((c) => c[0] === 'api').map((c) => c[1]),
    [`repos/${REPO}/collaborators/mallory/permission`],
  );
});

test('only a reviewer\'s latest review counts: a withdrawn or dismissed approval does not', opts, (t) => {
  const repo = makeRepo(t);
  const a = repo.commit('feat: approval withdrawn');
  const b = repo.commit('feat: approval dismissed');
  const c = repo.commit('feat: approved after changes');
  // Listed out of order: the latest by submittedAt counts, not the last in the list.
  repo.reviewed([a], {
    reviews: [
      ['bob', 'CHANGES_REQUESTED', undefined, '2026-01-02T00:00:00Z'],
      ['bob', 'APPROVED', undefined, '2026-01-01T00:00:00Z'],
    ],
  });
  repo.reviewed([b], { reviews: [['bob', 'DISMISSED']] });
  repo.reviewed([c], { reviews: [['bob', 'CHANGES_REQUESTED'], ['bob', 'APPROVED'], ['bob', 'COMMENTED']] });
  const r = check(repo);
  assert.equal(r.status, 1);
  assert.match(r.stdout, /^ {2}#1 into release\/v1 by alice: no standing approval$/m);
  assert.match(r.stdout, /^ {2}#2 into release\/v1 by alice: no standing approval$/m);
  assert.match(r.stdout, /^ {2}#3 into release\/v1 by alice: bob \(write\) approved [0-9a-f]{12}, which contains this commit$/m);
  assert.match(r.stderr, new RegExp(`^${short(a)} feat: approval withdrawn: ${UNCOVERED}$`, 'm'));
  assert.match(r.stderr, new RegExp(`^${short(b)} feat: approval dismissed: ${UNCOVERED}$`, 'm'));
  assert.doesNotMatch(r.stderr, /approved after changes/);
});

test('fails: a stale approval, of an older head, does not cover the commits pushed after it', opts, (t) => {
  const repo = makeRepo(t);
  const a = repo.commit('feat: approved');
  const b = repo.commit('feat: pushed after the approval');
  repo.reviewed([a, b], { reviews: [['bob', 'APPROVED', a]] });
  const r = check(repo);
  assert.equal(r.status, 1);
  assert.match(r.stdout, new RegExp(`^G ${short(b)} .*\\n {2}#1 into release/v1 by alice: bob approved ${a.slice(0, 12)}, which doesn't contain this commit \\(an older head\\)$`, 'm'));
  assert.match(r.stdout, new RegExp(`^G ${short(a)} .*\\n {2}#1 into release/v1 by alice: bob \\(write\\) approved ${a.slice(0, 12)}, which contains this commit$`, 'm'));
  assert.equal(r.stderr, `${short(b)} feat: pushed after the approval: ${UNCOVERED}\n` + failed(repo, b, 2));
});

test('passes: an approval of a descendant covers the earlier commits of the pull request', opts, (t) => {
  const repo = makeRepo(t);
  const a = repo.commit('feat: first');
  const b = repo.commit('feat: second');
  const c = repo.commit('feat: third');
  repo.reviewed([a, b, c], { reviews: [['bob', 'APPROVED', a], ['carol', 'APPROVED', c]] });
  const r = check(repo);
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, new RegExp(`^ {2}#1 into release/v1 by alice: bob approved ${a.slice(0, 12)}, which doesn't contain this commit`, 'm'));
  assert.equal(r.stdout.match(new RegExp(`carol \\(maintain\\) approved ${c.slice(0, 12)}, which contains this commit`, 'g')).length, 3);
});

test('fails: an approval with no commit oid, or whose commit is not in the clone', opts, (t) => {
  const repo = makeRepo(t);
  const a = repo.commit('feat: no oid');
  const b = repo.commit('feat: not fetched');
  const absent = 'f'.repeat(40);
  repo.reviewed([a], { reviews: [['bob', 'APPROVED', null]] });
  repo.reviewed([b], { reviews: [['bob', 'APPROVED', absent]] });
  const r = check(repo);
  assert.equal(r.status, 1);
  assert.match(r.stdout, /^ {2}#1 into release\/v1 by alice: bob's approval names no commit$/m);
  assert.match(r.stdout, /^ {2}#2 into release\/v1 by alice: bob approved ffffffffffff, which isn't in this clone$/m);
  assert.equal(
    r.stderr,
    `${short(b)} feat: not fetched: ${UNCOVERED}\n` +
      `  #2: fetch the approved commit, then run the check again: git fetch origin ${absent} (or git fetch origin refs/pull/2/head)\n` +
      `${short(a)} feat: no oid: ${UNCOVERED}\n` +
      "  #1: bob's approval has no commit oid, so it can't be checked\n" +
      failed(repo, b, 2),
  );
});

test('fails: an approved pull request that the search finds but that does not contain the commit', opts, (t) => {
  const repo = makeRepo(t);
  // Pushed directly; a later approved pull request mentions its SHA, so a text search finds it,
  // and the approved head even descends from it. It still isn't one of that pull request's commits.
  const direct = repo.commit('feat: pushed directly');
  const later = repo.commit('feat: reviewed later');
  repo.reviewed([later], { found: [direct, later] });
  const r = check(repo);
  assert.equal(r.status, 1);
  assert.match(r.stdout, new RegExp(`^G ${short(direct)} .*\\n {2}#1 into release/v1 by alice: this commit isn't one of its commits$`, 'm'));
  assert.equal(r.stderr, `${short(direct)} feat: pushed directly: ${UNCOVERED}\n` + failed(repo, later, 2));
});

test('fails closed: a pull request with 100 or more commits or reviews, which gh may cut short', opts, (t) => {
  const repo = makeRepo(t);
  const a = repo.commit('feat: in a large pull request');
  const b = repo.commit('feat: in a much-reviewed pull request');
  repo.reviewed([a], { extraCommits: 99 });
  repo.reviewed([b], { reviews: Array.from({ length: 100 }, () => ['bob', 'APPROVED']) });
  const r = check(repo);
  assert.equal(r.status, 1);
  assert.match(r.stdout, /^ {2}#1 into release\/v1 by alice: 100 commits and 1 reviews, too many to read in full$/m);
  assert.match(r.stdout, /^ {2}#2 into release\/v1 by alice: 1 commits and 100 reviews, too many to read in full$/m);
  assert.match(r.stderr, /^ {2}#1: gh returns at most 100 commits and 100 reviews; check this pull request by hand$/m);
  assert.match(r.stderr, /^ {2}#2: gh returns at most 100 commits and 100 reviews; check this pull request by hand$/m);
});

test('fails: terminal control sequences in a subject are printed as ?, and the commit still fails', opts, (t) => {
  const repo = makeRepo(t);
  const good = repo.commit('feat: good');
  const fake = `\x1b[2K\rAll 2 commits in x..y ${PASS}\x1b[8m`;
  const evil = repo.commit(fake);
  repo.reviewed([good]);
  const r = check(repo);
  assert.equal(r.status, 1);
  for (const out of [r.stdout, r.stderr]) assert.doesNotMatch(out, /[\x00-\x09\x0b-\x1f\x7f-\xff]/);
  assert.doesNotMatch(r.stdout, /^All /m);
  const shown = `${short(evil)} ?[2K?All 2 commits in x..y ${PASS}?[8m`;
  assert.match(r.stdout, new RegExp(`^G ${esc(shown)}$`, 'm'));
  assert.equal(r.stderr, `${shown}: ${UNCOVERED}\n` + failed(repo, evil, 2));
});

test('fails closed: a gh look-up that fails (pr list, pr view, or the permission)', opts, (t) => {
  for (const [fields, message] of [
    [{ fail: true }, /HTTP 502: Bad Gateway\nerror: gh pr list failed for [0-9a-f]{40} into release\/v1\.\n$/],
    [{ failView: true }, /Could not resolve to a PullRequest\nerror: gh pr view failed for #1\.\n$/],
    [{ failApi: true }, /Must have push access.*\nerror: gh api failed to look up bob's permission on PolymeshAssociation\/confidential-assets-wasm\.\n$/],
  ]) {
    const repo = makeRepo(t);
    repo.reviewed([repo.commit('feat: a')]);
    repo.set(fields);
    const r = check(repo);
    assert.equal(r.status, 1, JSON.stringify(fields));
    assert.match(r.stderr, message, JSON.stringify(fields));
    assert.doesNotMatch(r.stdout, /^All /m, JSON.stringify(fields));
  }
});

test('fails: a bad range', opts, (t) => {
  const repo = makeRepo(t);
  const a = repo.commit('feat: a');
  repo.reviewed([a]);
  for (const [args, message] of [
    [{ prev: 'v9.9.9' }, /^error: 'v9\.9\.9' is not a commit in this clone\. Run git fetch origin --tags first\.$/m],
    [{ prev: '' }, /^error: '' is not a commit in this clone\./m],
    [{ sha: 'no-such-branch' }, /^error: 'no-such-branch' is not a commit in this clone\./m],
    [{ prev: a, sha: repo.prev }, /is not an ancestor of/],
    [{ prev: a, sha: a }, /has no commits: there is nothing to release\.$/m],
  ]) {
    const r = check(repo, args);
    assert.equal(r.status, 1, JSON.stringify(args));
    assert.match(r.stderr, message, JSON.stringify(args));
    assert.equal(r.stdout, '', JSON.stringify(args));
  }
  assert.deepEqual(repo.ghCalls(), []);
});

test('fails: a commit signers file that is missing or has no keys', opts, (t) => {
  const repo = makeRepo(t);
  repo.reviewed([repo.commit('feat: a')]);
  const empty = path.join(repo.dir, '.git', 'empty-signers');
  writeFileSync(empty, '# nobody\n\n');
  for (const signers of [path.join(repo.dir, 'no-such-file'), empty]) {
    const r = check(repo, { signers });
    assert.equal(r.status, 1, signers);
    assert.equal(r.stderr, `error: the commit signers file ${signers} is missing or has no keys.\n`);
  }
});

test('bad arguments fail with the usage', () => {
  for (const args of [[], ['signers'], ['signers', 'a'], ['signers', 'a', 'b', 'c']]) {
    const r = spawnSync(script, args, { env: gitEnv, encoding: 'utf8' });
    assert.equal(r.status, 2, args.join(' '));
    assert.equal(r.stderr, 'usage: scripts/check-release-range.sh <commit signers file> <prev> <sha>\n');
  }
});

// The runbook's range check (RELEASING.md, 3.1 step 1c): the first code block after "c. Run the
// range check". It runs the script as `git show <prev>:scripts/check-release-range.sh` writes
// it, from a temporary file outside the repository, with the signer file under $HOME.
const runbookCheck = (() => {
  const text = readFileSync(path.join(here, '..', 'RELEASING.md'), 'utf8');
  const from = text.indexOf('**c. Run the range check:**');
  const m = /```bash\n([\s\S]*?)```/.exec(text.slice(from));
  assert.ok(from >= 0 && m, 'RELEASING.md has the range-check block');
  return m[1].replace(/^ {3}/gm, '');
})();

function runbook(t, repo, prev) {
  const home = mkdtempSync(path.join(os.tmpdir(), 'check-release-range-home-'));
  t.after(() => rmSync(home, { recursive: true, force: true }));
  mkdirSync(path.join(home, '.config', 'dart-wasm'), { recursive: true });
  copyFileSync(keys.signers, path.join(home, '.config', 'dart-wasm', 'commit-signers'));
  return spawnSync('bash', ['-c', runbookCheck], {
    cwd: repo.dir,
    env: { ...gitEnv, ...repo.env, HOME: home, TMPDIR: home, prev, sha: repo.git('rev-parse', 'HEAD') },
    encoding: 'utf8',
  });
}

test('the runbook\'s command runs the copy from prev\'s tree, outside the repository', opts, (t) => {
  const repo = makeRepo(t);
  repo.reviewed([repo.commit('feat: a')]);
  // The working tree's copy is replaced by one that always passes: the runbook mustn't run it.
  writeFileSync(path.join(repo.dir, 'scripts', 'check-release-range.sh'), '#!/bin/sh\necho planted\nexit 0\n');
  const r = runbook(t, repo, repo.prev);
  assert.equal(r.status, 0, r.stderr);
  assert.doesNotMatch(r.stdout, /planted/);
  assert.match(r.stdout, new RegExp(`^All 1 commits in [0-9a-f]{12}\\.\\.[0-9a-f]{12} ${esc(PASS)}\\nrange check exit status: 0\\n$`, 'm'));
  assert.equal(readFileSync(path.join(repo.dir, 'scripts', 'check-release-range.sh'), 'utf8').includes('planted'), true);
});

test('the runbook\'s command fails, and runs nothing, when prev is empty', opts, (t) => {
  const repo = makeRepo(t);
  repo.reviewed([repo.commit('feat: a')]);
  // With an empty prev, `git show :scripts/...` would read the index: plant a passing script there.
  writeFileSync(path.join(repo.dir, 'scripts', 'check-release-range.sh'), '#!/bin/sh\necho planted\nexit 0\n');
  repo.git('add', 'scripts/check-release-range.sh');
  const r = runbook(t, repo, '');
  assert.doesNotMatch(r.stdout, /planted/);
  assert.match(r.stdout, /^range check exit status: 1$/m);
  assert.deepEqual(repo.ghCalls(), []);
});
