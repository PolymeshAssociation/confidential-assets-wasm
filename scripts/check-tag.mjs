#!/usr/bin/env node
// The release workflow's tag checks (.github/workflows/release.yml, verify job): step 4 of
// "Release flow" in docs/RELEASE_HARNESS_REVIEW.md, except the changelog section, which
// scripts/changelog-section.mjs checks.
//
// Usage, in a clone with the full history, the remote branches and the tag object (actions/checkout
// with fetch-depth: 0, then `git fetch --force origin "+refs/tags/$TAG:refs/tags/$TAG"`):
//
//   node scripts/check-tag.mjs --tag <tag> --sha <sha> --allowed-signers <file>
//                              (--repo <owner/name> | --ci-runs <file>) [--root DIR]
//
// <sha> is the commit the workflow runs on ($GITHUB_SHA). <file> is in ssh-keygen's
// allowed-signers format, one `<principal> namespaces="git" <key type> <key>` line per release
// maintainer key (the ALLOWED_SIGNERS repository variable). With --repo, the ci.yml runs come from
// `gh api` (GH_TOKEN needs `actions: read`); --ci-runs reads the same API response from a file
// instead, for tests. `--root` (default: the repository root) is the clone git runs in.
//
// It checks that:
//   1. the tag matches TAG_RE (scripts/release-version.mjs): vX.Y.Z or vX.Y.Z-beta.N. The
//      dist-tag is `beta` if the -beta.N group matched, `latest` otherwise;
//   2. refs/tags/<tag> is an annotated tag object, its `tag` header is <tag>, and it points at
//      <sha>, so the commit that is verified is the commit that is built;
//   3. `git -c gpg.ssh.allowedSignersFile=<file> verify-tag` passes: some allowed key signed the
//      tag (not that the signer is the tagger);
//   4. <sha> is an ancestor of origin/main (stable) or origin/release/v1 (beta);
//   5. the version in Cargo.toml's [package], package.json, and package-lock.json (both fields) at
//      <sha> is the tag's version. Cargo.lock is covered by the build's --locked;
//   6. a ci.yml run on <sha> has succeeded.
// It prints every problem to stderr and exits 1 if there is any. Otherwise it prints
// `version=<version>`, `dist-tag=<beta|latest>` and `prerelease=<true|false>` to stdout, one per
// line, for $GITHUB_OUTPUT. No npm dependencies.

import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { cargoTomlVersion, parseTag } from './release-version.mjs';

const self = fileURLToPath(import.meta.url);
const repoRoot = path.resolve(path.dirname(self), '..');

/** The branch a release must be on: stable releases from main, betas from release/v1. */
export const RELEASE_BRANCH = { latest: 'main', beta: 'release/v1' };
export const CI_WORKFLOW = '.github/workflows/ci.yml';

const USAGE =
  'usage: node scripts/check-tag.mjs --tag <tag> --sha <sha> --allowed-signers <file>\n' +
  '                                  (--repo <owner/name> | --ci-runs <file>) [--root DIR]';

/** Runs git; returns `{ ok, out, err }`. */
function git(root, args) {
  const r = spawnSync('git', args, { cwd: root, encoding: 'utf8' });
  if (r.error) throw new Error(`git: ${r.error.message}`);
  return { ok: r.status === 0, out: r.stdout.trim(), err: r.stderr.trim() };
}

/** The ci.yml runs on `sha`, as the `workflow_runs` of the GitHub API's list-runs response. */
function ciRuns({ repo, ciRunsFile, sha }) {
  let json;
  if (ciRunsFile) {
    json = readFileSync(ciRunsFile, 'utf8');
  } else {
    const url = `repos/${repo}/actions/workflows/${path.basename(CI_WORKFLOW)}/runs?head_sha=${sha}&status=success&per_page=100`;
    const r = spawnSync('gh', ['api', url], { encoding: 'utf8' });
    if (r.error) throw new Error(`gh: ${r.error.message}`);
    if (r.status !== 0) throw new Error(`gh api ${url} exited ${r.status}: ${r.stderr.trim()}`);
    json = r.stdout;
  }
  return JSON.parse(json).workflow_runs ?? [];
}

/** Runs the checks; returns `{ tag: parseTag result or null, problems: [...] }`. */
export function checkTag({ root, tag, sha, allowedSigners, repo, ciRunsFile }) {
  const problems = [];
  const parsed = parseTag(tag);
  if (!parsed) {
    problems.push(`${tag} is not a release tag: vX.Y.Z or vX.Y.Z-beta.N, no leading zeros.`);
    return { tag: null, problems };
  }
  if (!/^[0-9a-f]{40}$/.test(sha)) {
    problems.push(`${sha} is not a full commit SHA.`);
    return { tag: parsed, problems };
  }
  const ref = `refs/tags/${tag}`;

  // 2. An annotated tag named <tag>, on <sha>.
  const type = git(root, ['cat-file', '-t', ref]);
  if (!type.ok) {
    problems.push(`${ref} does not exist.`);
    return { tag: parsed, problems };
  }
  if (type.out !== 'tag') {
    problems.push(`${tag} is a lightweight tag (a ${type.out}); a release tag is annotated and signed (git tag -s -a).`);
  } else {
    const object = git(root, ['cat-file', 'tag', ref]).out;
    const name = object.split('\n\n')[0].match(/^tag (.*)$/m)?.[1];
    if (name !== tag) problems.push(`The tag object of ${ref} is named ${name ?? '(none)'}, not ${tag}.`);
  }
  const target = git(root, ['rev-parse', '--verify', '--quiet', `${ref}^{commit}`]).out;
  if (target !== sha) problems.push(`${tag} points at ${target || '(no commit)'}, not at the workflow's commit ${sha}.`);

  // 3. Signed by an allowed key.
  let signers = '';
  try {
    signers = readFileSync(allowedSigners, 'utf8');
  } catch (e) {
    problems.push(`The allowed signers file: ${e.message}`);
  }
  if (signers && !/^[^#\s]/m.test(signers)) problems.push(`The allowed signers file ${allowedSigners} has no keys.`);
  if (signers && /^[^#\s]/m.test(signers) && type.out === 'tag') {
    const v = git(root, ['-c', `gpg.ssh.allowedSignersFile=${path.resolve(allowedSigners)}`, 'verify-tag', ref]);
    if (!v.ok) problems.push(`${tag} is not signed by an allowed key: ${v.err || 'git verify-tag failed'}`);
  }

  // 4. On the release branch.
  const branch = RELEASE_BRANCH[parsed.distTag];
  const remote = `refs/remotes/origin/${branch}`;
  if (!git(root, ['rev-parse', '--verify', '--quiet', remote]).ok) {
    problems.push(`origin/${branch} is not in the clone (fetch-depth: 0 fetches it).`);
  } else if (!git(root, ['merge-base', '--is-ancestor', sha, remote]).ok) {
    problems.push(`${sha.slice(0, 12)} is not on origin/${branch}: ${parsed.distTag === 'beta' ? 'a beta' : 'a stable release'} is tagged on ${branch}.`);
  }

  // 5. The version files at <sha>.
  const show = (file) => {
    const r = git(root, ['show', `${sha}:${file}`]);
    if (!r.ok) problems.push(`${file} at ${sha.slice(0, 12)}: ${r.err}`);
    return r.ok ? r.out : null;
  };
  const versions = [];
  const toml = show('Cargo.toml');
  if (toml !== null) versions.push(['Cargo.toml [package] version', cargoTomlVersion(toml)]);
  for (const [file, fields] of [['package.json', [[]]], ['package-lock.json', [[], ['packages', '']]]]) {
    const text = show(file);
    if (text === null) continue;
    let json;
    try {
      json = JSON.parse(text);
    } catch (e) {
      problems.push(`${file}: ${e.message}`);
      continue;
    }
    for (const keys of fields) {
      const value = keys.reduce((o, k) => o?.[k], json)?.version;
      versions.push([`${file} ${keys.length ? `packages[""].version` : 'version'}`, value]);
    }
  }
  for (const [where, value] of versions) {
    if (value !== parsed.version) problems.push(`${where} is ${value ?? '(missing)'}, not ${parsed.version}.`);
  }

  // 6. A green ci.yml run.
  try {
    const runs = ciRuns({ repo, ciRunsFile, sha });
    const green = runs.some(
      (r) => r.head_sha === sha && r.conclusion === 'success' && (r.path ?? CI_WORKFLOW).startsWith(CI_WORKFLOW),
    );
    if (!green) problems.push(`No successful ${CI_WORKFLOW} run on ${sha.slice(0, 12)}: wait for CI to pass before tagging.`);
  } catch (e) {
    problems.push(`The ci.yml runs: ${e.message}`);
  }

  return { tag: parsed, problems };
}

/** The options from the command line; throws with the usage on a bad argument. */
export function parseArgs(argv) {
  const names = { '--tag': 'tag', '--sha': 'sha', '--allowed-signers': 'allowedSigners', '--repo': 'repo', '--ci-runs': 'ciRunsFile', '--root': 'root' };
  const opts = { root: repoRoot };
  for (let k = 0; k < argv.length; k++) {
    const name = names[argv[k]];
    if (!name) throw new Error(`unexpected argument ${argv[k]}\n${USAGE}`);
    const value = argv[++k];
    if (value === undefined || value.startsWith('--')) throw new Error(`${argv[k - 1]} needs a value\n${USAGE}`);
    opts[name] = name === 'root' ? path.resolve(value) : value;
  }
  for (const flag of ['--tag', '--sha', '--allowed-signers']) {
    if (opts[names[flag]] === undefined) throw new Error(`${flag} is required\n${USAGE}`);
  }
  if ((opts.repo === undefined) === (opts.ciRunsFile === undefined)) {
    throw new Error(`give one of --repo and --ci-runs\n${USAGE}`);
  }
  return opts;
}

function main(argv) {
  let result;
  try {
    result = checkTag(parseArgs(argv));
  } catch (e) {
    result = { problems: [e.message] };
  }
  if (result.problems.length > 0) {
    console.error(result.problems.join('\n'));
    process.exit(1);
  }
  const { version, distTag, prerelease } = result.tag;
  console.error(`Release tag v${version} checked: npm dist-tag ${distTag}.`);
  console.log(`version=${version}\ndist-tag=${distTag}\nprerelease=${prerelease}`);
}

if (process.argv[1] && path.resolve(process.argv[1]) === self) main(process.argv.slice(2));
