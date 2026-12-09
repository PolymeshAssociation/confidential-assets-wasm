#!/usr/bin/env node
// Tests for check-release-range.mjs (the maintainer's local range check).
//
// - `verdict` is called on plain objects: pull requests in the JSON shape that
//   `gh pr view --json author,commits,reviews` prints, and stub look-ups. The shape is the one in
//   check-release-range.fixtures/, which holds gh's real output for this repository's pull request
//   #1 (emails and names replaced), and the permission look-up's real output.
// - The end-to-end tests run the script in throwaway git repositories in the system temp
//   directory, with commits signed by throwaway SSH keys and a stub `gh` on PATH that serves
//   fixture JSON. Three of them run the runbook's own command (RELEASING.md, 2.1 step 1c).
//
//   node --test scripts/check-release-range.test.mjs     (or: npm run test:release)
//
// Needs git and ssh-keygen; the end-to-end tests are skipped without ssh-keygen, except when CI
// is set, where that is a failure. Uses node:test; no npm dependencies.

import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { chmodSync, copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { after, before, test } from 'node:test';
import { fileURLToPath } from 'node:url';

import { verdict } from './check-release-range.mjs';

const here = path.dirname(fileURLToPath(import.meta.url));
const script = path.join(here, 'check-release-range.mjs');
const REPO = 'PolymeshAssociation/confidential-assets-wasm';

const sha = (n) => n.toString(16).padStart(40, '0');
const A = sha(0xa);
const B = sha(0xb);
const C = sha(0xc);

/**
 * A pull request as `gh pr view --json author,commits,reviews` prints it. `commits` are
 * `[oid, ...authorLogins]` (default author: the pull request's); `reviews` are
 * `[login, state, oid, submittedAt]`, with `oid` defaulting to the head (the last commit) and
 * `submittedAt` to the review's position. gh prints a deleted account as an empty login, and a
 * review with no commit as an empty oid.
 */
function ghView({ author = 'alice', commits = [[A]], reviews = [['bob', 'APPROVED']] } = {}) {
  const head = commits.at(-1)[0];
  return {
    author: { id: `U_${author}`, is_bot: false, login: author, name: author },
    commits: commits.map(([oid, ...logins]) => ({
      authoredDate: '2026-01-01T00:00:00Z',
      authors: (logins.length ? logins : [author]).map((login) => ({ email: `${login}@example.com`, id: `U_${login}`, login, name: login })),
      committedDate: '2026-01-01T00:00:00Z',
      messageBody: '',
      messageHeadline: `commit ${oid.slice(0, 7)}`,
      oid,
    })),
    reviews: reviews.map(([login, state, oid = head, at], i) => ({
      id: `PRR_${i}`,
      author: { login },
      authorAssociation: 'MEMBER',
      body: '',
      submittedAt: at ?? `2026-01-01T00:${String(i).padStart(2, '0')}:00Z`,
      includesCreatedEdit: false,
      reactionGroups: [],
      state,
      commit: { oid },
    })),
  };
}

/**
 * Look-ups that record their calls. `perms` maps logins to GitHub's permission value (default
 * `read`, as GitHub returns for an outside account); `ancestry` maps `<commit> <oid>` to its answer
 * (default: 'contains' when the oid is the commit or later in A, B, C order, else 'older').
 */
function lookups({ perms = { bob: 'write', carol: 'admin' }, ancestry = {} } = {}) {
  const calls = [];
  return {
    calls,
    permission(login) {
      calls.push(['permission', login]);
      return perms[login] ?? 'read';
    },
    ancestry(commit, oid) {
      calls.push(['ancestry', commit, oid]);
      return ancestry[`${commit} ${oid}`] ?? (oid >= commit ? 'contains' : 'older');
    },
  };
}

const judge = (commit, views, lookup = lookups(), signature = 'G') =>
  verdict({ sha: commit, signature }, views.map((view, i) => ({ number: i + 1, branch: 'release/v1', view })), lookup);
const codes = (v) => v.reasons.map((r) => r.code);

test('verdict: another writer\'s approval of the head covers every commit of the pull request', () => {
  const view = ghView({ commits: [[A], [B]] });
  for (const commit of [A, B]) {
    const v = judge(commit, [view]);
    assert.equal(v.ok, true);
    assert.deepEqual(v.reasons, [
      { code: 'covers', pr: 1, branch: 'release/v1', author: 'alice', login: 'bob', permission: 'write', oid: B },
    ]);
  }
});

test('verdict: a commit that isn\'t signed by an allowed key fails, covered or not', () => {
  for (const signature of ['N', 'U', 'B', 'E', 'X', 'Y', 'R']) {
    const v = judge(A, [ghView()], lookups(), signature);
    assert.equal(v.ok, false, signature);
    assert.deepEqual(codes(v), ['unsigned', 'covers'], signature);
    assert.equal(v.reasons[0].signature, signature);
  }
});

test('verdict: no pull request, or one the commit isn\'t in, leaves it uncovered', () => {
  assert.deepEqual(codes(judge(A, [])), ['uncovered']);
  // A search finds a pull request that mentions the SHA; the commit still isn't one of its own.
  const v = judge(A, [ghView({ commits: [[B]] })]);
  assert.equal(v.ok, false);
  assert.deepEqual(codes(v), ['not-in-pr', 'uncovered']);
});

test('verdict: only each reviewer\'s latest review that isn\'t a comment counts', () => {
  const cases = [
    // Listed out of order: the latest by submittedAt counts, not the last in the list.
    [[['bob', 'CHANGES_REQUESTED', A, '2026-01-02T00:00:00Z'], ['bob', 'APPROVED', A, '2026-01-01T00:00:00Z']], ['no-approval', 'uncovered']],
    [[['bob', 'APPROVED'], ['bob', 'DISMISSED']], ['no-approval', 'uncovered']],
    [[['bob', 'COMMENTED'], ['carol', 'CHANGES_REQUESTED']], ['no-approval', 'uncovered']],
    [[['bob', 'CHANGES_REQUESTED'], ['bob', 'APPROVED'], ['bob', 'COMMENTED'], ['bob', 'PENDING']], ['covers']],
  ];
  for (const [reviews, expected] of cases) {
    assert.deepEqual(codes(judge(A, [ghView({ reviews })])), expected, JSON.stringify(reviews));
  }
});

test('verdict: an approval by the pull request\'s author or a commit\'s author doesn\'t count, and needs no look-up', () => {
  const lookup = lookups();
  const v = judge(A, [ghView({ author: 'bob' }), ghView({ commits: [[A, 'alice', 'Carol']], reviews: [['carol', 'APPROVED']] })], lookup);
  assert.equal(v.ok, false);
  assert.deepEqual(codes(v), ['self-approval', 'commit-author', 'uncovered']);
  // Logins are compared without case, as GitHub does.
  assert.deepEqual(codes(judge(A, [ghView({ author: 'Bob' })])), ['self-approval', 'uncovered']);
  assert.deepEqual(lookup.calls, []);
});

test('verdict: an approval counts only from a user login with write access', () => {
  // GitHub's `permission` values: the maintain role reads as write, and triage as read.
  const lookup = lookups({ perms: { bob: 'write', carol: 'admin', dave: 'read', erin: 'none' } });
  for (const [login, code] of [['bob', 'covers'], ['carol', 'covers'], ['dave', 'not-writer'], ['erin', 'not-writer'], ['zed', 'not-writer']]) {
    const v = judge(A, [ghView({ reviews: [[login, 'APPROVED']] })], lookup);
    assert.equal(v.reasons[0].code, code, login);
    assert.equal(v.ok, code === 'covers', login);
  }
  // Not a login: never looked up (it would be part of the API path).
  const v = judge(A, [ghView({ reviews: [['x/../../y', 'APPROVED'], ['app[bot]', 'APPROVED']] })], lookup);
  assert.deepEqual(codes(v), ['bad-login', 'bad-login', 'uncovered']);
  assert.ok(!lookup.calls.some(([, login]) => login.includes('/') || login.includes('[')));
});

test('verdict: reviews by deleted accounts are skipped; a deleted author doesn\'t block an approval', () => {
  const lookup = lookups();
  const view = ghView({ reviews: [['', 'APPROVED'], ['bob', 'APPROVED']] });
  view.reviews.push({ ...view.reviews[0], author: null });
  view.author = { login: '' };
  const v = judge(A, [view], lookup);
  assert.equal(v.ok, true);
  assert.deepEqual(codes(v), ['covers']);
  assert.equal(v.reasons[0].author, null);
  assert.deepEqual(lookup.calls.filter(([kind]) => kind === 'permission'), [['permission', 'bob']]);
});

test('verdict: the approval must be of the commit or a descendant that is in the clone', () => {
  // bob approved A, then B was pushed: A is covered, B isn't. carol approved C, which contains
  // both.
  const stale = ghView({ commits: [[A], [B]], reviews: [['bob', 'APPROVED', A]] });
  assert.deepEqual(codes(judge(A, [stale])), ['covers']);
  assert.deepEqual(codes(judge(B, [stale])), ['stale-head', 'uncovered']);
  const both = ghView({ commits: [[A], [B], [C]], reviews: [['bob', 'APPROVED', A], ['carol', 'APPROVED', C]] });
  assert.deepEqual(codes(judge(B, [both])), ['stale-head', 'covers']);
  assert.equal(judge(B, [both]).ok, true);

  const missing = lookups({ ancestry: { [`${A} ${C}`]: 'missing' } });
  assert.deepEqual(codes(judge(A, [ghView({ reviews: [['bob', 'APPROVED', C]] })], missing)), ['not-fetched', 'uncovered']);
  // gh prints a review with no commit as an empty oid; GitHub's API as null.
  const noOid = ghView({ reviews: [['bob', 'APPROVED', '']] });
  assert.deepEqual(codes(judge(A, [noOid])), ['no-oid', 'uncovered']);
  noOid.reviews[0].commit = null;
  assert.deepEqual(codes(judge(A, [noOid])), ['no-oid', 'uncovered']);
});

test('verdict: a pull request with 100 or more commits or reviews doesn\'t count', () => {
  const pad = Array.from({ length: 99 }, (_, i) => [sha(0x1000 + i)]);
  const bigCommits = judge(A, [ghView({ commits: [...pad, [A]] })]);
  assert.deepEqual(bigCommits.reasons[0], { code: 'too-large', pr: 1, branch: 'release/v1', author: 'alice', commits: 100, reviews: 1 });
  const bigReviews = judge(A, [ghView({ reviews: Array.from({ length: 100 }, () => ['bob', 'APPROVED']) })]);
  assert.deepEqual(codes(bigReviews), ['too-large', 'uncovered']);
  assert.equal(codes(judge(A, [ghView({ commits: [...pad.slice(1), [A]] })]))[0], 'covers');
});

test('verdict: gh\'s real output for a rebase-merged pull request whose approval is of an older head', () => {
  const fixtures = path.join(here, 'check-release-range.fixtures');
  const view = JSON.parse(readFileSync(path.join(fixtures, 'pr-view-1.json'), 'utf8'));
  const perms = JSON.parse(readFileSync(path.join(fixtures, 'permissions.json'), 'utf8'));
  const approved = '71db3c2979a5cd0a2dc547e92ba13909eef90cda';
  // Neopallium (admin) approved 71db3c2, a head that was then rebased away: it isn't an ancestor
  // of the merged commits (checked with git in a clone that fetched it).
  const lookup = (ancestry) => ({ permission: (login) => perms[login].permission, ancestry: () => ancestry });
  const at = { pr: 1, branch: 'main', author: 'F-OBrien', login: 'Neopallium' };
  const real = (commit, ancestry) => verdict({ sha: commit, signature: 'G' }, [{ number: 1, branch: 'main', view }], lookup(ancestry));
  for (const ancestry of ['older', 'missing']) {
    assert.deepEqual(real('d83ec4426c240dc929e54442dcddf409adb18237', ancestry), {
      ok: false,
      reasons: [{ code: ancestry === 'older' ? 'stale-head' : 'not-fetched', ...at, permission: 'admin', oid: approved }, { code: 'uncovered' }],
    });
  }
  for (const commit of ['49701fb53a9bd1218cdde8456d7aa3dd810bb8a5', '6ca5358afc4dfcefecbd0dc0e1b3d370c8c1e46f']) {
    assert.deepEqual(codes(real(commit, 'contains')), ['commit-author', 'uncovered']);
  }
  assert.equal(perms.octocat.permission, 'read');
});

test('verdict: a pull request that isn\'t gh\'s shape throws', () => {
  const broken = [
    (v) => delete v.commits,
    (v) => (v.reviews = {}),
    (v) => (v.author = 'alice'),
    (v) => delete v.author,
    (v) => (v.commits[0].oid = 1),
    (v) => delete v.commits[0].authors,
    (v) => (v.reviews[0].state = null),
    (v) => (v.reviews[0].submittedAt = 'yesterday'),
    (v) => (v.reviews[0].commit = { oid: 7 }),
  ];
  for (const breakIt of broken) {
    const view = ghView();
    breakIt(view);
    assert.throws(() => judge(A, [view]), /^Error: unexpected gh pr view output for #1\.$/, breakIt.toString());
  }
});

// End to end: git, ssh-keygen and a stub gh.

const gitEnv = { ...process.env, GIT_CONFIG_GLOBAL: os.devNull, GIT_CONFIG_NOSYSTEM: '1' };
delete gitEnv.GH_REPO;
delete gitEnv.RELEASE_BRANCHES;
const noKeygen = spawnSync('ssh-keygen', ['-?'], { encoding: 'utf8' }).error;
if (noKeygen && process.env.CI) throw new Error('ssh-keygen is required when CI is set: the end-to-end tests would be skipped.');
const opts = { skip: noKeygen ? 'ssh-keygen is not available' : false };

// A stub gh serving the fixture: `pr list` the pull requests for --base and --search, `pr view`
// the pull request's JSON, `api repos/<repo>/collaborators/<login>/permission` the login's
// permission (default `read`). Every call's arguments are appended to $GH_STUB_LOG. `fail` in the
// fixture names a command (`list`, `view`, `api`) that fails; `garble` one that prints non-JSON.
const ghStub = `#!/usr/bin/env node
const { appendFileSync, readFileSync } = require('node:fs');
const args = process.argv.slice(2);
appendFileSync(process.env.GH_STUB_LOG, JSON.stringify(args) + '\\n');
const fx = JSON.parse(readFileSync(process.env.GH_STUB_FIXTURE, 'utf8'));
const command = args[0] === 'api' ? 'api' : args[1];
if (fx.fail === command) { process.stderr.write('HTTP 502: Bad Gateway\\n'); process.exit(1); }
if (fx.garble === command) { process.stdout.write('<html>\\n'); process.exit(0); }
const opt = (name) => args[args.indexOf(name) + 1];
let json;
if (command === 'list') {
  json = ((fx.merged[opt('--base')] || {})[opt('--search')] || []).map((number) => ({ number }));
} else if (command === 'view') {
  json = fx.prs[args[2]];
} else {
  const login = /^repos\\/[^/]+\\/[^/]+\\/collaborators\\/([^/]+)\\/permission$/.exec(args[1])[1];
  const permission = fx.perms[login] || 'read';
  json = { permission, role_name: permission, user: { login } };
}
process.stdout.write(JSON.stringify(json) + '\\n');
`;

// Two throwaway keys: `allowed` is in the commit signers file, `other` isn't.
let keys;
before(() => {
  if (noKeygen) return;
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
 * scripts/check-release-range.mjs, as a release's tree does, and a stub gh whose fixture starts
 * with no pull requests. bob has write access and carol admin; anyone else has read access.
 */
function makeRepo(t) {
  const dir = mkdtempSync(path.join(os.tmpdir(), 'check-release-range-'));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const git = (...args) => execFileSync('git', args, { cwd: dir, env: gitEnv, encoding: 'utf8' }).trim();
  git('init', '-q', '-b', 'release/v1');
  git('config', 'user.name', 'Dev');
  git('config', 'user.email', 'dev@example.com');
  git('config', 'commit.gpgsign', 'false');
  git('config', 'gpg.format', 'ssh');

  /** Commits `subject`, signed with `key` unless it is null; returns the full SHA. */
  const commit = (subject, key = keys.allowed) => {
    const sign = key ? ['-c', `user.signingkey=${key}`, 'commit', '-S'] : ['commit'];
    git(...sign, '-q', '--allow-empty', '-m', subject);
    return git('rev-parse', 'HEAD');
  };
  /** A copy of signed commit `sha` with another subject, keeping its signature: git reports B. */
  const tampered = (signed, subject) => {
    const object = git('cat-file', 'commit', signed).replace(/\n\n[^\n]*$/, `\n\n${subject}`);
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
  const fixture = { merged: {}, prs: {}, perms: { bob: 'write', carol: 'admin' } };
  const save = () => writeFileSync(fixtureFile, JSON.stringify(fixture));
  save();

  let next = 1;
  /** Puts `shas` (oldest first) in a new pull request merged into `base`; see ghView. */
  const reviewed = (shas, { base = 'release/v1', ...view } = {}) => {
    const n = next++;
    fixture.merged[base] ??= {};
    for (const s of shas) (fixture.merged[base][s] ??= []).push(n);
    fixture.prs[n] = ghView({ commits: shas.map((s) => [s]), ...view });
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
  copyFileSync(script, path.join(dir, 'scripts', 'check-release-range.mjs'));
  git('add', 'scripts/check-release-range.mjs');
  const prev = commit('chore(release): v1.0.0-beta.1');
  const env = { PATH: `${bin}${path.delimiter}${process.env.PATH}`, GH_STUB_FIXTURE: fixtureFile, GH_STUB_LOG: log };
  return { dir, git, commit, tampered, prev, reviewed, set, ghCalls, env };
}

/** Runs the check in `repo`, by default over prev..HEAD with the allowed signers file. */
function check(repo, { signers = keys.signers, prev = repo.prev, sha: head = 'HEAD', env = {} } = {}) {
  return spawnSync(process.execPath, [script, signers, prev, head], {
    cwd: repo.dir,
    env: { ...gitEnv, ...repo.env, ...env },
    encoding: 'utf8',
  });
}

const PASSED = /^All \d+ commits in [0-9a-f]{12}\.\.[0-9a-f]{12} are signed by an allowed key, .* in a pull request of (\S+) merged into (.+)\.$/m;

test('passes: every commit signed and covered; each look-up is made once, in this repository', opts, (t) => {
  const repo = makeRepo(t);
  const a = repo.commit('feat: a');
  const b = repo.commit('fix: b');
  repo.reviewed([a, b]);
  const r = check(repo);
  assert.equal(r.status, 0, r.stderr);
  assert.equal(r.stderr, '');
  assert.deepEqual(PASSED.exec(r.stdout).slice(1), [REPO, 'release/v1']);
  assert.match(r.stdout, new RegExp(`^G ${b.slice(0, 7)} fix: b\\n {2}#1 into release/v1 by alice: bob \\(write\\) approved ${b.slice(0, 12)}`, 'm'));
  const calls = repo.ghCalls();
  assert.deepEqual(calls, [
    ['pr', 'list', '--repo', REPO, '--state', 'merged', '--base', 'release/v1', '--search', b, '--json', 'number'],
    ['pr', 'view', '1', '--repo', REPO, '--json', 'author,commits,reviews'],
    ['api', `repos/${REPO}/collaborators/bob/permission`],
    ['pr', 'list', '--repo', REPO, '--state', 'merged', '--base', 'release/v1', '--search', a, '--json', 'number'],
  ]);
});

test('merge commits are in the range, and are checked like any other commit', opts, (t) => {
  const repo = makeRepo(t);
  repo.git('switch', '-q', '-c', 'topic');
  const side = repo.commit('feat: on a branch');
  repo.git('switch', '-q', 'release/v1');
  const main = repo.commit('fix: on release/v1');
  repo.git('-c', `user.signingkey=${keys.allowed}`, 'merge', '-q', '--no-ff', '-S', '-m', 'Merge topic into release/v1', 'topic');
  const merge = repo.git('rev-parse', 'HEAD');
  repo.reviewed([side, main, merge]);
  const r = check(repo);
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, new RegExp(`^G ${merge.slice(0, 7)} Merge topic into release/v1$`, 'm'));
  assert.match(r.stdout, /^All 3 commits in /m);
  // Unreviewed, the merge commit alone fails the check.
  const unreviewed = makeRepo(t);
  unreviewed.git('switch', '-q', '-c', 'topic');
  const a = unreviewed.commit('feat: a');
  unreviewed.git('switch', '-q', 'release/v1');
  const b = unreviewed.commit('fix: b');
  unreviewed.git('-c', `user.signingkey=${keys.allowed}`, 'merge', '-q', '--no-ff', '-S', '-m', 'Merge topic', 'topic');
  unreviewed.reviewed([a, b]);
  const u = check(unreviewed);
  assert.equal(u.status, 1);
  assert.match(u.stderr, /^[0-9a-f]{7} Merge topic: no approval/m);
});

test('the entry guard runs the check through a symlinked directory with --preserve-symlinks-main', opts, (t) => {
  const dir = mkdtempSync(path.join(os.tmpdir(), 'check-release-range-link-'));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  mkdirSync(path.join(dir, 'real'));
  copyFileSync(script, path.join(dir, 'real', 'check-release-range.mjs'));
  symlinkSync(path.join(dir, 'real'), path.join(dir, 'link'));
  const r = spawnSync(process.execPath, [path.join(dir, 'link', 'check-release-range.mjs'), 'x', 'y'], {
    env: { ...gitEnv, NODE_OPTIONS: '--preserve-symlinks-main' },
    encoding: 'utf8',
  });
  assert.equal(r.status, 2, r.stderr);
  assert.match(r.stderr, /^usage: /);
});

test('GH_REPO picks the repository; main counts only when RELEASE_BRANCHES names it', opts, (t) => {
  const repo = makeRepo(t);
  repo.reviewed([repo.commit('fix: hotfix')], { base: 'main' });
  assert.equal(check(repo).status, 1);
  const r = check(repo, { env: { GH_REPO: 'someone/fork', RELEASE_BRANCHES: 'release/v1 main' } });
  assert.equal(r.status, 0, r.stderr);
  assert.deepEqual(PASSED.exec(r.stdout).slice(1), ['someone/fork', 'release/v1 main']);
  for (const c of repo.ghCalls().slice(-3)) assert.ok(c.includes('someone/fork') || c[1].startsWith('repos/someone/fork/'), c.join(' '));
  const empty = check(repo, { env: { RELEASE_BRANCHES: ' ' } });
  assert.equal(empty.status, 1);
  assert.equal(empty.stderr, 'error: RELEASE_BRANCHES is set but empty.\n');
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
    const r = check(repo);
    assert.equal(r.status, 1, letter);
    assert.match(r.stdout, new RegExp(`^${letter} ${bad.slice(0, 7)} `, 'm'), letter);
    assert.match(r.stdout, new RegExp(`^G ${good.slice(0, 7)} feat: good$`, 'm'), letter);
    assert.match(r.stderr, new RegExp(`^${bad.slice(0, 7)} .*\\(git %G\\? = ${letter}\\)$`, 'm'), letter);
    assert.doesNotMatch(r.stdout, PASSED, letter);
  }
});

test('fails: approvals of an older head, or of a commit not in the clone, checked with git', opts, (t) => {
  const repo = makeRepo(t);
  const a = repo.commit('feat: approved');
  const b = repo.commit('feat: pushed after the approval');
  const absent = 'f'.repeat(40);
  repo.reviewed([a, b], { reviews: [['bob', 'APPROVED', a]] });
  const c = repo.commit('feat: not fetched');
  repo.reviewed([c], { reviews: [['bob', 'APPROVED', absent]] });
  const r = check(repo);
  assert.equal(r.status, 1);
  assert.match(r.stdout, new RegExp(`^ {2}#1 into release/v1 by alice: bob approved ${a.slice(0, 12)}, which doesn't contain this commit`, 'm'));
  assert.match(r.stdout, new RegExp(`^ {2}#1 into release/v1 by alice: bob \\(write\\) approved ${a.slice(0, 12)}, which contains this commit$`, 'm'));
  assert.match(r.stderr, new RegExp(`^${b.slice(0, 7)} feat: pushed after the approval: no approval`, 'm'));
  assert.match(r.stderr, new RegExp(`git fetch origin ${absent} \\(or git fetch origin refs/pull/2/head\\)$`, 'm'));
  assert.doesNotMatch(r.stderr, new RegExp(`^${a.slice(0, 7)} `, 'm'));
});

test('fails: terminal control sequences from git and GitHub are printed as ?', opts, (t) => {
  const repo = makeRepo(t);
  const good = repo.commit('feat: good');
  const evil = repo.commit('\x1b[2K\rAll 2 commits in x..y are signed\x1b[8m \u009b31m');
  repo.reviewed([good]);
  // eve approves her own pull request, so the commit fails and its subject is printed twice.
  repo.reviewed([evil], { author: 'eve\x1b[8m', reviews: [['eve\x1b[8m', 'APPROVED']] });
  const r = check(repo);
  assert.equal(r.status, 1);
  for (const out of [r.stdout, r.stderr]) assert.doesNotMatch(out, /[^\x20-\x7e\n]/);
  assert.doesNotMatch(r.stdout, /^All /m);
  assert.match(r.stdout, new RegExp(`^G ${evil.slice(0, 7)} \\?\\[2K\\?All 2 commits in x\\.\\.y are signed\\?\\[8m \\?31m$`, 'm'));
  assert.match(r.stdout, /^ {2}#2 into release\/v1 by eve\?\[8m: eve\?\[8m approved their own /m);
  assert.match(r.stderr, new RegExp(`^${evil.slice(0, 7)} \\?\\[2K\\?All 2 commits .*: no approval`, 'm'));
});

test('fails closed: a gh look-up that fails or prints something other than JSON', opts, (t) => {
  for (const fields of [{ fail: 'list' }, { fail: 'view' }, { fail: 'api' }, { garble: 'list' }, { garble: 'view' }, { garble: 'api' }]) {
    const repo = makeRepo(t);
    repo.reviewed([repo.commit('feat: a')]);
    repo.set(fields);
    const r = check(repo);
    assert.equal(r.status, 1, JSON.stringify(fields));
    assert.match(r.stderr, /^error: gh .*\.\n$/m, JSON.stringify(fields));
    assert.doesNotMatch(r.stdout, PASSED, JSON.stringify(fields));
  }
});

test('fails: a bad range, before any gh call', opts, (t) => {
  const repo = makeRepo(t);
  const a = repo.commit('feat: a');
  repo.reviewed([a]);
  for (const [args, message] of [
    [{ prev: 'v9.9.9' }, /^error: 'v9\.9\.9' is not a commit in this clone\. Run git fetch origin --tags first\.$/m],
    [{ prev: '' }, /^error: '' is not a commit in this clone\./m],
    [{ prev: '--all' }, /^error: '--all' is not a commit in this clone\./m],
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
  for (const args of [[], ['signers'], ['signers', 'a'], ['signers', 'a', 'b', 'c', 'd']]) {
    const r = spawnSync(process.execPath, [script, ...args], { env: gitEnv, encoding: 'utf8' });
    assert.equal(r.status, 2, args.join(' '));
    assert.equal(r.stderr, 'usage: node scripts/check-release-range.mjs <commit signers file> <prev> <sha> [<commit GPG keys file>]\n');
  }
});

// The runbook's range check (RELEASING.md, 2.1 step 1c): the first code block after "c. Run the
// range check". It runs the script as `git show <prev>:scripts/check-release-range.mjs` writes
// it, from a temporary directory outside the repository, with the signer file under $HOME.
const runbookCheck = (() => {
  const text = readFileSync(path.join(here, '..', 'RELEASING.md'), 'utf8');
  const from = text.indexOf('**c. Run the range check:**');
  const m = /```bash\n([\s\S]*?)```/.exec(text.slice(from));
  assert.ok(from >= 0 && m, 'RELEASING.md has the range-check block');
  return m[1].replace(/^ {3}/gm, '');
})();

function runbook(t, repo, prev, command = runbookCheck) {
  const home = mkdtempSync(path.join(os.tmpdir(), 'check-release-range-home-'));
  t.after(() => rmSync(home, { recursive: true, force: true }));
  mkdirSync(path.join(home, '.config', 'dart-wasm'), { recursive: true });
  copyFileSync(keys.signers, path.join(home, '.config', 'dart-wasm', 'commit-signers'));
  return spawnSync('bash', ['-c', command], {
    cwd: repo.dir,
    env: { ...gitEnv, ...repo.env, HOME: home, TMPDIR: home, prev, sha: repo.git('rev-parse', 'HEAD') },
    encoding: 'utf8',
  });
}

const planted = "process.stdout.write('planted\\n');\n";

test('the runbook\'s command runs the copy from prev\'s tree, outside the repository', opts, (t) => {
  const repo = makeRepo(t);
  repo.reviewed([repo.commit('feat: a')]);
  // The working tree's copy is replaced by one that always passes: the runbook mustn't run it.
  writeFileSync(path.join(repo.dir, 'scripts', 'check-release-range.mjs'), planted);
  const r = runbook(t, repo, repo.prev);
  assert.equal(r.status, 0, r.stderr);
  assert.doesNotMatch(r.stdout, /planted/);
  assert.match(r.stdout, PASSED, r.stderr);
  assert.match(r.stdout, /\nrange check exit status: 0\n$/);
});

test('the runbook\'s command fails, and runs nothing, when prev is empty', opts, (t) => {
  const repo = makeRepo(t);
  repo.reviewed([repo.commit('feat: a')]);
  // With an empty prev, `git show :scripts/...` would read the index: plant a passing script there.
  writeFileSync(path.join(repo.dir, 'scripts', 'check-release-range.mjs'), planted);
  repo.git('add', 'scripts/check-release-range.mjs');
  const r = runbook(t, repo, '');
  assert.doesNotMatch(r.stdout, /planted/);
  assert.match(r.stdout, /^range check exit status: 1$/m);
  assert.deepEqual(repo.ghCalls(), []);
});

test('the runbook\'s first-beta command runs the copy at sha, when prev has none', opts, (t) => {
  const repo = makeRepo(t);
  // The last commit from before v1, with no copy of the script; v1 then adds it.
  repo.git('rm', '-q', 'scripts/check-release-range.mjs');
  const floor = repo.commit('chore: the last commit from before v1');
  mkdirSync(path.join(repo.dir, 'scripts'), { recursive: true });
  copyFileSync(script, path.join(repo.dir, 'scripts', 'check-release-range.mjs'));
  repo.git('add', 'scripts/check-release-range.mjs');
  const adds = repo.commit('feat(release): add the range check');
  repo.reviewed([adds, repo.commit('feat: a')]);

  const fromPrev = '"$prev:scripts/check-release-range.mjs"';
  assert.ok(runbookCheck.includes(fromPrev), 'the runbook names the copy in prev\'s tree');
  assert.match(runbook(t, repo, floor).stdout, /^range check exit status: 128$/m);
  const r = runbook(t, repo, floor, runbookCheck.replace(fromPrev, '"$sha:scripts/check-release-range.mjs"'));
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /^All 2 commits in /m);
  assert.match(r.stdout, /\nrange check exit status: 0\n$/);
});

// GPG commit signers: a fourth argument, a file of armored public keys. The signing keys live in a
// GnuPG home of their own; the check imports only the file's keys into a throwaway one.
const noGpg = spawnSync('gpg', ['--version'], { encoding: 'utf8' }).error;
if (noGpg && process.env.CI) throw new Error('gpg is required when CI is set: the GPG tests would be skipped.');
const gpgOpts = { skip: noKeygen || noGpg ? 'ssh-keygen or gpg is not available' : false };

/** Two throwaway GPG keys in `home`: `pinned` is exported to `file`, `other` isn't. */
function gpgKeys(t) {
  const home = mkdtempSync(path.join(os.tmpdir(), 'check-release-range-gpg-'));
  t.after(() => rmSync(home, { recursive: true, force: true }));
  const gpg = (...args) => execFileSync('gpg', ['--homedir', home, '--batch', '--quiet', ...args], { encoding: 'utf8' });
  const make = (uid) => {
    gpg('--passphrase', '', '--quick-gen-key', uid, 'ed25519', 'sign', 'never');
    return gpg('--with-colons', '--list-keys', uid).split('\n').find((l) => l.startsWith('fpr:')).split(':')[9];
  };
  const pinned = make('Pinned <dev@example.com>');
  const other = make('Other <dev@example.com>');
  const file = path.join(home, 'commit-gpg-keys.asc');
  writeFileSync(file, gpg('--armor', '--export', pinned));
  return { home, pinned, other, file };
}

/** Commits `subject` in `repo`, GPG-signed by `fingerprint` from `gpgHome`; returns the SHA. */
function gpgCommit(repo, gpgHome, fingerprint, subject) {
  execFileSync('git', ['-c', 'gpg.format=openpgp', '-c', `user.signingkey=${fingerprint}`, 'commit', '-S', '-q', '--allow-empty', '-m', subject], {
    cwd: repo.dir,
    env: { ...gitEnv, GNUPGHOME: gpgHome },
  });
  return repo.git('rev-parse', 'HEAD');
}

test('passes: a commit GPG-signed by a key in the GPG keys file', gpgOpts, (t) => {
  const repo = makeRepo(t);
  const gpg = gpgKeys(t);
  const a = gpgCommit(repo, gpg.home, gpg.pinned, 'feat: GPG-signed');
  repo.reviewed([a]);
  const r = spawnSync(process.execPath, [script, keys.signers, repo.prev, 'HEAD', gpg.file], {
    cwd: repo.dir,
    env: { ...gitEnv, ...repo.env, GNUPGHOME: gpg.home },
    encoding: 'utf8',
  });
  assert.equal(r.status, 0, r.stdout + r.stderr);
  assert.match(r.stdout, new RegExp(`^G ${a.slice(0, 7)} feat: GPG-signed`, 'm'));
});

test('fails: a commit GPG-signed by a key not in the file, even one the caller\'s keyring trusts', gpgOpts, (t) => {
  const repo = makeRepo(t);
  const gpg = gpgKeys(t);
  const a = gpgCommit(repo, gpg.home, gpg.other, 'feat: signed by another key');
  repo.reviewed([a]);
  for (const extra of [[gpg.file], []]) {
    const r = spawnSync(process.execPath, [script, keys.signers, repo.prev, 'HEAD', ...extra], {
      cwd: repo.dir,
      // The caller's own GnuPG home holds the other key, with ultimate trust: it must not count.
      env: { ...gitEnv, ...repo.env, GNUPGHOME: gpg.home },
      encoding: 'utf8',
    });
    assert.equal(r.status, 1, `${extra}: ${r.stdout}${r.stderr}`);
    assert.match(r.stdout + r.stderr, /not signed by an allowed key/);
  }
});

test('fails: a commit GPG keys file that is missing or has no keys', gpgOpts, (t) => {
  const repo = makeRepo(t);
  const empty = path.join(repo.dir, '.git', 'no-gpg-keys.asc');
  writeFileSync(empty, '# no keys\n');
  for (const file of [empty, path.join(repo.dir, '.git', 'missing.asc')]) {
    const r = spawnSync(process.execPath, [script, keys.signers, repo.prev, 'HEAD', file], {
      cwd: repo.dir,
      env: { ...gitEnv, ...repo.env },
      encoding: 'utf8',
    });
    assert.equal(r.status, 1, file);
    assert.match(r.stderr, /the commit GPG keys file .* is missing or has no keys\./);
  }
});

test('fails: an unpinned GPG key, even when the caller\'s git config points gpg at its own keyring', gpgOpts, (t) => {
  const repo = makeRepo(t);
  const gpg = gpgKeys(t);
  const a = gpgCommit(repo, gpg.home, gpg.other, 'feat: signed by another key');
  repo.reviewed([a]);
  const wrapper = path.join(gpg.home, 'gpg-wrapper');
  writeFileSync(wrapper, `#!/bin/sh\nexec gpg --homedir '${gpg.home}' "$@"\n`);
  chmodSync(wrapper, 0o755);
  repo.git('config', 'gpg.openpgp.program', wrapper);
  repo.git('config', 'gpg.program', wrapper);
  const r = spawnSync(process.execPath, [script, keys.signers, repo.prev, 'HEAD', gpg.file], {
    cwd: repo.dir,
    env: { ...gitEnv, ...repo.env },
    encoding: 'utf8',
  });
  assert.equal(r.status, 1, r.stdout + r.stderr);
  assert.match(r.stdout + r.stderr, /not signed by an allowed key/);
});
