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
on their own machine ([the range check](#the-range-check)), then push a signed, annotated
`v<version>` tag on `release/v1` (a beta) or `main` (a stable release). The tag push runs
`.github/workflows/release.yml`:

1. `verify` checks the tag's name, that it is annotated, signed by a release maintainer's key and
   on the workflow's commit, the branch, the version in the version files, and a successful
   `ci.yml` run on the commit. It saves the changelog section as the release notes.
2. `build` builds with `./build.sh --locked`, with no secrets and no caches, then packs the
   package and smoke-tests the tarball.
3. `publish` waits for a second release maintainer to approve the `release` environment, then
   publishes that same tarball with provenance, through npm trusted publishing. No npm token is
   used or stored.
4. `github-release` creates the GitHub release from the same notes and tarball.

npm can configure a trusted publisher only for a package that exists, so the package is created
by hand as `0.0.0`: a placeholder with no code, whose README points to the betas. The first beta,
`1.0.0-beta.1`, is the first version with code, and the first published through the workflow.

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
| `Authenticate commits` (`validate`) and `Commit messages` (`commitlint`), required on `main` and `release/v1` | GitHub | Mistakes, and unsigned commits from honest contributors. They run on `pull_request`, so they run the pull request's own workflow file and scripts, and a pull request can change its own check: they aren't the boundary. `pull_request_target`, which would run the base branch's, is blocked by default on public repositories since 2 December 2026. |
| [The range check](#the-range-check), run by the tagging maintainer and again by the approving maintainer, from the last release's tree, with their own copy of the commit-signer list | the maintainers | Unsigned or unknown-signed commits, and commits that no other writer approved, reaching a release, including through a pull request that changed CI's own checks |

The boundary for the code is therefore review plus the local range check; the boundary for the
release is the tag ruleset, the `release` environment and the npm trusted publisher.

## The range check

`scripts/check-release-range.mjs` checks the code a release adds. The maintainer who tags a
release runs it, and the maintainer who approves the deployment runs it again, each on their own
machine, with their own copy of the commit-signer list (`ALLOWED_COMMIT_SIGNERS`) and their own gh
login. [RELEASING.md](../RELEASING.md), 3.1 step 1, gives the commands.

Every commit in `<prev>..<sha>`, merge commits included, must:

- have a good signature by a key in the commit-signer lists (git's `%G?` is `G`): an SSH key in
  `ALLOWED_COMMIT_SIGNERS`, or a GPG key in `ALLOWED_COMMIT_GPG_KEYS`, which the check imports alone
  into a throwaway GnuPG home so that no other keyring counts; and
- be covered by an approval. An approval covers a commit when all of these hold:
  - it is in a pull request merged into `release/v1`, and the commit is one of that pull
    request's commits. A pull request that only mentions the SHA doesn't count;
  - it was given on that commit or a descendant of it (the review's commit), so an approval of an
    older head doesn't cover commits pushed after it;
  - it is the approver's latest review that isn't a comment, so an approval that was withdrawn
    (changes requested later) or dismissed doesn't count;
  - the approver has write access to the repository (GitHub reports `admin` or `write`; the
    maintain role reads as `write`), and is neither the pull request's author nor a GitHub author
    of the commit. Logins are compared without case, and reviews by deleted accounts are skipped.

It fails closed. A pull request with 100 or more commits or reviews, more than gh returns, isn't
read in part: it covers nothing. An approval whose commit isn't in the clone covers nothing (the
check prints the `git fetch` command), and a failed or malformed GitHub look-up stops the check.

`<prev>` is the last published release tag. The first beta has no earlier release, so its range
starts after `6ca5358`, the tip of `main` before v1: the last code merged through a reviewed pull
request. Every commit that ships in v1 is then checked.

`main` doesn't count as a release branch: the `release/v1` → `main` pull request contains every
commit, and its approval would cover them all. A hotfix merged into `main` first is covered by the
reviewed pull request that brings it into `release/v1`.

CI's commit checks run a pull request's own scripts, so a pull request can change them. The range
check is run instead from the last release's tree, so a pull request since then can't change it: a
change to the check takes effect one release later, after it has itself been checked. The first
beta's `<prev>` has no copy, so the first beta runs the copy at the commit being released, after
the maintainer has read it in full.

What it doesn't prove: that anyone read each commit. An approval shows only that a writer other
than the authors approved a head containing the commit, and one approval of a large pull request
covers all its commits.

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
  `ALLOWED_COMMIT_SIGNERS`, which lists every contributor's SSH signing key, or in
  `ALLOWED_COMMIT_GPG_KEYS` for a contributor who signs with GPG (a GPG key on a hardware token
  works the same way); maintainers sign with a hardware key, one touch per commit. Tags stay
  SSH-signed, by the release maintainers' keys in `ALLOWED_SIGNERS`. Fast-forward merges keep those signatures, and a signed tag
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
