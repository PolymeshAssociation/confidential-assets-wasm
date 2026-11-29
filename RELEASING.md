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
a FIDO touch), anything on npm that needs their 2FA, and approving a deployment. They are marked
**(maintainer)**. Anyone following the runbook for a maintainer can run every other step, and
must stop and hand over at those.

## Contents

1. [Preconditions](#1-preconditions)
2. [The first publish: 0.1.0, by hand](#2-the-first-publish-010-by-hand)
3. [A beta release](#3-a-beta-release)
4. [A stable release](#4-a-stable-release)
5. [Checks after publishing](#5-checks-after-publishing)
6. [When a release fails](#6-when-a-release-fails)
7. [Unsigned local commits: reword and re-sign](#7-unsigned-local-commits-reword-and-re-sign)
8. [Admin checklist](#8-admin-checklist)

## 1. Preconditions

Check all of these before a release. If one isn't true, stop and fix it first.

- **The admin checklist is done** ([section 8](#8-admin-checklist)): steps 1 to 9 before the
  first publish (`0.1.0`), and steps 10 to 12 after it, before the first tagged release
  (`1.0.0-beta.1`). Without the tag ruleset, the `release` environment and the npm trusted
  publisher, a release is not safe to run.
- **You are in the `release-maintainers` team** on GitHub. Only that team can push `v*` tags.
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
  grep -c 'namespaces="git"' ~/.config/dart-wasm/commit-signers ~/.config/dart-wasm/tag-signers
  ```

  Each count must be at least 1 (`tag-signers` should have one line per release maintainer key).
  If `gh variable get` is refused, copy each value from repository *Settings* → *Secrets and
  variables* → *Actions* → *Variables* instead. Fetch them again whenever a key is added or
  removed. The commands below pass the right file to each check with
  `git -c gpg.ssh.allowedSignersFile=<file>`: `commit-signers` for commits (`%G?`), `tag-signers`
  for tags (`git tag -v`), the same lists CI's `validate` and `verify` jobs use.

  What git's `%G?` letter means for a commit:
  - `G`: a good signature by a key in the file. Go on.
  - `U`: a good signature, but by a key that isn't in the file. Fetch the file again first; if it
    is still `U`, stop: CI's `validate` job would fail it too.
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
- **Tools**: git, Node.js 22 or later with npm, and the GitHub CLI (`gh`), logged in. The first
  publish also needs Rust via rustup (the toolchain in `rust-toolchain.toml` installs itself) and
  wasm-pack 0.15.1 (`cargo install wasm-pack --version 0.15.1 --locked`). Releases after that build
  in CI.
- **npm**: you have your own npm account with 2FA turned on for login and for writes
  (npmjs.com → your avatar → *Account* → *Two-Factor Authentication*).
- **The npm scope `@polymesh`.** The scope belongs to the npm account `polymesh`. Check which kind
  of account it is on npmjs.com.
  - If it is an npm organisation (admin checklist, step 9, done): each maintainer publishes and
    manages the package with their own account.
  - If it is still a *user* account, used as a shared login: the first publish is done while
    logged in as `polymesh`, with its 2FA. Then add each release maintainer as an owner (admin
    checklist, step 10), so that later work uses their own accounts.
  - The package name is `@polymesh/dart-wasm` either way.

## 2. The first publish: 0.1.0, by hand

npm can only configure trusted publishing for a package that already exists. So the first version,
`0.1.0`, is published by hand by a maintainer with 2FA. It has no provenance. It
becomes the `latest` dist-tag, and stays so until `1.0.0`. Tagged releases begin at
`1.0.0-beta.1`. No npm token is ever created or stored.

**When:** once `release/v1` contains the packaging and release scripts
(`scripts/assemble-package.mjs`, `scripts/smoke-package.mjs` and `scripts/check-release-range.sh`)
and every change on it has been reviewed. The build uses the packaging scripts, and the first beta
runs the range check from this commit's tree ([3.1](#31-prepare-the-release-commit), step 1).
`Cargo.toml` and `package.json` are still at `0.1.0` then.

1. Start from a clean clone of the reviewed commit:

   ```bash
   git clone https://github.com/PolymeshAssociation/confidential-assets-wasm.git dart-wasm-0.1.0
   cd dart-wasm-0.1.0
   git switch release/v1
   sha=$(git rev-parse HEAD)          # write down the SHA
   git -c gpg.ssh.allowedSignersFile="$HOME/.config/dart-wasm/commit-signers" \
     log -1 --format='%H %G? %s' "$sha"   # expect G
   grep -m1 '^version' Cargo.toml    # expect: version = "0.1.0"
   gh run list --workflow ci.yml --commit "$sha" --status success
   ```

   The commit may be signed by any maintainer, not only you. If `%G?` isn't `G` (see the letters
   in [Preconditions](#1-preconditions)), or the version isn't `0.1.0`, stop: this isn't a
   reviewed, signed commit. The last command must list at least one run: if it lists none,
   `ci.yml` hasn't passed on this commit, so stop and don't build it.

2. Build, pack and test the package:

   ```bash
   npm ci
   npm run package          # ./build.sh --locked, then npm run assemble
   npm pack ./dist          # prints: polymesh-dart-wasm-0.1.0.tgz
   npm run smoke:package -- polymesh-dart-wasm-0.1.0.tgz
   ```

   Expect `Assembled @polymesh/dart-wasm@0.1.0 in dist/` from the assemble step, and, last,
   `package smoke test passed: @polymesh/dart-wasm@0.1.0 (polymesh-dart-wasm-0.1.0.tgz)`. If any
   step fails, stop. Don't publish. Fix the cause in a pull request and start again.

3. Check what will be published:

   ```bash
   npm publish polymesh-dart-wasm-0.1.0.tgz --dry-run --access public --tag latest
   ```

   Expect `name: @polymesh/dart-wasm`, `version: 0.1.0`, `total files: 18`, and
   `+ @polymesh/dart-wasm@0.1.0`. A warning that you aren't logged in is fine in a dry run.

4. **(maintainer)** Log in and publish. npm asks for your 2FA code.

   ```bash
   npm login                  # your own account, or `polymesh` while the scope is a user's
   npm whoami
   npm publish polymesh-dart-wasm-0.1.0.tgz --access public --tag latest
   ```

   Don't pass `--provenance`: it only works inside CI. If npm refuses with a 403 or a scope error,
   the account can't publish under `@polymesh`. Stop, and sort out the scope (see
   [Preconditions](#1-preconditions)).

5. Check it:

   ```bash
   npm view @polymesh/dart-wasm dist-tags     # expect: { latest: '0.1.0' }
   ```

   There is no git tag or GitHub release for `0.1.0`. Keep the commit SHA from step 1 with the
   release notes the team keeps.

6. **(maintainer)** Now that the package exists, finish npm's settings: admin checklist steps 10
   to 12 (owners, the trusted publisher, then "require 2FA and disallow tokens").

## 3. A beta release

Betas are released from `release/v1` and get the npm dist-tag `beta`. The example is
`1.0.0-beta.1`; for the next beta, use `1.0.0-beta.2`, and so on. A version is `X.Y.Z` or
`X.Y.Z-beta.N` with no leading zeros. Anything else (`-rc.1`, `-beta1`) is refused by both
`release:prepare` and the workflow.

### 3.1 Prepare the release commit

1. Start a branch from the current `release/v1`:

   ```bash
   git fetch origin
   git switch -c release-1.0.0-beta.1 origin/release/v1
   git status                # expect: nothing to commit, working tree clean
   npm ci
   ```

   Then check the code this release adds: every commit from the last release to the head of
   `release/v1`. CI's `validate` and `commitlint` checks run the pull request's own scripts, so a
   pull request can change what they check. This check runs on your machine, with your own copy of
   the signer list, so a pull request can't change it.

   **a. Set `sha` and `prev`.** `prev` is the last release:

   ```bash
   sha=$(git rev-parse origin/release/v1)
   prev=$(git describe --tags --abbrev=0 --match 'v*' "$sha")   # the last release tag
   ```

   For the first beta only, there is no earlier tag. Set `prev` to the 0.1.0 commit instead, from
   the record of the first publish (section 2, step 5):

   ```bash
   prev=<0.1.0 SHA>
   ```

   **b. Check that `prev` is the last published release.** For a release tag:

   ```bash
   echo "prev=$prev sha=$sha"
   git -c gpg.ssh.allowedSignersFile="$HOME/.config/dart-wasm/tag-signers" \
     tag -v "$prev" && echo "prev tag verified"
   [ "$(npm view "@polymesh/dart-wasm@${prev#v}" version)" = "${prev#v}" ] &&
     echo "prev is published"
   ```

   Expect `prev tag verified` and `prev is published`, and check that `prev` is the release you
   know was published last. For the first beta, instead:

   ```bash
   echo "prev=$prev sha=$sha"
   git -c gpg.ssh.allowedSignersFile="$HOME/.config/dart-wasm/commit-signers" \
     log -1 --format='%H %G? %s' "$prev"                # expect: <0.1.0 SHA> G ...
   git show "$prev:Cargo.toml" | grep -m1 '^version'    # expect: version = "0.1.0"
   npm view @polymesh/dart-wasm@0.1.0 version           # expect: 0.1.0
   npm view @polymesh/dart-wasm@0.1.0 gitHead           # expect: nothing, or the same SHA as prev
   ```

   npm doesn't reliably record the commit a tarball was built from, so for 0.1.0 the anchor is the
   SHA recorded at the first publish: compare `prev` with that record, character by character. If
   anything here doesn't match, stop: the range below would start at the wrong commit.

   **c. Run the range check:**

   ```bash
   check=$(mktemp)
   [ -n "$prev" ] && git show "$prev:scripts/check-release-range.sh" > "$check" &&
     bash "$check" "$HOME/.config/dart-wasm/commit-signers" "$prev" "$sha"
   echo "range check exit status: $?"   # must be 0
   rm -f "$check"
   ```

   This runs `scripts/check-release-range.sh` as it was at the last release, not as it is on
   `release/v1`, so a pull request since then can't change it. For each commit in `$prev..$sha`
   it prints git's `%G?` letter, the short SHA and the subject. Then it prints each pull request
   merged into `release/v1` that the search finds, with its author and each approval. An approval
   covers the commit only if all of these hold:
   - the commit is one of the pull request's commits;
   - the approval was given on that commit or a descendant of it, so an approval of an older head
     doesn't cover commits pushed after it;
   - it is the approver's latest review that isn't a comment, so an approval that was withdrawn
     or dismissed doesn't count;
   - the approver has write access to the repository, and is neither the pull request's author
     nor an author of the commit.

   A hotfix merged into `main` first is covered by the reviewed pull request that brings it into
   `release/v1` (section 4, step 5). Anything taken from the repository or from GitHub is printed
   with non-printable characters as `?`. Expect, last:

   ```
   All <n> commits in <prev>..<sha> are signed by an allowed key, and each is covered by an approval by a writer other than its authors, in a pull request of PolymeshAssociation/confidential-assets-wasm merged into release/v1.
   range check exit status: 0
   ```

   **Go by the exit status**, not only the text: anything other than `range check exit status: 0`
   means stop. The script then lists each problem. If an approval's commit isn't in your clone,
   it says so and gives the `git fetch origin <oid>` command to run before checking again. A pull
   request with 100 or more commits or reviews can't be read in full, and fails the check: review
   its commits by hand, as for a commit with no approval below.

   What the check doesn't prove: that anyone read each commit. An approval shows only that a
   writer other than the authors approved a head containing the commit, and one approval of a
   large pull request covers all its commits.

   If the script changed in the range (`git diff "$prev" "$sha" --
   scripts/check-release-range.sh` prints a diff), review that change too: the next release runs
   the new version. If `git show` says the path doesn't exist in `$prev`, the last release
   predates the script: run the copy on `$sha` instead (`git show
   "$sha:scripts/check-release-range.sh"`), after reading the whole script.

   Every commit must show `G`, and must be covered by an approval. If not:
   - **A line isn't `G`** (`U`: fetch the signer file again first; see the letters in
     [Preconditions](#1-preconditions)): stop, and don't release. An unsigned or unknown-signed
     commit on `release/v1` means `validate` was bypassed or changed. Tell the other maintainers.
     Look at the pull request that brought the commit in, and at whether it changed
     `scripts/check-commit-signatures.sh`, `scripts/pr-commits.sh` or `.github/workflows/`. Go on
     only when the team has reviewed the commit's diff (`git show <sha>`) and agreed it is genuine,
     and say so in the release pull request. Otherwise revert it through a reviewed pull request,
     then start again.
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

### 3.2 Pull request, then fast-forward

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
   `browser-tests`, `interop`, `build`, `changelog`, `package`), `commitlint` and `validate`
   (`Authenticate commits`). If one fails, fix it on the branch, re-sign
   ([section 7](#7-unsigned-local-commits-reword-and-re-sign)), and push the rewritten branch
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
   again from [3.1](#31-prepare-the-release-commit). If it is refused because of required status
   checks, the checks haven't passed on this exact commit yet: wait.

### 3.3 Tag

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
   at once, and then no release starts. If the push is refused by a rule, you aren't in the
   `release-maintainers` team, or the tag ruleset is wrong (admin checklist, step 4).

### 3.4 The release workflow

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
    - the range check passes: every commit the release adds is signed by an allowed key, and is
      covered by an approval by a writer other than its authors in a pull request merged into
      `release/v1`. Run it yourself, on your own machine. Set `sha` to the run's commit and
      `prev` to the last release:

      ```bash
      git fetch origin --tags
      sha=$(gh run view <run id> --json headSha --jq .headSha)
      prev=$(git describe --tags --abbrev=0 --match 'v*' "$sha^")   # the last release tag
      ```

      For the first beta, set `prev=<0.1.0 SHA>` instead, from the record of the first publish.
      Then run steps b and c of [3.1](#31-prepare-the-release-commit), step 1, unchanged. Check
      that `prev` is the release you know was published last, and that the last line is
      `range check exit status: 0`; anything else means reject. Don't rely on the pull request's
      checks for this: a pull request can change them.

    Write down the integrity that `build` printed. After approval, `publish` prints the integrity
    of the tarball it downloaded (`The tarball is build's, ...` step) and fails if it differs from
    build's. Check that the two match, and, after publishing, that
    `npm view @polymesh/dart-wasm@1.0.0-beta.1 dist.integrity` prints the same value.

    If anything is wrong, choose *Reject*, and see [section 6](#6-when-a-release-fails).

12. `publish` checks that the tarball is `@polymesh/dart-wasm@1.0.0-beta.1`, then runs
    `npm publish <tarball> --provenance --access public --tag beta`. `github-release` then
    creates the release `v1.0.0-beta.1`, marked as a pre-release, with the notes and the tarball.

Then do the [checks after publishing](#5-checks-after-publishing).

## 4. A stable release

A stable release, such as `1.0.0`, comes after a beta has been tried. It is prepared on
`release/v1`, then `main` is fast-forwarded to it, and the tag goes on `main`. It gets the npm
dist-tag `latest`.

1. As in 3.1, step 1, start a branch from `origin/release/v1` and run that step's checks,
   including the range check, before going on: a stable release is checked the same way. Then
   run:

   ```bash
   npm run release:prepare -- 1.0.0 --ignore-tags beta
   ```

   With `--ignore-tags beta`, the `1.0.0` section covers everything since the last stable tag,
   not just the commits since the last beta. With no stable `v*` tag yet, that is the whole
   history.

   How it works: git-cliff 2.14.2's `--unreleased` ignores `--ignore-tags`, so
   `git cliff --unreleased --ignore-tags beta` would still stop at the last beta tag. So with
   `--ignore-tags`, `bump-version.mjs` runs `git cliff --tag v1.0.0 --strip header --ignore-tags
   beta` instead, which renders every release with the beta tags folded into the next release, and
   keeps only the `1.0.0` section. You don't need to do anything about this; it only explains why
   the output differs from a plain `--unreleased` run.

2. **Carry the hand edits over.** The new section is generated from the commits, so it doesn't
   have the edits you made to the beta sections. Copy them over by hand: the rewording, the moves
   into **Breaking changes**, anything dropped. The beta sections stay in the file below it.

3. Review, check and commit as in 3.1, steps 3 and 4, with the message
   `chore(release): v1.0.0`.

4. Pull request into `release/v1`, wait for green, and fast-forward `release/v1`, as in 3.2.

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

6. Tag `main`, as in 3.3, with `main` in place of `release/v1`:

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

7. Follow the workflow and approve it, as in 3.4. `publish` uses the dist-tag `latest`, and the
   GitHub release isn't marked as a pre-release.

## 5. Checks after publishing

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
   case (iii) in section 6.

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

## 6. When a release fails

What to do depends on where it failed.

**(i) Before `publish` ran** (`verify` or `build` failed, or the deployment was rejected). Nothing
is on npm, and the version isn't used up.

- **A passing fault** (a network error, a runner problem) **or a settings fault** (a missing
  variable, a wrong environment rule): fix the setting if needed, then choose *Re-run failed jobs*
  on the run. Use *Re-run failed jobs*, not *Re-run all jobs*.
- **A fault in the code, the version or the changelog**: fix it in a new commit, through a pull
  request and a fast-forward as in 3.2. Then move the tag to the new commit. Only the
  `release-maintainers` team can do this, because of the tag ruleset. **(maintainer)**

  **First, reject or cancel the old run**, if it is still running or waiting for approval
  (`gh run cancel <run id>`, or *Reject* in *Review deployments*). The workflow's concurrency
  group (`release-<tag ref>`, not cancelled in progress) lets only one run per tag go ahead, so
  the old run would hold the new tag's run back. Worse, approving the old run would publish the
  old commit's tarball. Then move the tag, checking the new commit as in 3.3:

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
**(maintainer)**

```bash
npm deprecate @polymesh/dart-wasm@1.0.0-beta.1 "Broken: <why>. Use <next version>."
```

Then fix the problem and release the next version (`1.0.0-beta.2`, or `1.0.1`). If only the
dist-tag is wrong, a maintainer moves it with 2FA:

```bash
npm dist-tag add @polymesh/dart-wasm@<good version> latest     # or beta
```

## 7. Unsigned local commits: reword and re-sign

Commits may be made locally **unsigned**, for example by anyone working for a maintainer, because a
signed commit needs a FIDO touch. Before anything is pushed, the maintainer re-signs every commit
on the branch. `authenticate-commits`
fails any commit not signed by a key in `ALLOWED_COMMIT_SIGNERS`, and `commitlint` fails any commit
whose message breaks the rules.

Run these from the branch, with `<base>` the branch the pull request will go into (for example
`origin/release/v1`):

1. Lint the messages first, the same check as CI's `commitlint` job:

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

3. Check every commit is signed with an allowed key, the same check as CI's `validate` job:

   ```bash
   git -c gpg.ssh.allowedSignersFile="$HOME/.config/dart-wasm/commit-signers" \
     log --format='%h %G? %s' origin/release/v1..HEAD     # every line must show G
   scripts/check-commit-signatures.sh ~/.config/dart-wasm/commit-signers origin/release/v1 HEAD
   ```

   Expect `All <n> commits in origin/release/v1..HEAD (pre-v1 commits excluded) are signed by an
   allowed key.` Then push.

GitHub's own signatures fail `authenticate-commits`: commits made in the web editor, commits made by
GitHub's merge buttons, and pull requests from Dependabot. Dependabot pull requests also get no
repository variables, so `ALLOWED_COMMIT_SIGNERS` is empty for them and the check fails with
`missing or has no keys`. To take such a change, make it again as your own signed commit, in your
own pull request.

## 8. Admin checklist

A GitHub organisation admin and an npm owner apply these settings once. Steps 1 to 8
are on GitHub, and steps 9 to 12 on npm. Steps 1 to 9 come before the first publish (`0.1.0`,
[section 2](#2-the-first-publish-010-by-hand)); steps 10 to 12 need the package to exist, so they
come after it, and before the first tagged release (`1.0.0-beta.1`). Do them in this order: the
variables (step 2) must exist before the checks that read them are made required (step 8), or
every pull request fails.

1. **The `release-maintainers` team.** Page: GitHub → organisation
   `PolymeshAssociation` → *Teams* → *New team*. Name it `release-maintainers` and add exactly
   F-OBrien, Neopallium and Lovesh (`lovesh`). Then, in the repository's *Settings* →
   *Collaborators and teams*, give the team the *Write* role, so its members can push tags and
   fast-forward branches. There must be at least two members, for the approval rule in step 5.

2. **The signer variables.** Page: repository *Settings* → *Secrets and variables* → *Actions* →
   *Variables* tab → *New repository variable*. Create two variables, in ssh-keygen's
   allowed-signers format, one line per key: `<email> namespaces="git" <key type> <key>`. Get each
   person's signing keys with `gh api users/<login>/ssh_signing_keys`.
   - `ALLOWED_SIGNERS`: the SSH signing keys of the three release maintainers, F-OBrien,
     Neopallium and Lovesh. The `Release` workflow's `verify` job checks tags against it.
   - `ALLOWED_COMMIT_SIGNERS`: the signing keys of everyone whose commits are merged. The
     `Authenticate commits` workflow checks every pull request's commits against it. It is a
     separate list from `ALLOWED_SIGNERS`: only release maintainers sign tags.

   They are variables, not secrets: public keys aren't secret, and no workflow uses a secret.

3. **Read-only workflow token.** Page: repository *Settings* → *Actions* → *General* → *Workflow
   permissions*. Choose *Read repository contents and packages permissions*. Each workflow asks
   for any extra permission it needs itself.

4. **The `v*` tag ruleset.** Page: repository *Settings* → *Rules* → *Rulesets* → *New ruleset* →
   *New tag ruleset*. Set:
   - name: `release tags`; enforcement: *Active*;
   - target tags: *Include by pattern* `v*`;
   - rules: *Restrict creations*, *Restrict updates* and *Restrict deletions*;
   - bypass list: only the `release-maintainers` team, set to *Always allow*.

   Then only that team can create, move or delete a release tag.

5. **The `release` environment.** Page: repository *Settings* → *Environments* →
   *New environment*, named `release`. Set:
   - *Required reviewers*: the `release-maintainers` team;
   - *Prevent self-review*: on;
   - *Allow administrators to bypass configured protection rules*: off;
   - *Deployment branches and tags*: *Selected branches and tags*, with one tag rule, `v*`.

   Add no secrets and no variables to it. The `publish` job needs none.

6. **Drop `polymesh-bot`'s admin role.** Page: repository *Settings* → *Collaborators and teams*.
   Lower `polymesh-bot` from *Admin* to the lowest role it needs, or remove it. No workflow in this
   repository uses it. If a job elsewhere needs the role, write down which job and why. Repository
   admins can change the ruleset and the environment, so keep that set small.

7. **Merge settings.** Nothing to change, but note: on this repository "Rebase and merge" is the
   only merge method enabled (repository *Settings* → *General* → *Pull Requests*). Maintainers
   never press it. They fast-forward by pushing the pull request's head.

8. **Branch rules on `main` and `release/v1`.** Page: repository *Settings* → *Rules* →
   *Rulesets* → *New ruleset* → *New branch ruleset*. Do this step last. Set:
   - name: `release branches`; enforcement: *Active*;
   - target branches: `main` and `release/v1`;
   - rules: *Restrict deletions*, *Block force pushes*, and *Require status checks to pass* with
     these checks: `lint`, `native-tests`, `wasm-tests`, `browser-tests`, `interop`, `build`,
     `changelog` and `package` (the `CI` workflow), `commitlint` (the `Commit messages`
     workflow) and `validate` (the `Authenticate commits` workflow);
   - bypass list: empty.

   The release maintainers fast-forward these branches by pushing a pull request's head, which
   passes the status-check rule once the checks are green on that commit. So don't add *Require a
   pull request before merging* to this ruleset. If the team wants it, put it in a second ruleset
   with the `release-maintainers` team as its only bypass actor.

9. **Convert the npm account `polymesh` to an organisation**, if the team has agreed to it.
   Page: npmjs.com, logged in as `polymesh` → the account's settings → *Convert to
   organization* (npm docs: "Converting your personal account to an organization"). Then invite
   each release maintainer's own npm account. If the team hasn't agreed, skip this step: the scope
   stays the `polymesh` user's, and step 10 adds the owners directly.

10. **npm package owners = the release maintainers.** Do this after the first publish. Page:
    npmjs.com → package `@polymesh/dart-wasm` → *Settings* (with an organisation, its *Members*
    and *Teams* pages). Or, from the command line, with 2FA:

    ```bash
    npm owner ls @polymesh/dart-wasm
    npm owner add <npm user> @polymesh/dart-wasm     # each release maintainer
    npm owner rm <npm user> @polymesh/dart-wasm      # anyone else
    ```

    The owners must be exactly F-OBrien, Neopallium and Lovesh's own npm accounts. If the scope is
    still the `polymesh` user's (step 9 skipped), that shared login stays an owner, because it owns
    the scope.

11. **The npm trusted publisher.** Page: npmjs.com → package `@polymesh/dart-wasm` → *Settings* →
    *Trusted publishing* → *GitHub Actions*. Set:
    - organisation or user: `PolymeshAssociation`;
    - repository: `confidential-assets-wasm`;
    - workflow filename: `release.yml`;
    - environment name: `release`.

    Then only the `publish` job of that workflow, in that environment, can publish.

12. **Require 2FA and disallow tokens.** Page: npmjs.com → package `@polymesh/dart-wasm` →
    *Settings* → *Publishing access*. Choose *Require two-factor authentication and disallow
    tokens*. Do this after step 11: trusted publishing still works, and maintainers can still
    deprecate versions and move dist-tags with 2FA, but no npm token can publish.
