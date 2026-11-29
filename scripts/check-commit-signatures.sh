#!/usr/bin/env bash
# Checks that every commit scripts/pr-commits.sh lists for a pull request (`base..head` minus the
# pre-v1 commits), merge commits included, has a good SSH signature by a key in an allowed-signers
# file. CI runs it on each pull request (.github/workflows/authenticate-commits.yml).
#
# Usage:
#
#   scripts/check-commit-signatures.sh <allowed signers file> <base sha> <head sha>
#
# The file is in ssh-keygen's allowed-signers format (`man ssh-keygen`, "ALLOWED SIGNERS"), one
# `<principal> namespaces="git" <key type> <key>` line per key. A commit passes only if git reports
# `G`: a good signature by a key in the file. Unsigned commits (`N`), unknown keys, GPG or X.509
# signatures, and bad or unverifiable signatures all fail. The check is of the key only: it doesn't
# tie the key to the commit's author or committer.
set -euo pipefail

if [ "$#" -ne 3 ]; then
    echo "usage: $0 <allowed signers file> <base sha> <head sha>" >&2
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

# Captured first, so that a bad range fails here (set -e) rather than reading as no commits.
commits=$("$(dirname "$0")/pr-commits.sh" "$base" "$head")

count=0
failed=0
while read -r commit; do
    [ -n "$commit" ] || continue
    count=$((count + 1))
    status=$(git -c gpg.ssh.allowedSignersFile="$signers" log -1 --format=%G? "$commit")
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
