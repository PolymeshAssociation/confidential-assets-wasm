#!/usr/bin/env bash
# Checks that every commit scripts/pr-commits.sh lists for a pull request (`base..head` minus the
# pre-v1 commits), merge commits included, has a good signature by an allowed key: an SSH key in an
# allowed-signers file, or a GPG key in a file of armored public keys. CI runs it on each pull
# request (.github/workflows/authenticate-commits.yml).
#
# Usage:
#
#   scripts/check-commit-signatures.sh <allowed signers file> <base sha> <head sha> [<GPG keys file>]
#
# The allowed signers file is in ssh-keygen's allowed-signers format (`man ssh-keygen`, "ALLOWED
# SIGNERS"), one `<principal> namespaces="git" <key type> <key>` line per key. The GPG keys file
# holds the armored public keys (`gpg --armor --export <fingerprint>`) of contributors who sign
# with GPG; the check imports them, and only them, into a throwaway GnuPG home with full trust, so
# the caller's own keyring never counts. git runs gpg and ssh-keygen whatever the caller's git
# config names, and no X.509 verifier. A commit passes only if git reports `G`, a good signature by
# a key in one of the files, and, for a GPG signature, its primary key is one of the file's. Unsigned commits (`N`), unknown keys, X.509 signatures, and bad or
# unverifiable signatures all fail. The check is of the key only: it doesn't tie the key to the
# commit's author or committer.
set -euo pipefail

if [ "$#" -ne 3 ] && [ "$#" -ne 4 ]; then
    echo "usage: $0 <allowed signers file> <base sha> <head sha> [<GPG keys file>]" >&2
    exit 2
fi
# Checked before realpath, which fails on a missing file with a less helpful message.
if [ ! -f "$1" ] || ! grep -qE '^[^#[:space:]]' "$1"; then
    echo "error: the allowed signers file $1 is missing or has no keys." >&2
    exit 1
fi
signers=$(realpath "$1")
base=$2
head=$3

# A throwaway GnuPG home holding only the GPG keys file's keys, each with ultimate trust.
GNUPGHOME=$(mktemp -d)
export GNUPGHOME
trap 'gpgconf --kill all >/dev/null 2>&1 || true; rm -rf "$GNUPGHOME"' EXIT
if [ "$#" -eq 4 ]; then
    if [ ! -f "$4" ] || ! grep -q -- '-----BEGIN PGP PUBLIC KEY BLOCK-----' "$4"; then
        echo "error: the commit GPG keys file $4 is missing or has no keys." >&2
        exit 1
    fi
    gpg --batch --quiet --import "$4"
    # Trust each primary key: the fpr record right after a pub record.
    gpg --batch --with-colons --list-keys |
        awk -F: '$1 == "pub" { p = 1; next } $1 == "fpr" && p { print $10 ":6:" } { p = 0 }' |
        gpg --batch --quiet --import-ownertrust
fi
# The pinned primary keys' fingerprints, one per line (none without a GPG keys file).
pinned=$(gpg --batch --with-colons --list-keys 2>/dev/null |
    awk -F: '$1 == "pub" { p = 1; next } $1 == "fpr" && p { print $10 } { p = 0 }')
# The verifiers git runs, whatever the caller's git config says: gpg (in the throwaway home),
# ssh-keygen, and no X.509.
verify=(-c gpg.program=gpg -c gpg.openpgp.program=gpg -c gpg.x509.program=false
    -c gpg.ssh.program=ssh-keygen -c gpg.ssh.allowedSignersFile="$signers")

# Captured first, so that a bad range fails here (set -e) rather than reading as no commits.
commits=$("$(dirname "$0")/pr-commits.sh" "$base" "$head")

count=0
failed=0
while read -r commit; do
    [ -n "$commit" ] || continue
    count=$((count + 1))
    # %G? %GF %GP: the verdict, the signing key's fingerprint, and its primary key's (OpenPGP).
    read -r status key primary < <(git "${verify[@]}" log -1 --no-show-signature --format='%G? %GF %GP' "$commit")
    # An OpenPGP signature also needs its primary key among the pinned keys; an SSH one's key
    # fingerprint is SHA256:..., checked against the allowed signers file by ssh-keygen.
    if [ "$status" = "G" ] && [[ "$key" != SHA256:* ]] && ! grep -qxF -- "${primary:-none}" <<<"$pinned"; then
        status="G, but not by a pinned GPG key"
    fi
    if [ "$status" != "G" ]; then
        failed=$((failed + 1))
        echo "::error::$(git log -1 --format='%h %s (committer %cn <%ce>)' "$commit"): not signed by an allowed key (git %G? = $status)"
    fi
done <<<"$commits"

if [ "$failed" -ne 0 ]; then
    echo "$failed of $count commits in $base..$head (pre-v1 commits excluded) aren't signed by an allowed key." >&2
    exit 1
fi
echo "All $count commits in $base..$head (pre-v1 commits excluded) are signed by an allowed key."
