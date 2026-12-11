# Working on this repository

These rules are for anyone changing this repository: maintainers, contributors and coding agents.
How to build and test is in [DEVELOPMENT.md](DEVELOPMENT.md). This file says what a change has to
meet.

## Design: fix the cause, not the symptom

Before writing a fix, ask what you would write if you were designing this part from scratch. Then
make the code look like that.

- **Upstream first.** If the cleaner fix belongs in DART, polymesh-api or the Polymesh pallet,
  raise it there. A local workaround is allowed only while the upstream fix is pending. Its comment
  must say why it's needed and what removes it.
- **Use standard tooling.** Don't hand-roll what parity-scale-codec, polymesh-api's generated
  types, wasm-bindgen attributes, js-sys or DART already provide. Types that mirror chain storage
  come from the metadata, not from hand-written structs.
- **One way to do each thing.** When you add a new path, delete the old one. Don't leave two
  parsers, two error builders or two wordings of the same rule.
- **Remove quirks instead of documenting them.** Don't add a special case, a flag, an allow-list
  entry or a doc caveat to explain odd behaviour when the behaviour can be fixed.
- **No speculative structure.** No helper with a single caller unless it names something real. No
  defensive check for a state that can't happen. Nothing made `pub` (or `#[doc(hidden)] pub`) only
  so that a test can reach it: use in-crate tests.
- **Tests pin behaviour, not accidents.** Don't assert on incidental message wording, and don't
  pin a bug.
- **No process history in the repository.** Code, comments, tests and tracked docs describe what
  is, not how it got there:
  - no review or ticket ids;
  - no "previously", "now", "the review asked";
  - MIGRATION.md is the one place that compares with an older version.

  Working notes, plans and review reports are never committed.

## The JavaScript API contract

- **Strict input parsing.** Exported functions take caller data as `JsValue` and parse it with the
  helpers in `src/convert.rs` and `src/core/parse.rs`. Don't export `&[u8]`, `Vec<u8>` or `&str`
  parameters for caller data. Wrong types are `InvalidInput`, never coerced.
- **Option objects** are read through the one options reader: a missing or wrong field is
  `InvalidInput` naming the field. `null` and `undefined` both mean "absent" for an optional
  argument.
- **64-bit values are `bigint`.** Every `u64` crossing into JS is a `bigint`. Balance inputs accept
  `bigint`, a safe-integer `number`, a decimal string or a `0x` hex string.
- **Decoding.** Every SCALE decode of caller bytes goes through `core::codec::decode_exact`.
- **No panics reachable from JS.** No `unwrap`, `expect`, `panic!` or panicking indexing (clippy
  denies them in `lib.rs`).
- **Naming and hex.** JS names are camelCase, via `js_name`. Hex output is lowercase with `0x`;
  hex input accepts `0x` or `0X` and either case.
- **Error codes are the contract** (`src/error.rs`); messages are not. A change to a code, a name,
  a signature or JS-visible behaviour is a breaking change:
  - mark the commit with `!` and a `BREAKING CHANGE:` footer;
  - add its MIGRATION.md entry in the same commit.
- **Every exported method is exercised by a wasm-bindgen test.** `npm run check:bindings` and its
  client variant enforce this.
- **The API snapshot** (`api/dart-wasm.d.ts`), the TypeScript checks and the examples are kept in
  step with every rename.

## Before you commit

- Run every check in [DEVELOPMENT.md](DEVELOPMENT.md#tests-and-checks) that your change can
  affect.
- Client changes also run the chain examples against a local node
  ([Integration tests](DEVELOPMENT.md#integration-tests-against-a-local-chain)).
- Commits follow Conventional Commits, with a scope from `commitlint.config.js`. They are signed,
  and they don't credit tools or AI assistants.

## Branches and pull requests

- **Pull requests go into `release/v1`.** It holds the v1 work, and betas are tagged on it.
- **`main` is the last stable release.** It moves only when a stable release fast-forwards it to
  `release/v1` ([RELEASING.md, section 3](RELEASING.md#3-a-stable-release)). Don't open a pull
  request into it, except for a fix to a stable release, which then reaches `release/v1` through
  its own reviewed pull request.
- **One change per commit.** The changelog has one entry per commit, from its subject, so a
  commit that does three things gets one entry for all three and can't be reverted in part.
- **Reviewers approve; they don't merge.** A maintainer merges by pushing the reviewed head
  (`git push origin <branch>:release/v1`), so that every commit keeps its author's signature.
  GitHub's merge buttons rewrite the commits and sign them with GitHub's key, which the release
  range check doesn't accept.
