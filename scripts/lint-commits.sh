#!/usr/bin/env bash
# Lints the message of every commit scripts/pr-commits.sh lists for a pull request, with
# commitlint (commitlint.config.js). CI runs it on each pull request (.github/workflows/commitlint.yml).
#
# Usage, after `npm ci`:
#
#   scripts/lint-commits.sh <base sha> <head sha>
#
# commitlint's own `--from`/`--to` takes one lower bound, which can't express "minus the pre-v1
# commits" (scripts/pr-commits.sh), so each message goes to commitlint on stdin. Merge commits
# (`Merge ... into ...`) are skipped by the ignores in commitlint.config.js, which turns
# commitlint's default ignores off.
# Warnings are printed and don't fail; an error in any commit fails the run.
set -euo pipefail

if [ "$#" -ne 2 ]; then
    echo "usage: $0 <base sha> <head sha>" >&2
    exit 2
fi
# The git commands run in the current directory's repository; commitlint and its config are this
# checkout's.
repo=$(cd "$(dirname "$0")/.." && pwd)
commitlint=$repo/node_modules/.bin/commitlint
config=$repo/commitlint.config.js
if [ ! -x "$commitlint" ]; then
    echo "error: $commitlint is missing. Run npm ci first." >&2
    exit 1
fi

# Captured first, so that a bad range fails here (set -e) rather than reading as no commits.
commits=$("$repo/scripts/pr-commits.sh" "$1" "$2")

count=0
failed=()
while read -r commit; do
    [ -n "$commit" ] || continue
    count=$((count + 1))
    echo "--- $(git log -1 --format='%h %s' "$commit")"
    if ! git log -1 --format=%B "$commit" | "$commitlint" --config "$config" --verbose; then
        failed+=("$(git log -1 --format='%h %s' "$commit")")
    fi
done <<<"$commits"

if [ "${#failed[@]}" -ne 0 ]; then
    echo "${#failed[@]} of $count commit messages fail commitlint:" >&2
    printf '  %s\n' "${failed[@]}" >&2
    exit 1
fi
echo "All $count commit messages pass commitlint."
