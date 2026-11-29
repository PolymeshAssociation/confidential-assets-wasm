#!/usr/bin/env node
// Tests for changelog-section.mjs (the release notes).
//
//   node --test scripts/changelog-section.test.mjs     (or: npm run test:release)

import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

import { releaseNotes } from './changelog-section.mjs';

const script = path.join(path.dirname(fileURLToPath(import.meta.url)), 'changelog-section.mjs');

const CHANGELOG = `# Changelog

Intro text.

## [1.0.0-beta.2] - 2026-12-10

### Fixes

- keep earlier roots valid (abc1234)

## [1.0.0-beta.1] - 2026-12-01

### Features

- **keys:** encrypted key file (def5678)
- see [the docs](https://example.com) and ## [not a heading]


## [1.0.0-beta.10] - 2026-12-20

## [0.9.0] - 2026-11-01
`;

test('the section runs from its heading to the next ## [ heading, trailing blank lines dropped', () => {
  assert.equal(
    releaseNotes(CHANGELOG, '1.0.0-beta.2'),
    '## [1.0.0-beta.2] - 2026-12-10\n\n### Fixes\n\n- keep earlier roots valid (abc1234)\n',
  );
  assert.equal(
    releaseNotes(CHANGELOG, '1.0.0-beta.1'),
    '## [1.0.0-beta.1] - 2026-12-01\n\n### Features\n\n- **keys:** encrypted key file (def5678)\n' +
      '- see [the docs](https://example.com) and ## [not a heading]\n',
  );
});

test('the version is matched exactly: 1.0.0-beta.1 is not 1.0.0-beta.10, and dots are literal', () => {
  assert.throws(() => releaseNotes(CHANGELOG, '1.0.0-beta.10'), /section for 1\.0\.0-beta\.10 is empty/);
  assert.throws(() => releaseNotes(CHANGELOG, '1.0.0-beta'), /no "## \[1\.0\.0-beta\]" section/);
  assert.throws(() => releaseNotes(CHANGELOG.replace('[0.9.0]', '[0x9x0]'), '0.9.0'), /no "## \[0\.9\.0\]" section/);
});

test('fails: a missing section, and a section with nothing under its heading', () => {
  assert.throws(() => releaseNotes(CHANGELOG, '2.0.0'), /^Error: CHANGELOG\.md has no "## \[2\.0\.0\]" section\.$/);
  assert.throws(() => releaseNotes(CHANGELOG, '0.9.0'), /^Error: The CHANGELOG\.md section for 0\.9\.0 is empty\.$/);
});

test('the command prints the section, or fails with nothing on stdout', (t) => {
  const dir = mkdtempSync(path.join(os.tmpdir(), 'changelog-section-'));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const file = path.join(dir, 'CHANGELOG.md');
  writeFileSync(file, CHANGELOG);
  const run = (...args) => spawnSync(process.execPath, [script, ...args], { encoding: 'utf8' });

  let r = run('1.0.0-beta.2', '--file', file);
  assert.equal(r.status, 0, r.stderr);
  assert.equal(r.stdout, releaseNotes(CHANGELOG, '1.0.0-beta.2'));

  r = run('2.0.0', '--file', file);
  assert.equal(r.status, 1);
  assert.equal(r.stdout, '');
  assert.match(r.stderr, /no "## \[2\.0\.0\]" section/);

  for (const args of [[], ['--file'], ['1.0.0', '1.0.1'], ['--bogus']]) {
    r = run(...args);
    assert.equal(r.status, 1, args.join(' '));
    assert.match(r.stderr, /usage: node scripts\/changelog-section\.mjs /, args.join(' '));
  }
});
