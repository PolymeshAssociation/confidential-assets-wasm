#!/usr/bin/env node
// The release range check: every commit a release adds must be signed by an allowed key and
// covered by another writer's approval. The rules are in docs/RELEASE_DESIGN.md, "The range
// check"; RELEASING.md (3.1 step 1 and 3.4 step 11) says when to run it and what to do when it
// fails.
//
// Usage, in a clone with the history of both commits:
//
//   node scripts/check-release-range.mjs <commit signers file> <prev> <sha> [<commit GPG keys file>]
//
// `<prev>` is the last release and `<sha>` the commit to be released. The commit-signers file is
// the whole of the ALLOWED_COMMIT_SIGNERS repository variable, in ssh-keygen's allowed-signers
// format. The optional GPG keys file is the whole of the ALLOWED_COMMIT_GPG_KEYS repository
// variable: the armored public keys of contributors who sign commits with GPG. The check imports
// them, and only them, into a throwaway GnuPG home with full trust, so a commit's GPG signature
// counts only if one of those keys made it (its primary key's fingerprint is checked too); the
// caller's own keyring and git config's gpg programs never count. Environment:
//
//   GH_REPO            the GitHub repository (default
//                      PolymeshAssociation/confidential-assets-wasm). gh's own variable, so it
//                      is passed as --repo and printed in the result.
//   RELEASE_BRANCHES   the branches whose merged pull requests count, space-separated (default
//                      release/v1).
//
// The runbook runs a copy written outside the repository, so this file imports nothing but
// Node's built-in modules, and reads no file of the repository.
//
// The pull requests come from `gh pr list --search <sha>`, which finds the pull requests that
// contain a commit whatever their branch, with `--base` keeping those merged into a release
// branch. GitHub's `commits/<sha>/pulls` API isn't used: it reports merged pull requests only for
// commits on the default branch, and beta commits are on release/v1.
//
// The script doesn't fetch; when an approved commit is missing, the output gives the `git fetch`
// command. Every string from the repository or from GitHub is printed with anything outside
// printable ASCII replaced by `?`, so that a commit subject can't move the cursor or hide text on
// the terminal.
//
// Exits 0 only when every commit passes; 1 when any commit fails, or a look-up fails; 2 on bad
// usage.

import { execFileSync, spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, realpathSync, rmSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const USAGE = 'usage: node scripts/check-release-range.mjs <commit signers file> <prev> <sha> [<commit GPG keys file>]';
const GH_LIMIT = 100;
// GitHub's `permission` values are admin, write, read and none: the maintain role reads as write,
// and triage as read.
const WRITERS = new Set(['admin', 'write']);
const SHA_RE = /^[0-9a-f]{40}$/;
const LOGIN_RE = /^[A-Za-z0-9-]+$/;

/** `text` with every character outside printable ASCII replaced by `?`. */
const clean = (text) => String(text).replace(/[^\x20-\x7e]/g, '?');

/**
 * The verdict on one commit. `commit` is `{ sha, signature }`, with `signature` git's `%G?`
 * letter. `prs` are the merged pull requests the search found, `{ number, branch, view }`, with
 * `view` the JSON of `gh pr view <number> --json author,commits,reviews`. `lookup` answers:
 *
 *   permission(login)    GitHub's permission value for the login on the repository;
 *   ancestry(sha, oid)   'contains' if commit `oid` is `sha` or a descendant of it, 'older' if it
 *                        isn't, 'missing' if `oid` isn't in the clone.
 *
 * Returns `{ ok, reasons }`: `ok` when the commit is signed and covered, and a reason for each
 * finding, in order, with a `code`. Commit codes: 'unsigned' (with `signature`), 'uncovered'.
 * Pull request codes, with `pr`, `branch` and `author`: 'too-large' (with `commits` and
 * `reviews`), 'not-in-pr', 'no-approval'; and, for each standing approval, with `login`:
 * 'self-approval', 'commit-author', 'bad-login', 'not-writer' (with `permission`), then, with
 * `permission` and `oid`, 'no-oid', 'not-fetched', 'stale-head' or 'covers'.
 *
 * Throws if a view isn't the shape gh gives.
 */
export function verdict(commit, prs, lookup) {
  const shape = (ok, number) => {
    if (!ok) throw new Error(`unexpected gh pr view output for #${number}.`);
  };
  const isObject = (v) => v !== null && typeof v === 'object' && !Array.isArray(v);
  // gh prints a deleted account as an empty login; GitHub's API as null. Logins are
  // case-insensitive.
  const loginOf = (actor, number) => {
    if (actor === null) return null;
    shape(isObject(actor) && typeof actor.login === 'string', number);
    return actor.login === '' ? null : actor.login;
  };
  const same = (a, b) => a !== null && b !== null && a.toLowerCase() === b.toLowerCase();

  const reasons = [];
  if (commit.signature !== 'G') reasons.push({ code: 'unsigned', signature: commit.signature });
  let covered = false;
  for (const { number, branch, view } of prs) {
    shape(isObject(view) && Array.isArray(view.commits) && Array.isArray(view.reviews), number);
    shape('author' in view, number);
    const author = loginOf(view.author, number);
    const at = { pr: number, branch, author };
    if (view.commits.length >= GH_LIMIT || view.reviews.length >= GH_LIMIT) {
      reasons.push({ code: 'too-large', ...at, commits: view.commits.length, reviews: view.reviews.length });
      continue;
    }
    let commitAuthors = null;
    for (const c of view.commits) {
      shape(isObject(c) && typeof c.oid === 'string' && Array.isArray(c.authors), number);
      if (c.oid === commit.sha) commitAuthors = c.authors.map((a) => loginOf(a, number)).filter(Boolean);
    }
    if (commitAuthors === null) {
      reasons.push({ code: 'not-in-pr', ...at });
      continue;
    }

    // Each reviewer's latest review that isn't a comment, by submittedAt; on a tie, the later one
    // in gh's list. Reviews by deleted accounts are skipped.
    const latest = new Map();
    for (const r of view.reviews) {
      shape(isObject(r) && typeof r.state === 'string', number);
      const login = loginOf(r.author ?? null, number);
      if (login === null || r.state === 'COMMENTED' || r.state === 'PENDING') continue;
      const time = Date.parse(r.submittedAt);
      const oid = r.commit == null ? '' : r.commit.oid;
      shape(Number.isFinite(time) && typeof oid === 'string', number);
      const key = login.toLowerCase();
      if (!latest.has(key) || time >= latest.get(key).time) latest.set(key, { login, state: r.state, time, oid });
    }
    const approvals = [...latest.values()].filter((r) => r.state === 'APPROVED');
    if (approvals.length === 0) {
      reasons.push({ code: 'no-approval', ...at });
      continue;
    }
    for (const { login, oid } of approvals) {
      const of = { ...at, login };
      if (same(login, author)) reasons.push({ code: 'self-approval', ...of });
      else if (commitAuthors.some((a) => same(a, login))) reasons.push({ code: 'commit-author', ...of });
      else if (!LOGIN_RE.test(login)) reasons.push({ code: 'bad-login', ...of });
      else {
        const permission = lookup.permission(login);
        if (!WRITERS.has(permission)) reasons.push({ code: 'not-writer', ...of, permission });
        else if (!SHA_RE.test(oid)) reasons.push({ code: 'no-oid', ...of, permission, oid });
        else {
          const ancestry = lookup.ancestry(commit.sha, oid);
          const code = { contains: 'covers', older: 'stale-head', missing: 'not-fetched' }[ancestry];
          if (!code) throw new Error(`unexpected ancestry ${ancestry}.`);
          reasons.push({ code, ...of, permission, oid });
          covered ||= code === 'covers';
        }
      }
    }
  }
  if (!covered) reasons.push({ code: 'uncovered' });
  return { ok: commit.signature === 'G' && covered, reasons };
}

const git = (...args) => execFileSync('git', args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] });

/**
 * A throwaway GnuPG home holding only the armored public keys in `keysFile` (none if it is
 * undefined), each with ultimate trust, so that git reports `G` only for their signatures. The
 * caller removes it with `gpgHome.remove()`.
 */
function gpgHome(keysFile) {
  const home = mkdtempSync(path.join(os.tmpdir(), 'release-range-gnupg-'));
  const remove = () => {
    spawnSync('gpgconf', ['--homedir', home, '--kill', 'all'], { stdio: 'ignore' });
    rmSync(home, { recursive: true, force: true });
  };
  try {
    if (keysFile !== undefined) {
      let armored = '';
      try {
        armored = readFileSync(keysFile, 'utf8');
      } catch {}
      if (!armored.includes('-----BEGIN PGP PUBLIC KEY BLOCK-----')) {
        throw new Error(`the commit GPG keys file ${keysFile} is missing or has no keys.`);
      }
      const gpg = (args, input) =>
        execFileSync('gpg', ['--homedir', home, '--batch', '--quiet', ...args], { input, encoding: 'utf8', stdio: ['pipe', 'pipe', 'pipe'] });
      gpg(['--import'], armored);
      // Trust each primary key: the fpr record right after a pub record.
      const records = gpg(['--with-colons', '--list-keys']).split('\n');
      const primaries = records.filter((r, i) => r.startsWith('fpr:') && records[i - 1]?.startsWith('pub:'));
      gpg(['--import-ownertrust'], primaries.map((r) => `${r.split(':')[9]}:6:\n`).join(''));
    }
  } catch (e) {
    remove();
    throw e;
  }
  // The pinned primary keys' fingerprints (none without a GPG keys file).
  const listed = spawnSync('gpg', ['--homedir', home, '--batch', '--with-colons', '--list-keys'], { encoding: 'utf8' }).stdout || '';
  const records = listed.split('\n');
  const pinned = new Set(
    records.filter((r, i) => r.startsWith('fpr:') && records[i - 1]?.startsWith('pub:')).map((r) => r.split(':')[9]),
  );
  return { home, remove, pinned };
}
/** git's exit status for a yes/no question (0 yes, 1 no); any other status throws. */
const gitIs = (...args) => {
  const r = spawnSync('git', args, { encoding: 'utf8', stdio: ['ignore', 'ignore', 'pipe'] });
  if (r.status !== 0 && r.status !== 1) throw new Error(`git ${args[0]} failed: ${clean(r.stderr.trim())}`);
  return r.status === 0;
};
/** gh's JSON output, or null if gh failed (its error goes to stderr). */
const gh = (args) => {
  const r = spawnSync('gh', args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'] });
  if (r.error) throw r.error.code === 'ENOENT' ? new Error('gh (the GitHub CLI) is not installed.') : r.error;
  if (r.status !== 0) return null;
  try {
    return JSON.parse(r.stdout);
  } catch {
    throw new Error(`gh ${args[0]} ${args[1]} printed something that isn't JSON.`);
  }
};

function run(args, env) {
  if (args.length !== 3 && args.length !== 4) {
    process.stderr.write(`${USAGE}\n`);
    return 2;
  }
  const [signersFile, prevRef, shaRef, gpgKeysFile] = args;
  let signers = '';
  try {
    signers = readFileSync(signersFile, 'utf8');
  } catch {}
  if (!/^[^#\s]/m.test(signers)) throw new Error(`the commit signers file ${signersFile} is missing or has no keys.`);
  const repo = env.GH_REPO || 'PolymeshAssociation/confidential-assets-wasm';
  // Set but empty is an error, not the default.
  const branches = (env.RELEASE_BRANCHES ?? 'release/v1').split(/\s+/).filter(Boolean);
  if (branches.length === 0) throw new Error('RELEASE_BRANCHES is set but empty.');

  for (const ref of [prevRef, shaRef]) {
    if (ref === '' || ref.startsWith('-') || !gitIs('rev-parse', '--verify', '--quiet', `${ref}^{commit}`)) {
      throw new Error(`'${clean(ref)}' is not a commit in this clone. Run git fetch origin --tags first.`);
    }
  }
  const prev = git('rev-parse', `${prevRef}^{commit}`).trim();
  const sha = git('rev-parse', `${shaRef}^{commit}`).trim();
  const range = `${prev.slice(0, 12)}..${sha.slice(0, 12)}`;
  if (!gitIs('merge-base', '--is-ancestor', prev, sha)) {
    throw new Error(`${clean(prevRef)} is not an ancestor of ${clean(shaRef)}, so the range isn't the code since the last release.`);
  }
  const gnupg = gpgHome(gpgKeysFile);
  let log;
  try {
    log = execFileSync(
      'git',
      [
        // The verifiers git runs, whatever the caller's git config says: gpg (in the throwaway
        // home), ssh-keygen, and no X.509.
        ...['gpg.program=gpg', 'gpg.openpgp.program=gpg', 'gpg.x509.program=false', 'gpg.ssh.program=ssh-keygen'].flatMap((c) => ['-c', c]),
        '-c',
        `gpg.ssh.allowedSignersFile=${path.resolve(signersFile)}`,
        'log',
        '--no-show-signature',
        '-z',
        '--format=%H%n%G?%n%GF%n%GP%n%h %s',
        `${prev}..${sha}`,
      ],
      { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], env: { ...process.env, GNUPGHOME: gnupg.home } },
    );
  } finally {
    gnupg.remove();
  }
  const commits = log
    .split('\0')
    .filter(Boolean)
    .map((record) => {
      const [commitSha, status, key, primary, ...line] = record.split('\n');
      // An OpenPGP signature also needs its primary key among the pinned keys; an SSH one's key
      // fingerprint is SHA256:..., checked against the allowed signers file by ssh-keygen.
      const signature = status === 'G' && !key.startsWith('SHA256:') && !gnupg.pinned.has(primary) ? 'U' : status;
      return { sha: commitSha, signature, line: clean(line.join(' ')) };
    });
  if (commits.length === 0) throw new Error(`${range} has no commits: there is nothing to release.`);

  const permissions = new Map();
  const lookup = {
    permission(login) {
      if (!permissions.has(login)) {
        const r = gh(['api', `repos/${repo}/collaborators/${login}/permission`]);
        if (r === null) throw new Error(`gh api failed to look up ${clean(login)}'s permission on ${repo}.`);
        permissions.set(login, typeof r.permission === 'string' ? r.permission : 'none');
      }
      return permissions.get(login);
    },
    ancestry(commit, oid) {
      if (spawnSync('git', ['cat-file', '-e', `${oid}^{commit}`], { stdio: 'ignore' }).status !== 0) return 'missing';
      return gitIs('merge-base', '--is-ancestor', commit, oid) ? 'contains' : 'older';
    },
  };
  const views = new Map();
  const problems = [];
  for (const commit of commits) {
    process.stdout.write(`${clean(commit.signature)} ${commit.line}\n`);
    const prs = [];
    for (const branch of branches) {
      const list = gh(['pr', 'list', '--repo', repo, '--state', 'merged', '--base', branch, '--search', commit.sha, '--json', 'number']);
      if (list === null) throw new Error(`gh pr list failed for ${commit.sha} into ${clean(branch)}.`);
      if (!Array.isArray(list)) throw new Error('unexpected gh pr list output.');
      for (const { number } of list) {
        if (!Number.isSafeInteger(number) || number < 1) throw new Error(`gh pr list returned ${clean(JSON.stringify(number))}, not a pull request number.`);
        if (!views.has(number)) {
          const view = gh(['pr', 'view', String(number), '--repo', repo, '--json', 'author,commits,reviews']);
          if (view === null) throw new Error(`gh pr view failed for #${number}.`);
          views.set(number, view);
        }
        prs.push({ number, branch, view: views.get(number) });
      }
    }

    const { reasons } = verdict(commit, prs, lookup);
    const hints = [];
    for (const r of reasons.filter((reason) => reason.pr !== undefined)) {
      const who = clean(r.login);
      const oid = r.oid?.slice(0, 12);
      let text;
      switch (r.code) {
        case 'too-large':
          text = `${r.commits} commits and ${r.reviews} reviews, too many to read in full`;
          hints.push(`  #${r.pr}: gh returns at most ${GH_LIMIT} commits and ${GH_LIMIT} reviews; check this pull request by hand`);
          break;
        case 'not-in-pr':
          text = "this commit isn't one of its commits";
          break;
        case 'no-approval':
          text = 'no standing approval';
          break;
        case 'self-approval':
          text = `${who} approved their own pull request, which doesn't count`;
          break;
        case 'commit-author':
          text = `${who} is an author of this commit, so their approval doesn't count`;
          break;
        case 'bad-login':
          text = `approval by ${who}, which isn't a user login, doesn't count`;
          break;
        case 'not-writer':
          text = `${who} has ${clean(r.permission)} access, not write, so their approval doesn't count`;
          break;
        case 'no-oid':
          text = `${who}'s approval names no commit`;
          hints.push(`  #${r.pr}: ${who}'s approval has no commit oid, so it can't be checked`);
          break;
        case 'not-fetched':
          text = `${who} approved ${oid}, which isn't in this clone`;
          hints.push(`  #${r.pr}: fetch the approved commit, then run the check again: git fetch origin ${r.oid} (or git fetch origin refs/pull/${r.pr}/head)`);
          break;
        case 'stale-head':
          text = `${who} approved ${oid}, which doesn't contain this commit (an older head)`;
          break;
        case 'covers':
          text = `${who} (${clean(r.permission)}) approved ${oid}, which contains this commit`;
          break;
      }
      process.stdout.write(`  #${r.pr} into ${clean(r.branch)} by ${clean(r.author ?? 'a deleted account')}: ${text}\n`);
    }
    const codes = new Set(reasons.map((r) => r.code));
    if (codes.has('unsigned')) problems.push(`${commit.line}: not signed by an allowed key (git %G? = ${clean(commit.signature)})`);
    if (codes.has('uncovered')) {
      problems.push(`${commit.line}: no approval by a writer other than its authors covers it, in a pull request merged into ${clean(branches.join(' '))}`, ...hints);
    }
  }

  if (problems.length > 0) {
    process.stderr.write(`${problems.join('\n')}\n`);
    process.stderr.write(`The check failed for the ${commits.length} commits of ${range}. Stop: see RELEASING.md, 3.1 step 1.\n`);
    return 1;
  }
  process.stdout.write(
    `All ${commits.length} commits in ${range} are signed by an allowed key, and each is covered by an approval by a writer other than its authors, in a pull request of ${clean(repo)} merged into ${clean(branches.join(' '))}.\n`,
  );
  return 0;
}

// Both sides through realpath: with --preserve-symlinks-main, import.meta.url keeps the symlinked
// path, and a one-sided comparison would skip the check and exit 0.
if (process.argv[1] && realpathSync(process.argv[1]) === realpathSync(fileURLToPath(import.meta.url))) {
  try {
    process.exitCode = run(process.argv.slice(2), process.env);
  } catch (e) {
    process.stderr.write(`error: ${e.message}\n`);
    process.exitCode = 1;
  }
}
