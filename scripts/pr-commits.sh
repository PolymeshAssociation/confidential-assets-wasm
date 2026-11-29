#!/usr/bin/env bash
# Prints the commits a pull request's commit checks cover, one SHA per line, merge commits
# included: commitlint (scripts/lint-commits.sh) and the signature check
# (scripts/check-commit-signatures.sh) both check exactly this list.
#
# Usage, in a clone with the full history (actions/checkout with fetch-depth: 0):
#
#   scripts/pr-commits.sh <base sha> <head sha>
#
# The list is `base..head` minus the ancestors of b414b43, b414b43 included:
# `git rev-list <head> ^<base> ^b414b43`. The history of release/v1 starts with 5 commits from
# before v1 (b414b43 and its 4 ancestors that main didn't have). They aren't Conventional Commits,
# they were signed before there was a list of allowed commit signers, and they can't be rewritten
# without rewriting all of release/v1. A release/v1 -> main PR would otherwise check them.
#
# They are excluded by ancestry, not by picking a lower bound: once main has a commit that
# release/v1 lacks (a hotfix merged into release/v1, say), neither the merge base nor b414b43 is
# an ancestor of the other, and `<either>..head` would still hold the other side's commits.
#
# `^b414b43` is added only when the head contains b414b43. Otherwise the pre-v1 commits aren't in
# the range anyway, and b414b43 may not exist in the clone.
set -euo pipefail

if [ "$#" -ne 2 ]; then
    echo "usage: $0 <base sha> <head sha>" >&2
    exit 2
fi
base=$1
head=$2

# The last pre-v1 commit on release/v1.
FLOOR=b414b4393b6cddad837d64b65bffd2b19c2520a6

exclude=("^$base")
if git merge-base --is-ancestor "$FLOOR" "$head" 2>/dev/null; then
    exclude+=("^$FLOOR")
fi
git rev-list "$head" "${exclude[@]}"
