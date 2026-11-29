#!/usr/bin/env bash
# Checks the code a release adds, before it is tagged and again before its deployment is approved
# (RELEASING.md, 3.1 step 1 and 3.4 step 11). Every commit in `<prev>..<sha>`, merge commits
# included, must:
#
# - have a good SSH signature by a key in the commit-signers file (git `%G?` = `G`); and
# - be covered by an approval. That is, in a pull request merged into a release branch:
#   - the commit is one of the pull request's commits;
#   - the approval was given on that commit or a descendant of it (the review's `commit.oid`), so
#     an approval of an older head doesn't cover commits pushed after it;
#   - it is the approver's latest review that isn't a comment, so a withdrawn approval (changes
#     requested later, or dismissed) doesn't count;
#   - the approver has write access to the repository (admin, maintain or write), and is neither
#     the pull request's author nor one of the commit's GitHub authors.
#   A pull request that only mentions the SHA in its text doesn't count.
#
# What it doesn't prove: that the approver read each commit. An approval shows only that a writer
# other than the authors approved a head containing the commit, and one approval of a large pull
# request covers all its commits.
#
# Usage, in a clone with the history of both commits:
#
#   scripts/check-release-range.sh <commit signers file> <prev> <sha>
#
# `<prev>` is the last release (its tag, or for the first beta the 0.1.0 commit) and `<sha>` the
# commit to be released. The commit-signers file is the whole of the ALLOWED_COMMIT_SIGNERS
# repository variable, in ssh-keygen's allowed-signers format. Environment:
#
#   GH_REPO            the GitHub repository (default PolymeshAssociation/confidential-assets-wasm).
#                      gh's own variable, so it is passed as --repo and printed in the result.
#   RELEASE_BRANCHES   the branches whose merged pull requests count, space-separated (default
#                      release/v1). main isn't a default: the release/v1 -> main pull request
#                      contains every commit, and its approval would cover them all.
#
# CI's own commit checks run a pull request's own scripts, so a pull request can change them. This
# check is the boundary instead, so the runbook runs it from the last release's tree
# (`git show <prev>:scripts/check-release-range.sh`), not from the commit it checks, and with the
# maintainer's own signer file and gh login. It reads no other file of the repository.
#
# The pull requests come from `gh pr list --search <sha>`, which finds the pull requests that
# contain a commit whatever their branch, with `--base` keeping those merged into a release
# branch. GitHub's `commits/<sha>/pulls` API isn't used: it reports merged pull requests only for
# commits on the default branch, and beta commits are on release/v1. gh fetches at most 100
# commits and 100 reviews of a pull request, so a pull request with 100 or more of either fails
# the check rather than being read in part. These gh look-ups, and the collaborator permission
# look-up, have not yet been run against GitHub.
#
# The approved commits must be in the clone: the script doesn't fetch, and an approval whose commit
# is missing doesn't count (the error gives the `git fetch` command). Every string that comes from
# the repository or from GitHub (subjects, logins) is printed with anything outside printable ASCII
# replaced by `?`, so that a commit subject can't move the cursor or hide text on the terminal.
#
# Runs on bash 3.2 and later: no associative arrays, and no expansion of an empty array.
#
# Exits 0 only when every commit passes; 1 when any commit fails, or a look-up fails; 2 on bad
# usage.
set -euo pipefail

usage="usage: scripts/check-release-range.sh <commit signers file> <prev> <sha>"
if [ "$#" -ne 3 ]; then
    echo "$usage" >&2
    exit 2
fi
if [ ! -f "$1" ] || ! grep -qE '^[^#[:space:]]' "$1"; then
    echo "error: the commit signers file $1 is missing or has no keys." >&2
    exit 1
fi
signers=$(realpath "$1")
repo=${GH_REPO:-PolymeshAssociation/confidential-assets-wasm}
# Set but empty is an error, not the default.
read -r -a branches <<<"${RELEASE_BRANCHES-release/v1}" || true
if [ "${#branches[@]}" -eq 0 ]; then
    echo "error: RELEASE_BRANCHES is set but empty." >&2
    exit 1
fi
if ! command -v gh >/dev/null; then
    echo "error: gh (the GitHub CLI) is not installed." >&2
    exit 1
fi

for ref in "$2" "$3"; do
    if [ -z "$ref" ] || ! git rev-parse --verify --quiet "$ref^{commit}" >/dev/null; then
        echo "error: '$ref' is not a commit in this clone. Run git fetch origin --tags first." >&2
        exit 1
    fi
done
prev=$(git rev-parse "$2^{commit}")
sha=$(git rev-parse "$3^{commit}")
range="${prev:0:12}..${sha:0:12}"
if ! git merge-base --is-ancestor "$prev" "$sha"; then
    echo "error: $2 is not an ancestor of $3, so $2..$3 isn't the code since the last release." >&2
    exit 1
fi

# Captured first, so that a git failure stops here (set -e) rather than reading as no commits.
commits=$(git rev-list "$prev..$sha")
if [ -z "$commits" ]; then
    echo "error: $range has no commits: there is nothing to release." >&2
    exit 1
fi

# Prints its argument with every byte outside printable ASCII replaced by `?`: control
# characters (ESC, CR, ...), and any non-ASCII byte, which covers the C1 controls in UTF-8 too.
clean() {
    printf '%s' "$1" | LC_ALL=C tr -c '\040-\176' '?'
}

# gh reads nothing from stdin here; </dev/null keeps it off the loop's list of commits.
# Prints "<pull request numbers>" for the commit's merged pull requests into the branch.
merged_prs() {
    gh pr list --repo "$repo" --state merged --base "$2" --search "$1" \
        --json number --jq '[.[].number | tostring] | join(" ")' </dev/null
}
# Prints a pull request's author, how many commits and reviews gh returned, its commits with their
# GitHub authors' logins, and each approval that is its reviewer's latest non-comment review, one
# per line:
#   author <login>
#   count <commits> <reviews>
#   commit <oid> <login>,<login>,... (or -)
#   approval <login> <commit oid of the review, or ->
pr_reviews() {
    gh pr view "$1" --repo "$repo" --json author,commits,reviews --jq '
        "author \(.author.login)",
        "count \(.commits | length) \(.reviews | length)",
        (.commits[] | "commit \(.oid) \([.authors[]? | .login // empty] | if length == 0 then "-" else join(",") end)"),
        ([.reviews[] | select(.state != "COMMENTED" and .state != "PENDING")]
            | group_by(.author.login) | map(sort_by(.submittedAt) | last) | .[]
            | select(.state == "APPROVED") | "approval \(.author.login) \(.commit.oid // "-")")' </dev/null
}

# Sets `perm` to the approver's permission on the repository (admin, maintain, write, triage, read
# or none), looked up once per login. Runs in this shell, not in $(...), so that the cache keeps
# its entries and a failed look-up ends the run.
perm_cache=
perm=
permission() {
    local login=$1
    perm=$(printf '%s' "$perm_cache" | awk -v l="$login" '$1 == l { print $2; exit }')
    if [ -z "$perm" ]; then
        if ! perm=$(gh api "repos/$repo/collaborators/$login/permission" --jq .permission </dev/null); then
            echo "error: gh api failed to look up $(clean "$login")'s permission on $repo." >&2
            exit 1
        fi
        perm=$(clean "${perm:-none}")
        perm_cache="$perm_cache$login $perm"$'\n'
    fi
}

sha_re='^[0-9a-f]{40}$'
login_re='^[A-Za-z0-9-]+$'
count=0
problems=()
while read -r commit; do
    count=$((count + 1))
    line=$(clean "$(git log -1 --format='%h %s' "$commit")")
    status=$(git -c gpg.ssh.allowedSignersFile="$signers" log -1 --format=%G? "$commit")
    echo "$status $line"
    if [ "$status" != "G" ]; then
        problems+=("$line: not signed by an allowed key (git %G? = $status)")
    fi

    reviewed=no
    hints=()
    for branch in "${branches[@]}"; do
        if ! prs=$(merged_prs "$commit" "$branch"); then
            echo "error: gh pr list failed for $commit into $(clean "$branch")." >&2
            exit 1
        fi
        for n in $prs; do
            if ! [[ $n =~ ^[0-9]+$ ]]; then
                echo "error: gh pr list returned $(clean "$n"), not a pull request number." >&2
                exit 1
            fi
            if ! reviews=$(pr_reviews "$n"); then
                echo "error: gh pr view failed for #$n." >&2
                exit 1
            fi
            author=
            in_pr=no
            commit_authors=
            ncommits=
            nreviews=
            approvals=()
            while read -r kind a b; do
                case $kind in
                    author) author=$a ;;
                    count)
                        ncommits=$a
                        nreviews=$b
                        ;;
                    commit)
                        if [ "$a" = "$commit" ]; then
                            in_pr=yes
                            commit_authors=",$b,"
                        fi
                        ;;
                    approval) approvals+=("$a $b") ;;
                    "") ;;
                    *)
                        echo "error: unexpected gh pr view output for #$n." >&2
                        exit 1
                        ;;
                esac
            done <<<"$reviews"
            pr="#$n into $(clean "$branch") by $(clean "$author")"
            if ! [[ $ncommits =~ ^[0-9]+$ && $nreviews =~ ^[0-9]+$ ]]; then
                echo "error: unexpected gh pr view output for #$n." >&2
                exit 1
            fi
            if [ "$ncommits" -ge 100 ] || [ "$nreviews" -ge 100 ]; then
                echo "  $pr: $ncommits commits and $nreviews reviews, too many to read in full"
                hints+=("  #$n: gh returns at most 100 commits and 100 reviews; check this pull request by hand")
                continue
            fi
            if [ "$in_pr" != yes ]; then
                echo "  $pr: this commit isn't one of its commits"
                continue
            fi
            if [ "${#approvals[@]}" -eq 0 ]; then
                echo "  $pr: no standing approval"
                continue
            fi
            for approval in "${approvals[@]}"; do
                read -r login oid <<<"$approval"
                who=$(clean "$login")
                if [ "$login" = "$author" ]; then
                    echo "  $pr: $who approved their own pull request, which doesn't count"
                    continue
                fi
                case $commit_authors in
                    *",$login,"*)
                        echo "  $pr: $who is an author of this commit, so their approval doesn't count"
                        continue
                        ;;
                esac
                if ! [[ $login =~ $login_re ]]; then
                    echo "  $pr: approval by $who, which isn't a user login, doesn't count"
                    continue
                fi
                permission "$login"
                case $perm in
                    admin | maintain | write) ;;
                    *)
                        echo "  $pr: $who has $perm access, not write, so their approval doesn't count"
                        continue
                        ;;
                esac
                if ! [[ $oid =~ $sha_re ]]; then
                    echo "  $pr: $who's approval names no commit"
                    hints+=("  #$n: $who's approval has no commit oid, so it can't be checked")
                elif ! git cat-file -e "$oid^{commit}" 2>/dev/null; then
                    echo "  $pr: $who approved ${oid:0:12}, which isn't in this clone"
                    hints+=("  #$n: fetch the approved commit, then run the check again: git fetch origin $oid (or git fetch origin refs/pull/$n/head)")
                elif git merge-base --is-ancestor "$commit" "$oid"; then
                    reviewed=yes
                    echo "  $pr: $who ($perm) approved ${oid:0:12}, which contains this commit"
                else
                    echo "  $pr: $who approved ${oid:0:12}, which doesn't contain this commit (an older head)"
                fi
            done
        done
    done
    if [ "$reviewed" != yes ]; then
        problems+=("$line: no approval by a writer other than its authors covers it, in a pull request merged into ${branches[*]}")
        [ "${#hints[@]}" -eq 0 ] || problems+=("${hints[@]}")
    fi
done <<<"$commits"

if [ "${#problems[@]}" -ne 0 ]; then
    printf '%s\n' "${problems[@]}" >&2
    echo "The check failed for the $count commits of $range. Stop: see RELEASING.md, 3.1 step 1." >&2
    exit 1
fi
echo "All $count commits in $range are signed by an allowed key, and each is covered by an approval by a writer other than its authors, in a pull request of $repo merged into ${branches[*]}."
