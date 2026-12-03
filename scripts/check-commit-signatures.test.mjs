// Tests for scripts/check-commit-signatures.sh, against throwaway repositories, SSH keys and GPG
// keys. Needs git, ssh-keygen and gpg; skipped without them, except when CI is set.
import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const script = path.join(path.dirname(fileURLToPath(import.meta.url)), 'check-commit-signatures.sh');
const missing = ['ssh-keygen', 'gpg'].filter((tool) => spawnSync(tool, ['--version'], { encoding: 'utf8' }).error);
if (missing.length && process.env.CI) throw new Error(`${missing.join(' and ')} required when CI is set.`);
const opts = { skip: missing.length ? `${missing.join(' and ')} not available` : false };
const gitEnv = { ...process.env, GIT_CONFIG_GLOBAL: os.devNull, GIT_CONFIG_NOSYSTEM: '1' };

/**
 * A repository with a base commit, an SSH signers file holding one key, and a GnuPG home (the
 * signer's own, which trusts both its keys) with `pinned` exported to the GPG keys file and
 * `other` not.
 */
function setup(t) {
  const dir = mkdtempSync(path.join(os.tmpdir(), 'check-commit-signatures-'));
  t.after(() => {
    spawnSync('gpgconf', ['--homedir', path.join(dir, 'gnupg'), '--kill', 'all'], { stdio: 'ignore' });
    rmSync(dir, { recursive: true, force: true });
  });
  const repo = path.join(dir, 'repo');
  const gnupg = path.join(dir, 'gnupg');
  execFileSync('mkdir', ['-m', '700', repo, gnupg]);
  const git = (...args) => execFileSync('git', args, { cwd: repo, env: { ...gitEnv, GNUPGHOME: gnupg }, encoding: 'utf8' }).trim();
  const gpg = (...args) => execFileSync('gpg', ['--homedir', gnupg, '--batch', '--quiet', ...args], { encoding: 'utf8' });
  git('init', '-q', '-b', 'main');
  git('config', 'user.name', 'Dev');
  git('config', 'user.email', 'dev@example.com');
  git('config', 'commit.gpgsign', 'false');
  const ssh = path.join(dir, 'ssh-key');
  execFileSync('ssh-keygen', ['-q', '-t', 'ed25519', '-N', '', '-C', 'dev', '-f', ssh]);
  const signers = path.join(dir, 'signers');
  writeFileSync(signers, `dev@example.com namespaces="git" ${readFileSync(`${ssh}.pub`, 'utf8')}`);
  const fingerprint = (uid) => {
    gpg('--passphrase', '', '--quick-gen-key', uid, 'ed25519', 'sign', 'never');
    return gpg('--with-colons', '--list-keys', uid).split('\n').find((l) => l.startsWith('fpr:')).split(':')[9];
  };
  const pinned = fingerprint('Pinned <dev@example.com>');
  const other = fingerprint('Other <dev@example.com>');
  const gpgKeys = path.join(dir, 'gpg-keys.asc');
  writeFileSync(gpgKeys, gpg('--armor', '--export', pinned));
  const commit = (subject, sign) => {
    git(...sign, 'commit', '-q', '--allow-empty', '-m', subject);
    return git('rev-parse', 'HEAD');
  };
  const base = commit('base', []);
  const signed = {
    ssh: () => commit('ssh', ['-c', 'gpg.format=ssh', '-c', `user.signingkey=${ssh}`, '-c', 'commit.gpgsign=true']),
    pinned: () => commit('pinned', ['-c', 'gpg.format=openpgp', '-c', `user.signingkey=${pinned}`, '-c', 'commit.gpgsign=true']),
    other: () => commit('other', ['-c', 'gpg.format=openpgp', '-c', `user.signingkey=${other}`, '-c', 'commit.gpgsign=true']),
    unsigned: () => commit('unsigned', []),
  };
  // The check runs with the signer's GnuPG home as the caller's: it must not count.
  const check = (...extra) =>
    spawnSync(script, [signers, base, 'HEAD', ...extra], { cwd: repo, env: { ...gitEnv, GNUPGHOME: gnupg }, encoding: 'utf8' });
  return { signed, check, gpgKeys, repo, gnupg, dir };
}

test('passes: SSH-signed by an allowed key, and GPG-signed by a key in the GPG keys file', opts, (t) => {
  const { signed, check, gpgKeys } = setup(t);
  signed.ssh();
  signed.pinned();
  const r = check(gpgKeys);
  assert.equal(r.status, 0, r.stdout + r.stderr);
  assert.match(r.stdout, /^All 2 commits in .* are signed by an allowed key\.$/m);
});

test('fails: GPG-signed by a key not in the file, or without a GPG keys file, whatever the caller trusts', opts, (t) => {
  const { signed, check, gpgKeys } = setup(t);
  signed.ssh();
  signed.other();
  for (const extra of [[gpgKeys], []]) {
    const r = check(...extra);
    assert.equal(r.status, 1, `${extra}: ${r.stdout}${r.stderr}`);
    assert.match(r.stdout, /other \(committer Dev <dev@example.com>\): not signed by an allowed key/);
  }
  const { signed: s2, check: check2 } = setup(t);
  s2.pinned();
  assert.equal(check2().status, 1, 'a pinned key counts only through the GPG keys file');
});

test('fails: an unsigned commit', opts, (t) => {
  const { signed, check, gpgKeys } = setup(t);
  signed.unsigned();
  const r = check(gpgKeys);
  assert.equal(r.status, 1);
  assert.match(r.stdout, /not signed by an allowed key \(git %G\? = N\)/);
});

test('fails: a GPG keys file that is missing or has no keys, and bad arguments', opts, (t) => {
  const { check } = setup(t);
  const r = check('/nonexistent/gpg-keys.asc');
  assert.equal(r.status, 1);
  assert.match(r.stderr, /the commit GPG keys file .* is missing or has no keys\./);
  assert.equal(spawnSync(script, ['a', 'b'], { encoding: 'utf8' }).status, 2);
});

test('fails: an unpinned GPG key, even when the caller\'s git config points gpg at its own keyring', opts, (t) => {
  const { signed, check, gpgKeys, repo, gnupg, dir } = setup(t);
  signed.other();
  // A gpg wrapper that ignores GNUPGHOME and reads the signer's keyring, which trusts the key.
  const wrapper = path.join(dir, 'gpg-wrapper');
  writeFileSync(wrapper, `#!/bin/sh\nexec gpg --homedir '${gnupg}' "$@"\n`);
  execFileSync('chmod', ['+x', wrapper]);
  execFileSync('git', ['config', 'gpg.openpgp.program', wrapper], { cwd: repo });
  execFileSync('git', ['config', 'gpg.program', wrapper], { cwd: repo });
  const r = check(gpgKeys);
  assert.equal(r.status, 1, r.stdout + r.stderr);
  assert.match(r.stdout, /not signed by an allowed key/);
});
