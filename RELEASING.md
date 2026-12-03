# Releasing `@polymesh/dart-wasm`

This is the release runbook. A release maintainer, or anyone following it for a maintainer,
follows it step by step. Each step gives the command, the output to expect, and what to do when
it fails.
The design, and the reasons behind it, are in [docs/RELEASE_DESIGN.md](docs/RELEASE_DESIGN.md).

In short:

1. `npm run release:prepare -- <version>` bumps the version and writes the changelog section.
2. You review and edit the section, then commit it as a signed `chore(release): v<version>`.
3. The commit goes through a pull request. When it is green, you fast-forward the branch to it.
4. You push a signed `v<version>` tag. The `Release` workflow (`.github/workflows/release.yml`)
   checks the tag, builds and tests the package, and waits for a second release maintainer to
   approve. Then it publishes to npm, with provenance, and creates the GitHub release.

Some steps need a release maintainer in person: anything signed with their key (commits and tags,
a FIDO touch), anything on npm done by hand, and approving a deployment. They are marked
**(maintainer)**. Anyone following the runbook for a maintainer can run every other step, and
must stop and hand over at those.

## Contents

1. [Preconditions](#1-preconditions)
2. [A beta release](#2-a-beta-release)
3. [A stable release](#3-a-stable-release)
4. [Checks after publishing](#4-checks-after-publishing)
5. [When a release fails](#5-when-a-release-fails)
6. [Unsigned local commits: reword and re-sign](#6-unsigned-local-commits-reword-and-re-sign)

## 1. Preconditions

Check all of these before a release. If one isn't true, stop and fix it first.

- **You are a release maintainer**: on the bypass list of the `v*` tag ruleset, so you can push
  release tags, and a required reviewer of the `release` environment. Both are repository
  settings, kept by the repository's admins.
- **Your SSH signing key is in the `ALLOWED_SIGNERS` repository variable** (for tags) and in
  `ALLOWED_COMMIT_SIGNERS` (for commits). git signs with it:

  ```bash
  git config gpg.format          # expect: ssh
  git config user.signingkey     # expect: your key, e.g. a sk-ssh-ed25519 FIDO key
  ```

- **Two allowed-signers files, for local signature checks.** git can only report a good
  signature for keys listed in an allowed-signers file. Make two files, each holding the whole of a
  repository variable, not just your own line. Commits and tags are often signed by another
  maintainer, and with only your own key git reports their signatures as `U`.

  ```bash
  mkdir -p ~/.config/dart-wasm
  gh variable get ALLOWED_COMMIT_SIGNERS --repo PolymeshAssociation/confidential-assets-wasm \
    > ~/.config/dart-wasm/commit-signers     # every key allowed to sign commits
  gh variable get ALLOWED_SIGNERS --repo PolymeshAssociation/confidential-assets-wasm \
    > ~/.config/dart-wasm/tag-signers        # the release maintainers' tag-signing keys
  gh variable get ALLOWED_COMMIT_GPG_KEYS --repo PolymeshAssociation/confidential-assets-wasm \
    > ~/.config/dart-wasm/commit-gpg-keys.asc   # GPG keys allowed to sign commits; may be empty
  grep -c 'namespaces="git"' ~/.config/dart-wasm/commit-signers ~/.config/dart-wasm/tag-signers
  ```

  Each count must be at least 1 (`tag-signers` should have one line per release maintainer key).
  If `gh variable get` is refused, copy each value from repository *Settings* → *Secrets and
  variables* → *Actions* → *Variables* instead. Fetch them again whenever a key is added or
  removed. The commands below pass the right file to each check with
  `git -c gpg.ssh.allowedSignersFile=<file>`: `commit-signers` for commits (`%G?`), `tag-signers`
  for tags (`git tag -v`), the same lists CI's `commit-signatures` check and `verify` job use.

  `ALLOWED_COMMIT_GPG_KEYS` holds the armored public keys of contributors who sign commits with
  GPG (add one with `gpg --armor --export <fingerprint>`). The `%G?` commands below read SSH
  signatures only; a GPG-signed commit shows `U` or `E` there unless its key is in your own keyring.
  `scripts/check-commit-signatures.sh` and the range check take `commit-gpg-keys.asc` as a last
  argument, import those keys alone into a throwaway GnuPG home, and judge GPG signatures with
  them: trust their verdict for a GPG-signed commit.

  What git's `%G?` letter means for a commit:
  - `G`: a good signature by a key in the file. Go on.
  - `U`: a good signature, but by a key that isn't in the file. Fetch the file again first; if it
    is still `U`, stop: CI's `commit-signatures` check would fail it too.
  - `N`: no signature. Stop.
  - `B`: a bad signature (the commit doesn't match it). Stop, and tell the other maintainers.
  - `X`: a good signature that has expired. `Y`: a good signature by a key that has expired.
    `R`: a good signature by a key that has been revoked. `E`: git couldn't check it (for example,
    the key is missing). Stop, and find out why.

  For a tag, `git tag -v` must **exit 0** and print `Good "git" signature for <email> ...`, with
  the email of a release maintainer. Check the exit status, not only the text: the commands below
  end in `&& echo verified`, because a signature by a key that isn't in the file still prints a
  line that begins `Good "git" signature`, followed by `No principal matched`, and then exits
  non-zero. Anything other than `verified` (no signature, `No principal matched`, `Could not
  verify`) means stop: the `verify` job would refuse the tag.
- **Tools**: git, Node.js 22 or later with npm, and the GitHub CLI (`gh`), logged in. Releases
  build in CI.
- **npm**: nothing to set up. The workflow publishes through npm trusted publishing, with no
  token. The package's only npm maintainer is the `polymesh` account, so the npm steps done by
  hand (deprecating a version, moving a dist-tag, in [section 5](#5-when-a-release-fails)) are
  done logged in as `polymesh`, with its 2FA.

## 2. A beta release

Betas are released from `release/v1` and get the npm dist-tag `beta`. The example is
`1.0.0-beta.1`; for the next beta, use `1.0.0-beta.2`, and so on. A version is `X.Y.Z` or
`X.Y.Z-beta.N` with no leading zeros. Anything else (`-rc.1`, `-beta1`) is refused by both
`release:prepare` and the workflow.

### 2.1 Prepare the release commit

1. Start a branch from the current `release/v1`:

   ```bash
   git fetch origin
   git switch -c release-1.0.0-beta.1 origin/release/v1
   git status                # expect: nothing to commit, working tree clean
   npm ci
   ```

   Then check the code this release adds: every commit from the last release to the head of
   `release/v1`. CI's `commit-signatures` and `commit-messages` checks run the target branch's
   scripts, so a pull request can't change the check that runs on it, but a merged pull request
   changes them for the next one, and an admin can merge past them. This check runs on your
   machine, with your own copy of the signer list. What it checks is in
   [docs/RELEASE_DESIGN.md, The range check](docs/RELEASE_DESIGN.md#the-range-check).

   **a. Set `sha` and `prev`.** `prev` is the last published release:

   ```bash
   sha=$(git rev-parse origin/release/v1)
   prev=$(git describe --tags --abbrev=0 --match 'v*' "$sha")   # the last release tag
   ```

   Every commit in the range must have come through a reviewed pull request merged into
   `release/v1`. One that didn't fails the check, and takes the manual-review path under "No
   approval covers a commit" below.

   **b. Check that `prev` is the last published release.** For a release tag:

   ```bash
   echo "prev=$prev sha=$sha"
   git -c gpg.ssh.allowedSignersFile="$HOME/.config/dart-wasm/tag-signers" \
     tag -v "$prev" && echo "prev tag verified"
   [ "$(npm view "@polymesh/dart-wasm@${prev#v}" version)" = "${prev#v}" ] &&
     echo "prev is published"
   ```

   Expect `prev tag verified` and `prev is published`, and check that `prev` is the release you
   know was published last. If `prev is published` is missing, `prev` is a release that never
   reached npm (a rejected or failed deployment, see [section 5](#5-when-a-release-fails)). Step
   back to the tag before it, and run step b again:

   ```bash
   prev=$(git describe --tags --abbrev=0 --match 'v*' "$prev^")
   ```

   Repeat until both lines print. If anything here doesn't match, stop: the range below would
   start at the wrong commit.

   **c. Run the range check:**

   ```bash
   dir=$(mktemp -d)
   [ -n "$dir" ] && [ -n "$prev" ] &&
     git show "$prev:scripts/check-release-range.mjs" > "$dir/check-release-range.mjs" &&
     node "$dir/check-release-range.mjs" "$HOME/.config/dart-wasm/commit-signers" "$prev" "$sha"
   echo "range check exit status: $?"   # must be 0
   rm -rf "$dir"
   ```

   If the range has GPG-signed commits, add `"$HOME/.config/dart-wasm/commit-gpg-keys.asc"` as a
   fourth argument; the copy at `$prev` takes it from the first release whose script does.

   This runs `scripts/check-release-range.mjs` as it was at the last release, not as it is on
   `release/v1`, so a pull request since then can't change it.

   For each commit in `$prev..$sha` it prints git's `%G?` letter, the short SHA and the subject,
   then each pull request merged into `release/v1` that the search finds, with its author and each
   approval. Anything taken from the repository or from GitHub is printed with non-printable
   characters as `?`. Expect, last:

   ```
   All <n> commits in <prev>..<sha> are signed by an allowed key, and each is covered by an approval by a writer other than its authors, in a pull request of PolymeshAssociation/confidential-assets-wasm merged into release/v1.
   range check exit status: 0
   ```

   **Go by the exit status**, not only the text: anything other than `range check exit status: 0`
   means stop. The script then lists each problem. If an approval's commit isn't in your clone,
   it says so and gives the `git fetch origin <oid>` command to run before checking again. A pull
   request with 100 or more commits or reviews can't be read in full, and fails the check: review
   its commits by hand, as for a commit with no approval below.

   If the script changed in the range (`git diff "$prev" "$sha" --
   scripts/check-release-range.mjs` prints a diff), review that change too: the next release runs
   the new version.

   Every commit must show `G`, and must be covered by an approval. If not:
   - **A line isn't `G`** (`U`: fetch the signer file again first; see the letters in
     [Preconditions](#1-preconditions)): stop, and don't release. An unsigned or unknown-signed
     commit on `release/v1` means `commit-signatures` was bypassed or changed. Tell the other
     maintainers. Look at the pull request that brought the commit in, and at whether it changed
     `scripts/check-commit-signatures.sh`, `scripts/pr-commits.sh` or `.github/workflows/`. Go on
     only when the maintainers have reviewed the commit's diff (`git show <sha>`) and agreed it is
     genuine, and say so in the release pull request. Otherwise revert it through a reviewed pull
     request, then start again.
   - **No approval covers a commit** (no merged pull request, no approval by a writer other than
     its authors, or only an approval of an older head): stop. The commit reached `release/v1`
     without review. Get a second maintainer to review its diff (`git show <sha>`) now. If it is
     fine, say so in the release pull request and go on. If not, revert it through a reviewed
     pull request, then start again.

2. Bump the version and write the changelog section:

   ```bash
   npm run release:prepare -- 1.0.0-beta.1
   ```

   This runs `scripts/bump-version.mjs`. Expect:

   ```
   Set polymesh-dart-wasm to 1.0.0-beta.1 in Cargo.toml, Cargo.lock, package.json and package-lock.json.
   Inserted the 1.0.0-beta.1 section into CHANGELOG.md. Review and edit it, then commit:
     git commit -S -m "chore(release): v1.0.0-beta.1" Cargo.toml Cargo.lock package.json package-lock.json CHANGELOG.md
   ```

   `git status` now shows exactly those five files changed. If it fails:
   - `CHANGELOG.md already has a section for 1.0.0-beta.1`: you have run it before. To redo it,
     run `git checkout CHANGELOG.md` and run it again.
   - `... is not a release version`: fix the version you typed.
   - `git-cliff ... 2.14.2 is required`: run `npm ci` again.
   - `warning: git-cliff found no Conventional Commits`: there is nothing to release, or the
     commits aren't Conventional. Write the section by hand, or stop.

3. Review and edit the new `## [1.0.0-beta.1] - <date>` section of `CHANGELOG.md`. This is a human
   decision for a crypto library, so read it properly:
   - Is every change that breaks a caller, a key format, a proof encoding or stored data under
     **Breaking changes**? Move entries there if not, and check that `MIGRATION.md` has a row for
     each.
   - Reword entries so that a user of the package understands them. Drop noise if you like.
   - Keep the heading line `## [1.0.0-beta.1] - <date>` as it is. The workflow finds the release
     notes by it (`scripts/changelog-section.mjs`), and fails if the section is missing or empty.
   - Don't edit the older sections.

   Then check the result:

   ```bash
   node scripts/changelog-section.mjs 1.0.0-beta.1   # prints the section: these are the release notes
   node scripts/check-changelog.mjs                  # checks cliff.toml and the CHANGELOG.md header
   ```

4. **(maintainer)** Commit, signed:

   ```bash
   git commit -S -m "chore(release): v1.0.0-beta.1" Cargo.toml Cargo.lock package.json package-lock.json CHANGELOG.md
   git -c gpg.ssh.allowedSignersFile="$HOME/.config/dart-wasm/commit-signers" \
     log -1 --format='%h %G? %s'      # expect: <sha> G chore(release): v1.0.0-beta.1
   ```

### 2.2 Pull request, then fast-forward

5. Push the branch and open a pull request into `release/v1`:

   ```bash
   git push origin release-1.0.0-beta.1
   gh pr create --base release/v1 --title "chore(release): v1.0.0-beta.1" \
     --body "Release commit for 1.0.0-beta.1. See RELEASING.md."
   ```

6. Wait until every check is green:

   ```bash
   gh pr checks --watch
   ```

   The checks are the `CI` workflow's jobs (`lint`, `native-tests`, `wasm-tests`,
   `browser-tests`, `interop`, `build`, `changelog`, `package`), and the `commit-messages` and
   `commit-signatures` statuses (the `Commit messages` and `Authenticate commits` workflows). If
   one fails, fix it on the branch, re-sign
   ([section 6](#6-unsigned-local-commits-reword-and-re-sign)), and push the rewritten branch
   with `git push --force-with-lease origin release-1.0.0-beta.1`. Then wait again.
   Don't tag a commit that isn't green: the workflow's `verify` job refuses it anyway (`No
   successful .github/workflows/ci.yml run on <sha>`).

   Get a second maintainer to review the pull request, as for any other change.

7. Fast-forward `release/v1` to the pull request's head by pushing it. **Never press GitHub's merge
   button.** On this repository the only method enabled is "Rebase and merge", which rewrites the
   commits and drops their signatures.

   ```bash
   git push origin release-1.0.0-beta.1:release/v1
   ```

   GitHub marks the pull request as merged. If the push is refused as "non-fast-forward",
   `release/v1` has moved on while the pull request was open. Don't rebase the release commit:
   its changelog section was generated before the new commits landed, so it would miss them.
   Close the pull request, delete the branch (`git push origin --delete release-1.0.0-beta.1`,
   then `git switch --detach origin/release/v1 && git branch -D release-1.0.0-beta.1`), and start
   again from [2.1](#21-prepare-the-release-commit). If it is refused because of required status
   checks, the checks haven't passed on this exact commit yet: wait.

### 2.3 Tag

8. Check that the head of `release/v1` is your release commit, and that `ci.yml` passed on it:

   ```bash
   git fetch origin
   sha=$(git rev-parse origin/release/v1)
   git -c gpg.ssh.allowedSignersFile="$HOME/.config/dart-wasm/commit-signers" \
     log -1 --format='%H %G? %s' "$sha"   # expect: <sha> G chore(release): v1.0.0-beta.1
   gh run list --workflow ci.yml --commit "$sha" --status success
   ```

   The last command must list at least one run. From here on, use `"$sha"`, not the branch name:
   if `release/v1` moved after this check, the tag still goes on the commit you checked.

9. **(maintainer)** Make a signed, annotated tag on that commit, check it, and push it:

   ```bash
   git tag -s -a v1.0.0-beta.1 -m v1.0.0-beta.1 "$sha"
   git -c gpg.ssh.allowedSignersFile="$HOME/.config/dart-wasm/tag-signers" \
     tag -v v1.0.0-beta.1 && echo verified   # expect: Good "git" signature for <your email> ..., then verified
   git push origin v1.0.0-beta.1
   ```

   If it doesn't print `verified`, don't push the tag: delete it (`git tag -d v1.0.0-beta.1`) and
   check your signing key (see [Preconditions](#1-preconditions)).

   Push one tag per `git push`. GitHub sends no push event when more than three tags are pushed
   at once, and then no release starts. If the push is refused by a rule, you aren't on the
   tag ruleset's bypass list.

### 2.4 The release workflow

10. The tag push starts the `Release` workflow. Follow it:

    ```bash
    gh run list --workflow release.yml --limit 1
    gh run watch <run id>
    ```

    Its jobs run in this order:
    - `verify` checks the tag (`scripts/check-tag.mjs`): the name, an annotated tag on the
      workflow's commit, a signature by a key in `ALLOWED_SIGNERS`, the branch (`release/v1` for a
      beta, `main` for stable), the version in `Cargo.toml`, `package.json` and
      `package-lock.json`, and a green `ci.yml` run. It prints every problem it finds. Then it
      saves the changelog section as the release notes.
    - `build` builds with `./build.sh --locked`, runs `npm run assemble` and `npm pack ./dist`,
      and smoke-tests the tarball (`scripts/smoke-package.mjs`). Its `Pack the package` step
      prints the tarball's name and npm integrity (`integrity=sha512-...`).
    - `publish` waits for approval in the `release` environment.
    - `github-release` creates the GitHub release after `publish`.

11. **(a second maintainer)** Approve the deployment. Open the run on GitHub, choose *Review
    deployments*, tick `release`, and choose *Approve and deploy*. The maintainer who pushed the
    tag can't approve it. Before approving, check that:
    - the run's commit is the head of `release/v1` (beta) or `main` (stable);
    - the version is the one intended;
    - the run's `release-notes` artifact (on the run's summary page) holds the right changelog
      section;
    - the range check passes. Run it yourself, on your own machine. Set `sha` to the run's commit
      and `prev` to the last release:

      ```bash
      git fetch origin --tags
      sha=$(gh run view <run id> --json headSha --jq .headSha)
      prev=$(git describe --tags --abbrev=0 --match 'v*' "$sha^")   # the last release tag
      ```

      Then run steps b and c of [2.1](#21-prepare-the-release-commit), step 1, unchanged. Check
      that `prev` is the release you know was published last, and that the last line is
      `range check exit status: 0`; anything else means reject. Don't rely on the pull request's
      checks for this: a pull request can change them.

    Write down the integrity that `build` printed. After approval, `publish` prints the integrity
    of the tarball it downloaded (`The tarball is build's, ...` step) and fails if it differs from
    build's. Check that the two match, and, after publishing, that
    `npm view @polymesh/dart-wasm@1.0.0-beta.1 dist.integrity` prints the same value.

    If anything is wrong, choose *Reject*, and see [section 5](#5-when-a-release-fails).

12. `publish` checks that the tarball is `@polymesh/dart-wasm@1.0.0-beta.1`, then runs
    `npm publish <tarball> --provenance --access public --tag beta`. `github-release` then
    creates the release `v1.0.0-beta.1`, marked as a pre-release, with the notes and the tarball.

Then do the [checks after publishing](#4-checks-after-publishing).

## 3. A stable release

A stable release, such as `1.0.0`, comes after a beta has been tried. It is prepared on
`release/v1`, then `main` is fast-forwarded to it, and the tag goes on `main`. It gets the npm
dist-tag `latest`.

1. As in 2.1, step 1, start a branch from `origin/release/v1` and run that step's checks,
   including the range check, before going on: a stable release is checked the same way. Then
   run:

   ```bash
   npm run release:prepare -- 1.0.0 --ignore-tags beta
   ```

   With `--ignore-tags beta`, the `1.0.0` section covers everything since the last stable tag,
   not just the commits since the last beta. With no stable `v*` tag yet, that is the whole
   history.

2. **Carry the hand edits over.** The new section is generated from the commits, so it doesn't
   have the edits you made to the beta sections. Copy them over by hand: the rewording, the moves
   into **Breaking changes**, anything dropped. The beta sections stay in the file below it.

3. Review, check and commit as in 2.1, steps 3 and 4, with the message
   `chore(release): v1.0.0`.

4. Pull request into `release/v1`, wait for green, and fast-forward `release/v1`, as in 2.2.

5. Fast-forward `main` to `release/v1`. Use the pull request from `release/v1` into `main`
   (open one if there is none). Wait until its checks are green on the release commit, then push:

   ```bash
   git fetch origin
   git merge-base --is-ancestor origin/main origin/release/v1 && echo ok   # expect: ok
   git push origin "$(git rev-parse origin/release/v1)":refs/heads/main
   ```

   If the first command prints nothing, `main` has commits that `release/v1` lacks (a hotfix).
   Bring them into `release/v1` first through a pull request with a signed merge commit, then
   start this step again.

6. Tag `main`, as in 2.3, with `main` in place of `release/v1`:

   ```bash
   git fetch origin
   sha=$(git rev-parse origin/main)
   git -c gpg.ssh.allowedSignersFile="$HOME/.config/dart-wasm/commit-signers" \
     log -1 --format='%H %G? %s' "$sha"           # expect: <sha> G chore(release): v1.0.0
   gh run list --workflow ci.yml --commit "$sha" --status success   # at least one run
   git tag -s -a v1.0.0 -m v1.0.0 "$sha"          # (maintainer)
   git -c gpg.ssh.allowedSignersFile="$HOME/.config/dart-wasm/tag-signers" \
     tag -v v1.0.0 && echo verified               # expect: verified
   git push origin v1.0.0
   ```

7. Follow the workflow and approve it, as in 2.4. `publish` uses the dist-tag `latest`, and the
   GitHub release isn't marked as a pre-release.

## 4. Checks after publishing

Run these after every release. Replace `1.0.0-beta.1` with the version.

1. The version and its dist-tags:

   ```bash
   npm view @polymesh/dart-wasm@1.0.0-beta.1 dist-tags dist.attestations dist.integrity
   ```

   `dist.integrity` must be the integrity that the run's `build` and `publish` jobs printed.

   Expect `beta: '1.0.0-beta.1'` for a beta (`latest: '1.0.0'` for stable), and an
   `attestations` entry with a provenance predicate. No attestations means the version was
   published without provenance: find out why before the next release.

2. The registry signatures and provenance, in a scratch project:

   ```bash
   cd "$(mktemp -d)"
   npm init -y
   npm install @polymesh/dart-wasm@1.0.0-beta.1
   npm audit signatures
   ```

   Expect `1 package has a verified registry signature` and
   `1 package has a verified attestation`. Any `invalid` or `missing` line is a problem: see
   case (iii) in section 5.

3. The published tarball works. From the repository:

   ```bash
   npm pack @polymesh/dart-wasm@1.0.0-beta.1      # downloads polymesh-dart-wasm-1.0.0-beta.1.tgz
   npm run smoke:package -- polymesh-dart-wasm-1.0.0-beta.1.tgz
   ```

   Run this from a checkout of the release commit, since the smoke test compares the version with
   `Cargo.toml`. Expect `package smoke test passed: @polymesh/dart-wasm@1.0.0-beta.1 (...)`.

4. The GitHub release:

   ```bash
   gh release view v1.0.0-beta.1
   ```

   Expect the notes to be the changelog section, the tarball as an asset, and, for a beta, the
   pre-release flag.

## 5. When a release fails

What to do depends on where it failed.

**(i) Before `publish` ran** (`verify` or `build` failed, or the deployment was rejected). Nothing
is on npm, and the version isn't used up.

- **A passing fault** (a network error, a runner problem) **or a settings fault** (a missing
  variable, a wrong environment rule): fix the setting if needed, then choose *Re-run failed jobs*
  on the run. Use *Re-run failed jobs*, not *Re-run all jobs*.
- **A fault in the code, the version or the changelog**: fix it in a new commit, through a pull
  request and a fast-forward as in 2.2. Then move the tag to the new commit. Only the
  people on the tag ruleset's bypass list can do this. **(maintainer)**

  **First, reject or cancel the old run**, if it is still running or waiting for approval
  (`gh run cancel <run id>`, or *Reject* in *Review deployments*). The workflow's concurrency
  group (`release-<tag ref>`, not cancelled in progress) lets only one run per tag go ahead, so
  the old run would hold the new tag's run back. Worse, approving the old run would publish the
  old commit's tarball. Then move the tag, checking the new commit as in 2.3:

  ```bash
  git push origin --delete v1.0.0-beta.1
  git tag -d v1.0.0-beta.1
  git fetch origin
  sha=$(git rev-parse origin/release/v1)                  # origin/main for stable
  git -c gpg.ssh.allowedSignersFile="$HOME/.config/dart-wasm/commit-signers" \
    log -1 --format='%H %G? %s' "$sha"                     # expect: <sha> G ...
  gh run list --workflow ci.yml --commit "$sha" --status success   # at least one run
  git tag -s -a v1.0.0-beta.1 -m v1.0.0-beta.1 "$sha"
  git -c gpg.ssh.allowedSignersFile="$HOME/.config/dart-wasm/tag-signers" \
    tag -v v1.0.0-beta.1 && echo verified                  # expect: verified
  git push origin v1.0.0-beta.1
  ```

**(ii) Published, but the GitHub release failed.** Choose *Re-run failed jobs*. If `publish`
succeeded, only `github-release` runs again: it creates the release, or updates it if it exists.
If `publish` itself failed after npm had taken the upload (for example, a network error while
waiting for npm's answer), `publish` runs again too, and skips `npm publish`, because the registry
already has this version with the same integrity (`... is already published with this tarball's
integrity; skipping.`).

Don't use *Re-run all jobs* after a publish. It rebuilds the tarball, and if the new tarball
differs from the published one at all, `publish` fails with `... is already published with
integrity ..., not ...`. That is safe, but it is a dead end: re-run only the failed jobs of the
original run.

**(iii) Published, and the package is broken.** npm versions can't be replaced or reused.
**(maintainer)**, logged in as `polymesh`:

```bash
npm deprecate @polymesh/dart-wasm@1.0.0-beta.1 "Broken: <why>. Use <next version>."
```

Then fix the problem and release the next version (`1.0.0-beta.2`, or `1.0.1`). If only the
dist-tag is wrong, move it, logged in as `polymesh`:

```bash
npm dist-tag add @polymesh/dart-wasm@<good version> latest     # or beta
```

## 6. Unsigned local commits: reword and re-sign

Commits may be made locally **unsigned**, for example by anyone working for a maintainer, because a
signed commit needs a FIDO touch. Before anything is pushed, the maintainer re-signs every commit
on the branch. `commit-signatures` fails any commit not signed by a key in `ALLOWED_COMMIT_SIGNERS`
or `ALLOWED_COMMIT_GPG_KEYS`, and `commit-messages` fails any commit whose message breaks the
rules.

Run these from the branch, with `<base>` the branch the pull request will go into (for example
`origin/release/v1`):

1. Lint the messages first, the same check as CI's `commit-messages` status:

   ```bash
   git fetch origin
   npm ci
   scripts/lint-commits.sh origin/release/v1 HEAD
   ```

   Expect `All <n> commit messages pass commitlint.` If it lists any commit (for example a subject
   longer than 100 characters), **reword every commit commitlint rejects** before signing:
   `git rebase -i origin/release/v1`, mark each one `reword`, and fix the message.

2. **(maintainer)** Re-sign every commit, merge commits included. Each commit needs one touch of the
   key.

   ```bash
   git -c commit.gpgsign=false rebase --rebase-merges --exec 'git commit --amend --no-edit -S' origin/release/v1
   ```

   With `commit.gpgsign` on (as it usually is for a FIDO key), the rebase would sign each commit
   it rewrites, and the `--exec` amend would sign it again: two touches per commit, the first one
   wasted. `-c commit.gpgsign=false` turns off the rebase's own signing; the explicit `-S` on the
   amend still signs, so each commit takes one touch. Then push the rewritten branch with
   `git push --force-with-lease origin <branch>`.

3. Check every commit is signed with an allowed key, the same check as CI's `commit-signatures`
   status:

   ```bash
   git -c gpg.ssh.allowedSignersFile="$HOME/.config/dart-wasm/commit-signers" \
     log --format='%h %G? %s' origin/release/v1..HEAD     # every line must show G
   scripts/check-commit-signatures.sh ~/.config/dart-wasm/commit-signers origin/release/v1 HEAD
   # With GPG-signed commits, add ~/.config/dart-wasm/commit-gpg-keys.asc as a last argument.
   ```

   Expect `All <n> commits in origin/release/v1..HEAD (pre-v1 commits excluded) are signed by an
   allowed key.` Then push.

GitHub's own signatures fail `commit-signatures`: commits made in the web editor, commits made by
GitHub's merge buttons, and pull requests from Dependabot. To take such a change, make it again
as your own signed commit, in your own pull request.
