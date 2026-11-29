# Release design

How `@polymesh/dart-wasm` is released, what protects a release, and why it is done this way. The
step-by-step procedure, with every command, is [RELEASING.md](../RELEASING.md).

## How a release flows

A release maintainer runs `npm run release:prepare -- <version>`. It sets the version in
`Cargo.toml`, `Cargo.lock`, `package.json` and `package-lock.json`, and writes a new
`CHANGELOG.md` section with git-cliff from the Conventional Commits since the last release tag.
The maintainer edits that section, commits it signed as `chore(release): v<version>`, and takes it
through a reviewed pull request into `release/v1`. When the checks are green, they fast-forward
`release/v1` to it by pushing, so that every commit keeps its signature; for a stable release,
they then fast-forward `main` to `release/v1` too. They check the commits since the last release
on their own machine (`scripts/check-release-range.sh`), then push a signed, annotated
`v<version>` tag on `release/v1` (a beta) or `main` (a stable release). The tag push
runs `.github/workflows/release.yml`:

1. `verify` checks the tag's name, that it is annotated, signed by a release maintainer's key and
   on the workflow's commit, the branch, the version in the version files, and a successful
   `ci.yml` run on the commit. It saves the changelog section as the release notes.
2. `build` builds with `./build.sh --locked`, with no secrets and no caches, then packs the
   package and smoke-tests the tarball.
3. `publish` waits for a second release maintainer to approve the `release` environment, then
   publishes that same tarball with provenance, through npm trusted publishing. No npm token is
   used or stored.
4. `github-release` creates the GitHub release from the same notes and tarball.

## Security controls

A tag push runs `release.yml` as it is *at the tagged commit*, so anyone who can push a `v*` tag
controls that workflow file. The checks inside the workflow can't be the boundary; the settings
outside the repository are.

| Control | Enforced by | What it stops |
| --- | --- | --- |
| Tag ruleset on `v*`: creation, update and deletion restricted, with the `release-maintainers` team as the only bypass actor | GitHub | Anyone else starting a release, or moving or deleting a release tag |
| `release` environment: deploys only from `v*` tags; required reviewers are the `release-maintainers` team, self-review prevented, admin bypass off. The reviewer checks the commit, the version, the release notes and the commits since the last release. | GitHub | A single compromised maintainer account publishing on its own (a FIDO-signed tag doesn't protect a `git push`) |
| npm trusted publisher bound to this repository, `release.yml` and the `release` environment; then npm's "require two-factor authentication and disallow tokens" | npm | Publishing from any other workflow, branch or environment, and long-lived tokens |
| `build` job with no secrets and no caches, built `--locked`; `publish` builds nothing | workflow | Third-party build code reading publishing credentials, and dependency drift |
| Provenance (`npm publish --provenance`, on a public repository) | npm and Sigstore | Lets users check that a tarball came from this repository, workflow and commit |
| `verify` job: the tag's signature and commit, the version, the branch, a green CI run, the changelog section | workflow (defence in depth) | Mistakes: a wrong branch or version, an unsigned tag, an untested commit, missing notes. It doesn't stop an attacker who can edit the workflow. |
| `Authenticate commits` (`validate`) and `Commit messages` (`commitlint`), required on `main` and `release/v1` | GitHub | Mistakes, and unsigned commits from honest contributors. They run on `pull_request`, so they run the pull request's own scripts, and a pull request can change its own check: they aren't the boundary. |
| Local range check, `scripts/check-release-range.sh`, run by the tagging maintainer and again by the approving maintainer, from the last release's tree, with their own copy of the commit-signer list. Each commit since the last release must be signed by an allowed key, and must be one of the commits of a pull request merged into `release/v1` that a writer other than the pull request's and the commit's authors approved, on that commit or a descendant of it, in their latest review. | the maintainers | Unsigned or unknown-signed commits, and commits that no other writer approved, reaching a release, including through a pull request that changed CI's own checks. It doesn't prove that anyone read each commit: one approval of a pull request's head covers all its commits. Its GitHub look-ups haven't yet been run against GitHub itself. |

The boundary for the code is therefore review plus the local range check; the boundary for the
release is the tag ruleset, the `release` environment and the npm trusted publisher.

## Trusted parties

Beyond the `release-maintainers` team, the repository's admins and the organisation's owners can
change the tag ruleset and the `release` environment, and then publish alone. They are part of the
trusted set whatever the settings say, so that set is kept small: no account holds the admin role
on the repository unless a documented job needs it, and the npm package's owners are exactly the
release maintainers. GitHub (its runners and its OIDC tokens), npm and Sigstore are trusted to
run the workflow, publish the tarball and record its provenance.

## Why signed tags, and not semantic-release

- **The package handles secret keys.** It derives and holds spending and encryption keys,
  mnemonics and key files, so a malicious publish could steal users' funds. A two-person rule on
  publishing, no long-lived tokens, provenance, and builds kept away from credentials are
  proportionate to that.
- **It fits signing with a FIDO key.** Every commit is signed by a key in
  `ALLOWED_COMMIT_SIGNERS`, which lists every contributor's signing key; maintainers sign with a
  hardware key, one touch per commit. Fast-forward merges keep those signatures, and a signed tag
  extends the chain to the release itself. semantic-release creates its release tags from CI,
  unsigned and lightweight, and needs a token that can push to the repository, even for a dry
  run.
- **A version is a human decision.** For a crypto library, whether a change to a key format, a
  proof encoding or decoding is breaking is a judgement. A reviewed, hand-edited changelog section
  records it; a version computed from commit messages doesn't.
- **Untested builds aren't published.** The tagged commit must have passed `ci.yml`, and the
  tarball published is the one that was smoke-tested.

The trade-off: nothing can be released while only one release maintainer is available. The fix is
a third member of the team, not an admin bypass.
