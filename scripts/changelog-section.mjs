#!/usr/bin/env node
// Prints a version's CHANGELOG.md section: the release notes. The release workflow's verify job
// writes it to the notes artifact, and the github-release job uses that file as the release body,
// so a missing section stops the release before anything is published.
//
// Usage, from anywhere:
//
//   node scripts/changelog-section.mjs <version> [--file PATH]
//
//   node scripts/changelog-section.mjs 1.0.0-beta.1 > notes.md
//
// The section runs from its `## [<version>]` heading to the next `## [` heading or the end of the
// file (scripts/release-version.mjs), heading included, trailing blank lines dropped. `--file`
// defaults to the repository's CHANGELOG.md. It fails, printing nothing to stdout, if there is no
// section for <version> or the section has nothing under its heading.

import { readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { changelogSection } from './release-version.mjs';

const self = fileURLToPath(import.meta.url);
const repoRoot = path.resolve(path.dirname(self), '..');
const USAGE = 'usage: node scripts/changelog-section.mjs <version> [--file PATH]';

/** The section for `version` in `text`; throws if it is missing or empty. */
export function releaseNotes(text, version) {
  const section = changelogSection(text, version);
  if (section === null) throw new Error(`CHANGELOG.md has no "## [${version}]" section.`);
  if (!/\S/.test(section.slice(section.indexOf('\n') + 1))) {
    throw new Error(`The CHANGELOG.md section for ${version} is empty.`);
  }
  return section;
}

function parseArgs(argv) {
  const opts = { version: null, file: path.join(repoRoot, 'CHANGELOG.md') };
  for (let k = 0; k < argv.length; k++) {
    const arg = argv[k];
    if (arg === '--file') {
      const value = argv[++k];
      if (value === undefined || value.startsWith('--')) throw new Error(`--file needs a value\n${USAGE}`);
      opts.file = path.resolve(value);
    } else if (arg.startsWith('-') || opts.version !== null) {
      throw new Error(`unexpected argument ${arg}\n${USAGE}`);
    } else {
      opts.version = arg;
    }
  }
  if (opts.version === null) throw new Error(`no version given\n${USAGE}`);
  return opts;
}

function main(argv) {
  try {
    const { version, file } = parseArgs(argv);
    process.stdout.write(releaseNotes(readFileSync(file, 'utf8'), version));
  } catch (e) {
    console.error(e.message);
    process.exit(1);
  }
}

if (process.argv[1] && path.resolve(process.argv[1]) === self) main(process.argv.slice(2));
