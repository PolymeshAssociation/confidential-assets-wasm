#!/usr/bin/env node
// Changelog config check: fails if cliff.toml would drop, leak, misfile or duplicate a commit.
//
// Usage, from anywhere:
//
//   node scripts/check-changelog.mjs [--root DIR] [--cliff CMD] [REF]
//
// REF (default HEAD) is the last commit of the range. `--root` (default: the repository root) is
// the git repository whose cliff.toml and CHANGELOG.md are checked; git and git-cliff run in it.
// git-cliff is `--cliff CMD` (one executable, no arguments) if given, else
// <root>/node_modules/.bin/git-cliff if it exists, else `npx -y git-cliff@2.14.2`. Its
// `--version` must be exactly 2.14.2. scripts/check-changelog.test.mjs runs this script against
// throwaway repositories.
//
// The range is `<tag>..REF`, where <tag> is the nearest tag matching ^v[0-9] reachable from REF,
// or REF's whole history when there is none. The script runs
// `git cliff --config <root>/cliff.toml --unreleased --context <range>` and, independently,
// `git log --no-merges <range>`. From the log, the expected entries are the commits whose subject
// matches the Conventional Commits header grammar (case-sensitive)
//   ^(feat|fix|perf|docs|refactor|style|test|build|ci|chore|revert)(\([^()\r\n]+\))?!?: \S
// minus `chore(release)` commits. Then:
//
// 1. Coverage. The commit ids git-cliff emits are exactly the expected ones. A missing commit is
//    one a parser drops; an extra one is a leak (say, a pre-v1 commit that only looks
//    conventional, such as `FIXUP: build with client script.`).
// 2. Breaking. The commits in the breaking group are exactly the expected commits whose header
//    has `!` before the `:`, or whose body has a `BREAKING CHANGE:` or `BREAKING-CHANGE:` line.
// 3. Groups. Every other commit is in the group of its type, per GROUPS below.
// 4. No duplicates. No commit id appears twice in git-cliff's output.
// 5. Header file. CHANGELOG.md starts with the `header` of cliff.toml, read as the literal text
//    of its multi-line string (so the header may use no escapes or template tags).
//
// Where git-cliff and this check could disagree, the check is the stricter, so it fails closed:
//   - a breaking `chore(release)!:` commit, or a `chore(release)` commit with a BREAKING CHANGE
//     footer, is reported as a leak: protect_breaking_commits keeps it despite the skip parser,
//     and a release commit should never be breaking;
//   - a BREAKING CHANGE footer counts on any body line, where git-cliff reads only trailers, so a
//     mention git-cliff ignores shows up as a breaking commit outside the breaking group;
//   - the subject is git's `%s`, which folds a multi-line first paragraph into one line, while
//     git-cliff reads only the first line; such a commit shows up as missing or misfiled.
//
// It prints every problem and exits 1 if there is any, otherwise prints one summary line and
// exits 0. No npm dependencies.

import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const self = fileURLToPath(import.meta.url);
const repoRoot = path.resolve(path.dirname(self), '..');

export const GIT_CLIFF_VERSION = '2.14.2';

const HEADER = /^(feat|fix|perf|docs|refactor|style|test|build|ci|chore|revert)(\([^()\r\n]+\))?(!?): \S/;
const RELEASE = /^chore\(release\)/;
const BREAKING_FOOTER = /^BREAKING[ -]CHANGE:/m;

// The type -> group table of cliff.toml's commit_parsers, written out once here so that the check
// is independent of the config it checks. Keep it in step with cliff.toml.
export const BREAKING_GROUP = '<!-- 0 -->Breaking changes';
export const GROUPS = {
  feat: '<!-- 1 -->Features',
  fix: '<!-- 2 -->Fixes',
  perf: '<!-- 3 -->Performance',
  docs: '<!-- 4 -->Documentation',
  refactor: '<!-- 5 -->Refactoring',
  style: '<!-- 5 -->Refactoring',
  test: '<!-- 6 -->Tests',
  build: '<!-- 7 -->Build and CI',
  ci: '<!-- 7 -->Build and CI',
  chore: '<!-- 7 -->Build and CI',
  revert: '<!-- 7 -->Build and CI',
};

/** Runs a command with an argument array; throws with its stderr if it fails. */
function run(cmd, args, cwd) {
  const r = spawnSync(cmd, args, { cwd, encoding: 'utf8', maxBuffer: 256 * 1024 * 1024 });
  if (r.error) throw new Error(`${cmd}: ${r.error.message}`);
  if (r.status !== 0) {
    throw new Error(`${[cmd, ...args].join(' ')} exited ${r.status}:\n${r.stderr.trim()}`);
  }
  return r.stdout;
}

/** The git-cliff command as `[executable, ...leading args]`. */
export function resolveCliff(root, cliff) {
  if (cliff) return [cliff];
  const local = path.join(root, 'node_modules', '.bin', 'git-cliff');
  if (existsSync(local)) return [local];
  return ['npx', '-y', `git-cliff@${GIT_CLIFF_VERSION}`];
}

/** The version git-cliff reports, such as `2.14.2`, or null if it can't be run. */
export function cliffVersion([cmd, ...pre], cwd) {
  const r = spawnSync(cmd, [...pre, '--version'], { cwd, encoding: 'utf8' });
  if (r.error || r.status !== 0) return null;
  return r.stdout.match(/^git-cliff (\S+)/m)?.[1] ?? null;
}

/** The `header` of a cliff.toml: its multi-line basic string, which may not use escapes. */
export function cliffHeader(toml) {
  const m = toml.match(/^header\s*=\s*"""\n?([\s\S]*?)"""/m);
  if (!m) throw new Error('cliff.toml has no header = """...""" string.');
  if (/\\|\{[{%]/.test(m[1]))
    throw new Error('cliff.toml header uses escapes or template tags, which this check does not read.');
  return m[1];
}

/** `{ range, gitRange }` for REF: a readable range and the same range as commit ids. */
function commitRange(root, ref) {
  const head = run('git', ['rev-parse', '--verify', `${ref}^{commit}`], root).trim();
  const d = spawnSync('git', ['describe', '--tags', '--abbrev=0', '--match', 'v[0-9]*', head], {
    cwd: root,
    encoding: 'utf8',
  });
  if (d.status !== 0) return { range: ref, gitRange: head };
  const tag = d.stdout.trim();
  const base = run('git', ['rev-parse', '--verify', `${tag}^{commit}`], root).trim();
  return { range: `${tag}..${ref}`, gitRange: `${base}..${head}` };
}

/** The non-merge commits of a range, as `{ id, subject, body }`, newest first. */
function logCommits(root, gitRange) {
  // --no-show-signature: a user's log.showSignature would print verification lines into the records.
  const args = ['log', '--no-show-signature', '--no-merges', '--format=%H%x00%s%x00%b%x1e', gitRange];
  const out = run('git', args, root);
  return out
    .split('\x1e')
    .map((rec) => rec.replace(/^\n/, ''))
    .filter((rec) => rec.length > 0)
    .map((rec) => {
      const [id, subject, body] = rec.split('\x00');
      return { id, subject, body };
    });
}

/** The commits the changelog should hold: `Map(id -> { type, breaking })`. */
export function expectedEntries(commits) {
  const out = new Map();
  for (const { id, subject, body } of commits) {
    const m = subject.match(HEADER);
    if (!m || RELEASE.test(subject)) continue;
    out.set(id, { type: m[1], breaking: m[3] === '!' || BREAKING_FOOTER.test(body) });
  }
  return out;
}

/**
 * Compares git-cliff's entries (`[{ id, group }]`) with the expected ones; returns the problems.
 * `subjects` (`Map(id -> subject)`, every commit of the range) names the commits in messages.
 */
export function compare(entries, expected, subjects = new Map()) {
  const problems = [];
  const label = (id) => `  ${id.slice(0, 7)} ${subjects.get(id) ?? ''}`.trimEnd();
  const list = (title, ids) => {
    if (ids.length === 0) return;
    problems.push(title);
    for (const id of ids) problems.push(label(id));
  };

  const seen = new Set();
  const dupes = new Set();
  for (const { id } of entries) (seen.has(id) ? dupes : seen).add(id);
  list('Commits git-cliff emits more than once:', [...dupes]);

  list(
    'Conventional commits missing from the changelog:',
    [...expected.keys()].filter((id) => !seen.has(id)),
  );
  list(
    'Commits in the changelog that should not be (leaked):',
    [...seen].filter((id) => !expected.has(id)),
  );

  const inExpected = entries.filter(({ id }) => expected.has(id));
  const isBreaking = (group) => group === BREAKING_GROUP;
  list(
    'Breaking commits outside the breaking group:',
    inExpected.filter(({ id, group }) => expected.get(id).breaking && !isBreaking(group)).map((e) => e.id),
  );
  list(
    'Non-breaking commits in the breaking group:',
    inExpected.filter(({ id, group }) => !expected.get(id).breaking && isBreaking(group)).map((e) => e.id),
  );

  const misfiled = inExpected
    .filter(({ id, group }) => !expected.get(id).breaking && !isBreaking(group))
    .filter(({ id, group }) => group !== GROUPS[expected.get(id).type])
    .map(({ id, group }) => `${label(id)}: in "${group}", expected "${GROUPS[expected.get(id).type]}"`);
  if (misfiled.length > 0) problems.push('Commits in the wrong group:', ...misfiled);
  return problems;
}

/** Runs the check; returns `{ entries, breaking, range, problems }`. */
export function check({ root, cliff, ref }) {
  const problems = [];
  const cmd = resolveCliff(root, cliff);
  const version = cliffVersion(cmd, root);
  if (version !== GIT_CLIFF_VERSION) {
    const found = version ? `is version ${version}` : 'could not be run or reported no version';
    return { problems: [`git-cliff (${cmd.join(' ')}) ${found}; ${GIT_CLIFF_VERSION} is required.`] };
  }

  const config = path.join(root, 'cliff.toml');
  const { range, gitRange } = commitRange(root, ref);
  const [exe, ...pre] = cmd;
  const context = JSON.parse(run(exe, [...pre, '--config', config, '--unreleased', '--context', gitRange], root));
  const entries = context.flatMap((release) => release.commits.map((c) => ({ id: c.id, group: c.group })));
  const commits = logCommits(root, gitRange);
  const subjects = new Map(commits.map((c) => [c.id, c.subject]));
  problems.push(...compare(entries, expectedEntries(commits), subjects));

  try {
    const header = cliffHeader(readFileSync(config, 'utf8'));
    const changelog = readFileSync(path.join(root, 'CHANGELOG.md'), 'utf8');
    if (!changelog.startsWith(header)) problems.push('CHANGELOG.md does not start with the header of cliff.toml.');
  } catch (e) {
    problems.push(`Header file: ${e.message}`);
  }

  const breaking = entries.filter((e) => e.group === BREAKING_GROUP).length;
  return { entries: entries.length, breaking, range, problems };
}

const USAGE = 'usage: node scripts/check-changelog.mjs [--root DIR] [--cliff CMD] [REF]';

/** `{ root, cliff, ref }` from the command line; throws with the usage on a bad argument. */
function parseArgs(argv) {
  const opts = { root: repoRoot, cliff: null, ref: 'HEAD' };
  let refSeen = false;
  for (let k = 0; k < argv.length; k++) {
    const arg = argv[k];
    if (arg === '--root' || arg === '--cliff') {
      const value = argv[++k];
      if (value === undefined || value.startsWith('--')) throw new Error(`${arg} needs a value\n${USAGE}`);
      if (arg === '--root') opts.root = path.resolve(value);
      else opts.cliff = value;
    } else if (arg.startsWith('-') || refSeen) {
      throw new Error(`unexpected argument ${arg}\n${USAGE}`);
    } else {
      opts.ref = arg;
      refSeen = true;
    }
  }
  return opts;
}

function main(argv) {
  let result;
  try {
    result = check(parseArgs(argv));
  } catch (e) {
    result = { problems: [e.message] };
  }
  if (result.problems.length > 0) {
    console.error(result.problems.join('\n'));
    process.exit(1);
  }
  console.log(`changelog check: ${result.entries} entries, ${result.breaking} breaking, range ${result.range}`);
}

if (process.argv[1] && path.resolve(process.argv[1]) === self) main(process.argv.slice(2));
