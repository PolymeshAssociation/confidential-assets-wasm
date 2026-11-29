#!/usr/bin/env node
// Prepares a release: sets the version in the four version files and writes the new CHANGELOG.md
// section from the Conventional Commits since the last release tag. Step 1 of "Release flow" in
// docs/RELEASE_HARNESS_REVIEW.md; RELEASING.md has the whole procedure.
//
// Usage, from anywhere:
//
//   npm run release:prepare -- <version> [--ignore-tags <pattern>]
//   node scripts/bump-version.mjs [--root DIR] [--cliff CMD] <version> [--ignore-tags <pattern>]
//
//   npm run release:prepare -- 1.0.0-beta.1
//   npm run release:prepare -- 1.0.0 --ignore-tags beta     (stable: the section covers
//                                                            everything since the last stable tag)
//
// <version> must be `X.Y.Z` or `X.Y.Z-beta.N` (scripts/release-version.mjs, the same rule as the
// release workflow's tag check). `--root` (default: the repository root) is the repository whose
// files are bumped; git, git-cliff and npm run in it. git-cliff is `--cliff CMD` if given, else
// <root>/node_modules/.bin/git-cliff, else `npx -y git-cliff@2.14.2`, and must be 2.14.2.
//
// It:
//   1. refuses if CHANGELOG.md already has a `## [<version>]` section (to redo this step, run
//      `git checkout CHANGELOG.md` first), or doesn't start with cliff.toml's header;
//   2. runs `git cliff --unreleased --tag v<version> --strip header`. With `--ignore-tags P` it
//      runs `git cliff --tag v<version> --strip header --ignore-tags P` instead and keeps only the
//      <version> section, because git-cliff 2.14.2's --unreleased ignores --ignore-tags when it
//      finds the last release. It never regenerates the file with `-o`, which would wipe the hand
//      edits, and never uses `--prepend`, so a hand-edited header can't move the section;
//   3. runs `npm version <version> --no-git-tag-version --allow-same-version`, which sets
//      package.json and both `version` fields of package-lock.json;
//   4. sets the `[package]` version in Cargo.toml and the package's own entry in Cargo.lock (no
//      other entry);
//   5. inserts the section under the header, as `header + "\n" + section + "\n" + rest`: one
//      blank line after the header and one before the previous release (none at the end of the
//      file when there is no previous release).
// Nothing is written unless steps 1 and 2 succeed and both Cargo files have the crate's entry.
// It commits nothing: review and edit the section, then commit the five files as
// `chore(release): v<version>`.

import { spawnSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { GIT_CLIFF_VERSION, cliffHeader, cliffVersion, resolveCliff } from './check-changelog.mjs';
import { changelogSection, parseVersion } from './release-version.mjs';

const self = fileURLToPath(import.meta.url);
const repoRoot = path.resolve(path.dirname(self), '..');

const CRATE = 'polymesh-dart-wasm';
// [package] name = "polymesh-dart-wasm" \n version = "x"
const CARGO_TOML_RE = /(\[package\]\s*\nname\s*=\s*"polymesh-dart-wasm"\s*\nversion\s*=\s*")[^"]+(")/g;
// [[package]] name = "polymesh-dart-wasm" \n version = "x": the crate's own entry only.
const CARGO_LOCK_RE = /(\nname = "polymesh-dart-wasm"\nversion = ")[^"]+(")/g;

const USAGE =
  'usage: node scripts/bump-version.mjs [--root DIR] [--cliff CMD] <version> [--ignore-tags <pattern>]\n' +
  '  <version> is X.Y.Z or X.Y.Z-beta.N, such as 1.0.0-beta.1';

/** Runs a command; throws with its stderr if it fails. */
function run(cmd, args, cwd) {
  const r = spawnSync(cmd, args, { cwd, encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 });
  if (r.error) throw new Error(`${cmd}: ${r.error.message}`);
  if (r.status !== 0) throw new Error(`${[cmd, ...args].join(' ')} exited ${r.status}:\n${r.stderr.trim()}`);
  return r.stdout;
}

/** `text` with the one match of `re` given the new version; throws unless there is exactly one. */
function replaceOne(text, re, version, file) {
  const n = [...text.matchAll(re)].length;
  if (n !== 1) throw new Error(`${file}: expected one version entry for ${CRATE}, found ${n}.`);
  return text.replace(re, `$1${version}$2`);
}

/** `{ root, cliff, version, ignoreTags }` from the command line; throws with the usage. */
export function parseArgs(argv) {
  const opts = { root: repoRoot, cliff: null, version: null, ignoreTags: null };
  for (let k = 0; k < argv.length; k++) {
    const arg = argv[k];
    if (arg === '--root' || arg === '--cliff' || arg === '--ignore-tags') {
      const value = argv[++k];
      if (value === undefined || value.startsWith('--')) throw new Error(`${arg} needs a value\n${USAGE}`);
      if (arg === '--root') opts.root = path.resolve(value);
      else if (arg === '--cliff') opts.cliff = value;
      else opts.ignoreTags = value;
    } else if (arg.startsWith('-') || opts.version !== null) {
      throw new Error(`unexpected argument ${arg}\n${USAGE}`);
    } else {
      opts.version = arg;
    }
  }
  if (opts.version === null) throw new Error(`no version given\n${USAGE}`);
  if (!parseVersion(opts.version)) {
    throw new Error(`${opts.version} is not a release version: X.Y.Z or X.Y.Z-beta.N, no leading zeros\n${USAGE}`);
  }
  return opts;
}

/** Prepares the release; returns the inserted section. */
export function bump({ root, cliff, version, ignoreTags }) {
  const file = (name) => path.join(root, name);

  // 1. Refuse an existing section, and find the header the section goes under.
  const changelog = readFileSync(file('CHANGELOG.md'), 'utf8');
  if (changelogSection(changelog, version)) {
    throw new Error(`CHANGELOG.md already has a section for ${version}. To redo it, run \`git checkout CHANGELOG.md\` first.`);
  }
  const header = cliffHeader(readFileSync(file('cliff.toml'), 'utf8'));
  if (!changelog.startsWith(header)) throw new Error('CHANGELOG.md does not start with the header of cliff.toml.');

  // 2. The new section.
  const cmd = resolveCliff(root, cliff);
  const found = cliffVersion(cmd, root);
  if (found !== GIT_CLIFF_VERSION) {
    throw new Error(`git-cliff (${cmd.join(' ')}) is ${found ? `version ${found}` : 'not runnable'}; ${GIT_CLIFF_VERSION} is required.`);
  }
  const [exe, ...pre] = cmd;
  const args = ['--config', file('cliff.toml'), '--tag', `v${version}`, '--strip', 'header'];
  // git-cliff 2.14.2 finds the --unreleased range from the last tag before it applies
  // --ignore-tags, so `--unreleased --ignore-tags beta` still stops at the last beta tag. With
  // --ignore-tags, render every release instead (the ignored tags' commits fold into the next
  // release, here <version>) and keep only the <version> section.
  args.push(...(ignoreTags === null ? ['--unreleased'] : ['--ignore-tags', ignoreTags]));
  const output = run(exe, [...pre, ...args], root);
  const section = changelogSection(output, version);
  if (section === null) throw new Error(`git-cliff's output has no "## [${version}]" section:\n${output.trim()}`);

  // Cargo.toml and Cargo.lock, checked before anything is written.
  const cargo = [['Cargo.toml', CARGO_TOML_RE], ['Cargo.lock', CARGO_LOCK_RE]].map(([name, re]) => [
    name,
    replaceOne(readFileSync(file(name), 'utf8'), re, version, name),
  ]);

  // 3. package.json and package-lock.json.
  run('npm', ['version', version, '--no-git-tag-version', '--allow-same-version'], root);

  // 4. Cargo.toml and Cargo.lock.
  for (const [name, text] of cargo) writeFileSync(file(name), text);

  // 5. The section, under the header.
  const rest = changelog.slice(header.length).replace(/^\n+/, '');
  writeFileSync(file('CHANGELOG.md'), header + '\n' + section + (rest ? '\n' + rest : ''));
  return section;
}

function main(argv) {
  try {
    const opts = parseArgs(argv);
    const section = bump(opts);
    if (!/^### /m.test(section)) {
      console.warn(`warning: git-cliff found no Conventional Commits for ${opts.version}; write the section by hand.`);
    }
    console.log(`Set ${CRATE} to ${opts.version} in Cargo.toml, Cargo.lock, package.json and package-lock.json.`);
    console.log(`Inserted the ${opts.version} section into CHANGELOG.md. Review and edit it, then commit:`);
    console.log(`  git commit -S -m "chore(release): v${opts.version}" Cargo.toml Cargo.lock package.json package-lock.json CHANGELOG.md`);
  } catch (e) {
    console.error(e.message);
    process.exit(1);
  }
}

if (process.argv[1] && path.resolve(process.argv[1]) === self) main(process.argv.slice(2));
