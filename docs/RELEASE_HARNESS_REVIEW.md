# Release harness for `@polymesh/dart-wasm` (PR 13)

## Summary

Each release is a deliberate act by a maintainer:

1. One script bumps the version in `Cargo.toml`, `Cargo.lock`, `package.json` and `package-lock.json`, and writes the new `CHANGELOG.md` section from the conventional commits since the last tag.
2. The maintainer reviews and edits that section, and commits it as a signed `chore(release): vX.Y.Z`.
3. The maintainer pushes an annotated `vX.Y.Z` (or `vX.Y.Z-beta.N`) tag, signed with their FIDO key.

Three GitHub and npm settings are the security boundary:

- a tag ruleset, so that only a `release-maintainers` team can create `v*` tags;
- a `release` environment that needs a second release maintainer's approval (D3);
- an npm trusted publisher bound to that workflow and environment.

On the tag push, CI:

- checks the tag (signature, version, branch, a green CI run, a changelog section);
- builds with no secrets in scope;
- publishes the exact tarball it smoke-tested, after approval, with provenance;
- creates the GitHub release from the same changelog section.

No decision is open. The user decided D1–D5 on 2026-11-28 ([Decisions](#decisions)), and
[`RELEASING.md`](../RELEASING.md) is the runbook that follows from them.

This replaces the semantic-release design of the uncommitted WIP (`.releaserc.js`,
`.github/workflows/main.yml` in the main checkout), which is now background only. The WIP's packaging
stays: one `dist/` with the web, Node.js and bundler builds behind an `exports` map.

## Release flow

```
maintainer (local)                                 CI: release.yml, on push of a v* tag
------------------                                 ------------------------------------
npm run release:prepare -- 1.0.0-beta.1            verify          contents: read, actions: read
  bumps the 4 version files                          checkout with fetch-depth: 0
  inserts the git-cliff section in CHANGELOG.md      tag checks, version checks, ci.yml green
review and edit CHANGELOG.md                         notes = CHANGELOG section (artifact)
git commit -S -m "chore(release): v1.0.0-beta.1"   build           contents: read, no secrets
PR -> release/v1; wait for green; fast-forward       ./build.sh --locked, no caches, assemble,
git tag -s -a v1.0.0-beta.1 -m v1.0.0-beta.1         npm pack, smoke tests, upload tarball
git push origin v1.0.0-beta.1                      publish         environment: release (approval),
                                                     id-token: write, Node 24 (npm 11)
                                                   github-release  contents: write, re-runnable
```

1. **Prepare.** `npm run release:prepare -- <version>` runs `scripts/bump-version.mjs`. That's the WIP's `set-version.mjs` (its regexes match `pr9:Cargo.toml:1-3` and `pr9:Cargo.lock:3264-3265`) plus `npm version <v> --no-git-tag-version --allow-same-version`, which updates `package.json` and both `version` fields in `package-lock.json`.
   - It then runs `git cliff --unreleased --tag v<version> --strip header` and inserts the output under the file's header.
   - With `--ignore-tags <pattern>` (the stable release), it runs `git cliff --tag v<version> --strip header --ignore-tags <pattern>` instead, with no `--unreleased`, and keeps only the `<version>` section of the output. git-cliff 2.14.2's `--unreleased` finds its range from the last tag before it applies `--ignore-tags`, so `--unreleased --ignore-tags beta` would still stop at the last beta tag. Rendering every release folds the ignored beta tags' commits into the new release.
   - It refuses if a section for that version already exists. To redo the step, run `git checkout CHANGELOG.md` first.
   - It never regenerates the whole file with `-o`: that would wipe the hand edits.
   - It inserts the stripped section itself instead of using `git cliff --prepend`, so that a hand-edited header doesn't affect where the section goes.
2. **Commit and merge.** The signed release commit goes through a normal PR. After the PR is green, a maintainer fast-forwards it by pushing the PR head to the base branch. GitHub's merge buttons would rewrite the commits: on this repository, "Rebase and merge" is the only method enabled (`allow_rebase_merge: true`, the other two off, checked through the API). It must never be pressed.
3. **Tag.** `git tag -s -a vX.Y.Z -m vX.Y.Z` on the merged commit, then `git push origin vX.Y.Z` with one tag per push. GitHub sends no push event when more than three tags are pushed at once.
4. **Verify.** This job holds no secrets. It checks out with `fetch-depth: 0` and re-fetches the tag object (`git fetch --force origin "+refs/tags/$TAG:refs/tags/$TAG"`), then checks:
   - `$TAG` matches `^v(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(-beta\.(0|[1-9]\d*))?$`. The dist-tag comes from this match: `beta` if the `-beta.N` group matched, `latest` otherwise. Anything else, such as `-rc.1` or `-beta1`, fails here.
   - `git cat-file -t refs/tags/$TAG` is `tag`, the tag object's `tag` header equals `$TAG`, and `git rev-parse "$TAG^{commit}"` equals `$GITHUB_SHA`. The commit that's verified is then the commit that's built.
   - `git -c gpg.ssh.allowedSignersFile=<file> verify-tag $TAG` passes. The file comes from a repository variable with the release maintainers' keys (D4), as `sdk:.github/workflows/authenticate-commits.yml:14-20` does for commits. This proves that some allowed key signed the tag. It doesn't tie the signer to the tagger's email.
   - `$GITHUB_SHA` is an ancestor of `origin/main` (stable) or `origin/release/v1` (beta).
   - The tag version equals `Cargo.toml`, `package.json` and `package-lock.json`. `Cargo.lock` is covered by `--locked` in the build.
   - A `ci.yml` run on `$GITHUB_SHA` has succeeded. After a fast-forward, the PR's run is on the same head SHA, so verify doesn't wait for the push run. `RELEASING.md` says to wait for green before tagging.
   - The `CHANGELOG.md` section for the version exists and isn't empty. It's uploaded as the notes artifact, so a missing section is caught before anything is published.
5. **Build.** This job also holds no secrets, and restores no Rust caches: a tag run could otherwise restore caches written by other branches. It runs:
   - `./build.sh --locked`. `build.sh` must first forward its arguments to cargo (`-- "$@"`): today it takes none (`pr9:build.sh:5,8,11`).
   - `assemble-package.mjs`, `npm pack ./dist`, the packaging smoke test against the tarball, and `smoke.mjs` (PR 12).
   - It uploads the tarball.

   The 528 crates in `pr9:Cargo.lock` run their `build.rs` and proc macros here, away from any credential.
6. **Publish.** `needs: [verify, build]`, in `environment: release`, with `id-token: write` only. It runs on Node 24, whose bundled npm is 11.19.1. Node 22 bundles npm 10.9.9, which is too old for trusted publishing (it needs npm 11.5.1+; versions from `nodejs.org/dist/index.json`). The job:
   - checks that the tarball's `name` and `version` match the tag;
   - skips `npm publish` if `npm view <pkg>@<v> dist.integrity` already equals the tarball's integrity, which makes a re-run safe;
   - otherwise runs `npm publish <tgz> --provenance --access public --tag <beta|latest>`.
7. **GitHub release.** This is a separate job with `contents: write`: `gh release create` (or `edit` if the release exists) with the notes artifact and the tarball, marked `--prerelease` for betas.
8. **After publishing**, check:
   - `npm view <pkg>@<v> dist-tags dist.attestations`;
   - `npm audit signatures` in a scratch project that installs the version;
   - the GitHub release.

   Recovery depends on where it failed:
   - (i) **Before publish:** for a transient fault or a settings fault, use *Re-run failed jobs*. For a code fault, fix it in a new commit and move the tag to that commit. That needs the ruleset, which only maintainers pass, and the version isn't used up.
   - (ii) **Published, but the GitHub release failed:** re-run that job.
   - (iii) **Published and broken:** run `npm deprecate`, then release the next version. A wrong dist-tag is fixed by a maintainer, with 2FA, using `npm dist-tag add`.

**Stable 1.0.0.** After the beta has been tried:

1. `release:prepare -- 1.0.0 --ignore-tags beta` on `release/v1`. With `beta` tags ignored, the section covers everything since the previous stable release: `bump-version.mjs` renders all releases with `--ignore-tags beta` and keeps the `1.0.0` section (step 1 above says why it doesn't use `--unreleased` here). Hand edits made to the beta sections have to be carried over by hand.
2. Commit and merge into `release/v1`.
3. Fast-forward `main` to `release/v1`.
4. Tag `v1.0.0` on `main`.

PR 12's held merge (below) is this step 3.

**git-cliff 2.14.2** (npm package `git-cliff`, a pinned devDependency). The draft `cliff.toml` below
goes into Step 2:

```toml
[git]
conventional_commits = true
filter_unconventional = true
filter_commits = true              # drop anything no parser below matches
protect_breaking_commits = true
tag_pattern = "^v[0-9]"            # the remote also has dart-v* branches
commit_parsers = [
  { message = "^chore\\(release\\)", skip = true },
  { field = "breaking", pattern = "true", group = "<!-- 0 -->Breaking changes" },
  { message = "^feat[(!:]", group = "<!-- 1 -->Features" },
  { message = "^fix[(!:]", group = "<!-- 2 -->Fixes" },
  { message = "^perf[(!:]", group = "<!-- 3 -->Performance" },
  { message = "^docs[(!:]", group = "<!-- 4 -->Documentation" },
  { message = "^(refactor|style)[(!:]", group = "<!-- 5 -->Refactoring" },
  { message = "^test[(!:]", group = "<!-- 6 -->Tests" },
  { message = "^(build|ci|chore|revert)[(!:]", group = "<!-- 7 -->Build and CI" },
]
```

**Tested** with git-cliff 2.14.2 over the full history of `feat/pr9-instant` and over
`b414b43..feat/pr9-instant`. Both runs give identical sections:

- 74 entries, which is every non-merge v1 commit, including `9f6f9f7 style: fix clippy lints`;
- all **12** breaking commits under "Breaking changes", matching a grep of the range: 11 `!` headers, plus `c8991dc`, which has only a `BREAKING CHANGE:` footer.

The anchored parsers with `filter_commits` drop the one pre-v1 commit that parses as conventional,
`ae900a9 FIXUP: build with client script.`. Without `filter_commits` it leaked into the full-history
run. So no starting SHA is needed. The first release uses plain `--unreleased`. The first stable
release, with `--ignore-tags beta` and no stable `v*` tag yet, spans the whole history; it renders
all releases with `--ignore-tags beta` rather than `--unreleased` (Release flow, step 1), because
git-cliff 2.14.2's `--unreleased` ignores `--ignore-tags`.
`CHANGELOG.md` starts with only its header.

## Security controls

A tag push runs `release.yml` *from the tagged commit*, so anyone who can push a `v*` tag controls
that workflow file. The checks inside the workflow can't be the boundary. These are:

| Control | Enforced by | What it stops |
| --- | --- | --- |
| Tag ruleset on `v*`: create, update and delete blocked, with the `release-maintainers` team as the only bypass actor (bypass actors are roles, teams or apps, not individual users) (**mandatory**) | GitHub | Anyone else starting a release, or moving or deleting a release tag |
| `release` environment: deploys only from `v*` tag refs; required reviewers = the `release-maintainers` team, self-review prevented, admin bypass off (**required**, D3). The reviewer checks that the run's SHA is the head of `release/v1` (beta) or `main` (stable), and that the version and the changelog section are right. | GitHub | A single compromised maintainer account (FIDO doesn't protect a `git push`) publishing on its own |
| npm trusted publisher bound to repository + `release.yml` + environment `release` (**mandatory**). Then npm's "require 2FA and disallow tokens". | npm | Publishing from any other workflow, branch or environment, and long-lived tokens |
| Build job with no secrets or caches, `--locked`; publish job runs no build | workflow | Third-party build code reading publishing credentials, and dependency drift |
| Provenance (`--provenance`; the repository is public, checked through the API) | npm + Sigstore | Users can check that a tarball came from this repository, workflow and commit |
| Verify job: tag signature, tag/SHA binding, version, branch, green CI, changelog | workflow (defence in depth) | Mistakes: a wrong branch, a wrong version, an unsigned tag, an untested commit, missing notes. It doesn't stop an attacker who can edit the workflow. |
| `authenticate-commits` and required status checks on `main` and `release/v1` | GitHub | Mistakes, and unsigned commits from honest contributors. It runs on `pull_request`, so it runs the pull request's own script, and a pull request can edit its own check: it isn't the boundary. The boundary for the code is review plus the maintainer's local range check (RELEASING.md 3.1 step 1 and 3.4 step 11: every commit since the last release is `G` against the commit-signer list and came through a merged pull request reviewed by someone other than its author). |

**Trusted parties beyond the team.** The repository belongs to an organisation. Its admins
(`gh api repos/PolymeshAssociation/confidential-assets-wasm/collaborators`: F-OBrien, Neopallium and
polymesh-bot) and the organisation's owners can change the ruleset and the environment, and then
publish alone. They're part of the trusted set whatever the settings say. Keep that set small: drop
`polymesh-bot`'s admin role unless a documented job needs it, and keep npm package owners to the
release maintainers (D4, D5).

## Why this is the best practice here

- **It handles secret keys.** The package derives and holds spending and encryption keys, mnemonics and key files, so a malicious publish could steal users' funds. A two-person rule on publishing, no long-lived tokens, provenance, and builds kept away from credentials are proportionate to that.
- **It fits the FIDO-signing workflow.** Commits are made unsigned locally and re-signed by a maintainer before push (`git -c commit.gpgsign=false rebase --rebase-merges --exec 'git commit --amend --no-edit -S' <base>`, one touch per commit, then `git log --format='%h %G?'` must show `G`). Fast-forward merges keep those signatures, and signed tags extend the chain to the release itself. semantic-release creates unsigned lightweight tags from CI (`semantic-release/lib/git.js:227-229`), and needs a push-capable token even for a dry run (`semantic-release/index.js:86-101`).
- **Versions are a human decision.** Whether a change to key formats, proof encodings or decoding is breaking is a judgement for a crypto library. A reviewed, hand-edited changelog records it.
- **It doesn't publish untested builds.** The tagged commit must have passed `ci.yml`, and the published tarball is the one that was smoke-tested.
- **The trade-off.** With D3, nothing can be released while only one release maintainer is available. The fix is a third member of the team, not an admin bypass.

## What is kept and what is dropped

| From | Item | Decision |
| --- | --- | --- |
| WIP | `assemble-package.mjs`: one `dist/`, `exports` `.` → node/bundler, `./web` (`:78-104`) | **Keep**, and add: the web `.wasm` export, a check that the three byte-identical binaries match, `MIGRATION.md` and `schemas/dart-key-file-v1.schema.json` in the package, and `engines` `>=22` (it copies `engines`/`publishConfig` at `:88-89`). Default features only: the UI uses no client API, no client code has run against a live node yet, and `dev-helpers` (`pr9:Cargo.toml:186-188`) must never ship. |
| WIP | `set-version.mjs` | **Keep**, as `bump-version.mjs` (above). |
| WIP | `smoke-test.mjs` | **Replace.** Line 17 calls `new AccountKeys(generateRandomSeed())`, and v1 removed both. The replacement tests the tarball: `require`/`import` of the node build, the web build through `initSync`, and the bundler build. |
| WIP | `commitlint.config.js` | **Keep, in CI only**, with `subject-case` and `body-max-line-length` off and `scope-enum` as a warning. The WIP config fails 10 of the stack's 74 non-merge commits. Lint `base..head` minus `b414b43`'s ancestors. commitlint checks every commit in the range, and the 5 pre-v1 commits on `release/v1` aren't conventional, so this floor stays even though the changelog no longer needs one. |
| WIP / SDK | husky (`WIP:.husky/commit-msg:1`, `sdk:package.json:45`) | **Drop.** Where it's installed, it would stop the re-signing rebase. |
| WIP | semantic-release, `@semantic-release/*`, `main.yml`, the `RELEASE_TOKEN`/`NPM_TOKEN` repository secrets (`WIP:main.yml:122,125`) | **Drop.** `main.yml` also repeats the zero-test browser bug (`:51-52`, fixed in `ci.yml` by `9927ba2`). |
| WIP | Root `package.json`, `README.md`, `DEVELOPMENT.md` and `rust-toolchain.toml` diffs | **Don't copy.** They're against the pre-v1 tree. Reapply only what's needed, by hand. |
| SDK | `authenticate-commits.yml` (`:14-46`) | **Keep**, with this repository's own variable. 3 commits in `origin/main..origin/release/v1` are signed by `lovesh`'s key. So the commit-signer list must include it even if lovesh isn't a release maintainer, which means keeping it separate from the tag-signer list (D4). |
| SDK | `api-snapshot:generate`/`compare` (`breaking-changes.yml:55-116`) | **Adapt** as a checked-in snapshot of the node target's `.d.ts`. The web `.d.ts` only adds `init`/`initSync`. |
| SDK | `breaking-changes.yml`, `validate-bc-branches.yml` | **Drop for v1.** v1 is breaking by design. |
| SDK | `fast-forward.yml` bot (`:19-27`, with an org PAT) | **Drop.** Fast-forward stays as a manual convention. |

**PR 12 amendments**, to apply to the PR 12 plan:

- Step 5 opens `release/v1` → `main` but doesn't merge it until a beta has been tried. Merging is step 3 of the stable path above.
- Step 1 leaves `version` alone: the `chore(release): v1.0.0-beta.1` commit sets it.
- `smoke.mjs` compares `version()` with `Cargo.toml`, not the literal `"1.0.0"`.
- `repository`, `bugs` and `homepage` → `confidential-assets-wasm` (provenance checks `repository`, and `pr9:package.json:35` still names `polymesh-dart`).
- The license becomes `GPL-3.0-only` or `-or-later` in both `pr9:package.json:47` and `pr9:Cargo.toml:7`.

## Step 2 commit plan

There's one commit each, on a branch from `release/v1` after PR 12.

1. `build(release): assemble web, node and bundler builds into one package`. This covers the assemble changes above, a private root `package.json` without the stale `main`/`types`/`files` (`pr9:package.json:5-13`), and `dist/` in `.gitignore`.
2. `build: forward build.sh arguments to cargo, and build CI with --locked`.
3. `test(release): smoke-test the packed package`, with a `package` job in `ci.yml`.
4. `ci: check the node target's .d.ts against a checked-in API snapshot`.
5. `ci: lint commit messages on pull requests` (relaxed config, the `b414b43` floor, a root `package-lock.json`).
6. `ci: verify commit signatures on pull requests`.
7. `build(release): add version bump and changelog generation`. This adds `bump-version.mjs`, `cliff.toml`, `release:prepare` and a header-only `CHANGELOG.md`.
8. `ci(release): publish signed tags through trusted publishing`. This adds `release.yml` (the verify, build, publish and github-release jobs), `scripts/check-tag.mjs` and `scripts/changelog-section.mjs`. It uses no npm token at any point (D2): the publish job authenticates only through trusted publishing.
9. `docs(release): add the release runbook`. This adds `RELEASING.md`, written so that a maintainer, or anyone following it for a maintainer, can follow it step by step. It covers:
   - preconditions;
   - the beta and stable commands;
   - reviewing the changelog;
   - waiting for green before tagging;
   - never pressing GitHub's merge button;
   - post-publish checks;
   - the three recovery cases;
   - the first publish (D2);
   - the admin checklist (D5).

   It also adds the README install/import section (`import init from '@polymesh/dart-wasm'` at `pr9:README.md:57,60,99` only works from `./web`), and `MIGRATION.md` rows for the rename from `@polymesh/polymesh-dart-wasm` (what the UI imports today, through a local `file:` package at `confidential-assets-ui/package.json:29`).

**Step 3** is a rehearsal on a fork. It pushes a signed `v0.0.0-beta.1` tag, with publish switched to
`npm publish --dry-run`. Expected:

- verify passes for an allowed key, and fails for an unsigned tag, another key, a `-rc.1` tag, or a tag whose ref doesn't match the event SHA;
- the release body equals the changelog section;
- a tag pushed by an account outside the ruleset is refused;
- a branch-triggered job that asks for `environment: release` is refused;
- nothing is published.

The rehearsal can't test OIDC, trusted publishing or provenance. The first real test of the publish
job is the first trusted publish, `1.0.0-beta.1`: under D2, `0.1.0` is published by hand and tagged
releases begin at `1.0.0-beta.1`. The rehearsal is still owed, and is due before `1.0.0-beta.1`.

**Follow-up (owed).** Run `authenticate-commits`' `validate` under `pull_request_target`: check out
the base, fetch the head SHA, and run the base's script, read-only, so that a pull request can't
change its own check. Do it after the fork rehearsal confirms that a `pull_request_target` check run
satisfies the required status check. Optionally, add a *Restrict updates* rule on `main` and
`release/v1` with the `release-maintainers` team as the only bypass actor. Until then, the code
boundary is review plus the maintainer's local range check (Security controls).

## Decisions

All five were decided by the user on 2026-11-28. None is open.

- **D1, npm scope: `@polymesh/dart-wasm`.** Neither `@polymesh/dart-wasm` nor `@polymesh/polymesh-dart-wasm` exists on npm (`npm view` → 404). The npm account `polymesh` is today a *user*, used as a shared login. The plan is to convert it to an npm organisation, with each maintainer on their own account with 2FA; that conversion is **pending team agreement**. `RELEASING.md` keeps it as a precondition step, with the fallback of leaving the scope with the `polymesh` user. The scope name is `@polymesh` either way.
- **D2, first publish: a manual `0.1.0`.** A maintainer with 2FA publishes `0.1.0` by hand, with no provenance. It is built only after PR 11 and PR 12 are complete and fully reviewed. `latest` points at `0.1.0` until `1.0.0`. Trusted publishing is configured on npm once that package exists, followed by "require 2FA and disallow tokens". **Tagged releases begin at `1.0.0-beta.1`.** So `release.yml` never needs an npm token: there is no `NODE_AUTH_TOKEN`, no npm token secret, and no commit to remove one.
- **D3, required reviewers on the `release` environment: yes.** The reviewers are the `release-maintainers` team, with self-review prevented and admin bypass off.
- **D4, release maintainers: F-OBrien, Neopallium and Lovesh.** They form the `release-maintainers` team (the tag ruleset's bypass actor and the environment's reviewers), and they are the npm package owners. Their three SSH signing keys make up `ALLOWED_SIGNERS`, the tag-signer list. The commit-signer list for `authenticate-commits` is a separate variable, `ALLOWED_COMMIT_SIGNERS`. `polymesh-bot` is not a release maintainer, and loses its admin role unless a documented job needs it.
- **D5, admin checklist: approved.** In `RELEASING.md` it is numbered steps, each naming its GitHub or npm settings page, as a plain list ([`RELEASING.md`, section 8](../RELEASING.md#8-admin-checklist)). It covers:
  - the `release-maintainers` team with exactly the D4 members;
  - the `ALLOWED_SIGNERS` and `ALLOWED_COMMIT_SIGNERS` variables, created before the checks that read them are made required;
  - a read-only default workflow token;
  - the `v*` tag ruleset, with the team as the only bypass actor;
  - the `release` environment: a `v*` tag deployment rule, D3's reviewers, and no secrets;
  - `polymesh-bot`'s admin role dropped, or its reason written down;
  - rules on `main` and `release/v1`: required status checks (the `ci.yml` jobs, `commitlint` and `authenticate-commits`' `validate`), with maintainers able to fast-forward by pushing the PR head;
  - on npm: the org conversion (pending team agreement), package owners limited to the D4 members, the trusted publisher (repository, `release.yml`, `release` environment), then "require 2FA and disallow tokens".
