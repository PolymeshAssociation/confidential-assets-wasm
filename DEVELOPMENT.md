# Polymesh DART WASM Development Guide

This guide is for the library's maintainers: the repository layout, the builds, the tests and
checks, and upgrading DART. Using the library in an application is in [README.md](README.md) and
[docs/BROWSER.md](docs/BROWSER.md); releasing it is in [RELEASING.md](RELEASING.md).

## Table of Contents

1. [Architecture Overview](#architecture-overview)
2. [Key Concepts](#key-concepts)
3. [Building the WASM Package](#building-the-wasm-package)
4. [Testing](#testing)
5. [Checking the Examples](#checking-the-examples)
6. [Upgrading DART](#upgrading-dart)

## Architecture Overview

The `@polymesh/dart-wasm` package provides WebAssembly bindings for the Polymesh DART protocol. It wraps the core Rust implementation with JavaScript/TypeScript-friendly APIs using `wasm-bindgen`.

### Key Components

```
confidential-assets-wasm/
├── src/
│   ├── lib.rs             # Entry point, init(), version(), module exports
│   ├── error.rs           # DartWasmError and its stable error codes (error_codes!: one line per code)
│   ├── string_enum.rs     # string_enum!: an enum, its names and its TypeScript union from one declaration
│   ├── keys.rs            # MasterSeed, AccountKeys, public keys, mediator affirmation proofs
│   ├── key_file.rs        # Encrypted key files (encryptKeyFile, decryptKeyFile)
│   ├── account.rs         # AccountAssetState and the proofs that update it
│   ├── asset.rs           # AssetState
│   ├── settlement.rs      # SettlementBuilder, LegBuilder, encrypted and decrypted legs
│   ├── settlement/        # leg.rs (leg checks), instant.rs (instant settlement)
│   ├── curve_tree.rs      # Curve tree paths, roots and the leaf path builders
│   ├── proof_accessors.rs # nullifier(), updatedCommitment(), legRef(), ... on state proofs
│   ├── convert.rs         # Conversion of JavaScript arguments (BalanceLike, BytesLike, keys)
│   ├── ts_types.rs        # TypeScript types added to the generated .d.ts
│   ├── core/              # Pure Rust helpers: codecs, strict parsing, decryption, state format
│   ├── recovery/          # Account state recovery (derive, upcoming nullifiers, replay)
│   ├── client.rs          # Optional PolymeshClient (polymesh-client feature)
│   ├── client/            # PolymeshSigner and the client's curve trees
│   ├── polymesh_api.rs    # The chain API, generated from metadata/polymesh-v8.2.2.scale
│   └── test_support/      # Native test ledger and fixture generation
├── api/                   # The API snapshot, api/dart-wasm.d.ts (see The API snapshot)
├── examples/              # Browser and Node.js examples, checked by `npm run examples:check`
├── tests/                 # wasm-bindgen tests, fixtures and shared test vectors
├── docs/                  # Browser applications, key file format, state recovery walkthrough
├── schemas/               # JSON Schema of the encrypted key file
├── scripts/               # Packaging, binding coverage, type, example and release checks
├── metadata/              # Checked-in Polymesh v8.2.2 runtime metadata
├── Cargo.toml             # Rust dependencies and features
├── package.json           # npm scripts
└── build.sh               # Build script for all targets
```

### Data Flow

1. **Key Derivation**: BIP-39 mnemonic → `MasterSeed` → `m/44'/595'/{account}'/0/0` → `AccountKeys`
2. **Proof Generation**: Keys + state + curve tree path → WASM → zero-knowledge proof → serialized proof (`toBytes()` / `toHex()`), which the chain verifies
3. **State Update**: the proof leaves a pending `AccountAssetState`; the host commits it at the leaf the transaction inserted, or discards it (see [Pending state](README.md#pending-state-commit-or-discard))

## Key Concepts

### PolymeshClient Feature (Optional)

The `PolymeshClient` and signers are NOT included by default. They are provided as an optional feature for testing and development purposes.

**Default build** (use this for production):
```bash
./build.sh
```
This creates minimal, optimized WASM bindings with only proof generation APIs.

**Build with PolymeshClient** (for testing/development with Polymesh-specific convenience methods):
```bash
./build_with_rust_client.sh
```
This includes `PolymeshClient`, `PolymeshSigner`, and related APIs. `FEATURES=dev-helpers ./build_with_rust_client.sh` also includes the development-chain helpers `PolymeshClient.onboardSigner` and `onboardConfidentialRoles` (the `dev-helpers` feature), which Alice signs.

The feature flag in `Cargo.toml`:
```toml
[features]
default = ["console_error_panic_hook"]  # no PolymeshClient by default
polymesh-client = ["serde", "polymesh-api-client", "polymesh-api-codegen-macro", ...]
dev-helpers = ["polymesh-client"]  # onboardSigner, onboardConfidentialRoles
```

The client build generates its chain API from the checked-in Polymesh v8.2.2 metadata ([`metadata/`](metadata/README.md)), so it needs no node. To generate it from a running node's metadata instead, add the `download_metadata` feature (`FEATURES=polymesh-client,download_metadata ./build_with_rust_client.sh`), which reads `POLYMESH_NODE_URL` (default `ws://localhost:9944`).

The integrator's view of the two builds (what each holds, their sizes, which to use) is in [Chain clients](README.md#chain-clients).

## Building the WASM Package

### Prerequisites

Install the required tools:

```bash
# Install rustup. The toolchain pinned in rust-toolchain.toml (nightly-2026-09-01, with the
# wasm32-unknown-unknown target and clippy) is installed on the first cargo command here.
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
rustup toolchain install   # optional: install the pinned toolchain now

# Install wasm-pack, the version CI uses
cargo install wasm-pack --version 0.15.1 --locked
```

Node.js 22 or later runs the Node.js build, the tests and the examples; CI uses Node.js 22.

On Apple Silicon, if `wasm-pack` fails with `bad CPU type in executable`, the installed binary is an x86_64 build. Reinstall it with `cargo install --force wasm-pack`.

### Build Commands

#### Build for all targets (recommended)

```bash
./build.sh            # or ./build.sh --locked, as CI and the release build
```

Arguments are passed on to cargo, after wasm-pack's `--`: `./build.sh --locked` fails rather than
update `Cargo.lock`. This creates three output directories:
- `pkg/` - For bundlers (webpack, rollup, parcel, etc.)
- `pkg-web/` - For direct browser use with ES modules
- `pkg-node/` - For Node.js applications

#### Build the npm package

The published package, `@polymesh/dart-wasm`, is one `dist/` directory that holds all three
builds. The root `package.json` is private: only `dist/` is ever packed or published.

```bash
npm run package      # ./build.sh --locked, then npm run assemble
```

`npm run assemble` (`scripts/assemble-package.mjs`) writes `dist/`:

| Import | Gets | Build |
| --- | --- | --- |
| `@polymesh/dart-wasm` in Node.js (`require` or `import`) | `dist/node/` | `pkg-node/` (CommonJS) |
| `@polymesh/dart-wasm` in a bundler | `dist/bundler/` | `pkg/` |
| `@polymesh/dart-wasm/web` | `dist/web/` | `pkg-web/` |
| `@polymesh/dart-wasm/web/polymesh_dart_wasm_bg.wasm` | the web build's `.wasm`, for `initSync` or `init(url)` | `pkg-web/` |

The package also ships `README.md`, `LICENSE`, `MIGRATION.md`, `QUICKSTART.md`, the integrator
guides `docs/BROWSER.md`, `docs/KEY_FILE_FORMAT.md` and `docs/RECOVERY.md` (not
`docs/RELEASE_DESIGN.md`), and `schemas/dart-key-file-v1.schema.json`. Links in a shipped
Markdown file are relative only to shipped files; links to the rest of the repository are absolute
GitHub URLs, and the package smoke test checks this. The package version is the `[package]` version in `Cargo.toml`;
its name and metadata come from the root `package.json`. The script fails unless the three builds
are present, have that version and have byte-identical `.wasm` binaries, and are default-features
builds: it refuses the output of `./build_with_rust_client.sh`, since the client and `dev-helpers`
are never published.

To pack the package and test the tarball, as CI's `package` job and the release build do:

```bash
npm run package
npm pack ./dist                                           # writes polymesh-dart-wasm-<version>.tgz
npm run smoke:package -- polymesh-dart-wasm-<version>.tgz
```

`scripts/smoke-package.mjs` installs the tarball into a new project in a temporary directory and
checks its contents, then loads it through `require`, `import`, `@polymesh/dart-wasm/web` (with
`initSync` and the exported `.wasm`) and the bundler build. Node.js can't resolve the bundler
entry itself, since it always applies the `node` condition. So the script resolves `exports['.']`
with a bundler's conditions, and imports that file through Node's WebAssembly ES module
integration (`--experimental-wasm-modules`), which is what a bundler implements. Last, it runs
`scripts/smoke.mjs` against the installed package. Use `npm pack ./dist --dry-run` to list the
files without writing the tarball.

#### The API snapshot

`api/dart-wasm.d.ts` is the public API: the generated `.d.ts` of the Node.js build (`pkg-node/`,
default features), checked in. The bundler build's `.d.ts` is the same file, and the web build's
adds only `init`/`initSync`. CI's `build` job runs `npm run api:check` after `./build.sh --locked`,
and fails with a diff (`-` snapshot, `+` build) when the build's types differ from the snapshot.
So every change to the published types, including one that only a doc comment or a dependency
update makes, shows up in the pull request's diff.

To change the API on purpose, rebuild and update the snapshot in the same commit as the change:

```bash
./build.sh --locked   # or only the Node.js build, with wasm-pack's --target nodejs --out-dir pkg-node
npm run api:snapshot  # rewrites api/dart-wasm.d.ts from pkg-node/
git diff api/         # review it, then commit it with the change
```

Don't edit the snapshot by hand. Both scripts refuse a polymesh-client build
(`./build_with_rust_client.sh` writes `pkg-node/` too). If the diff removes or changes anything a
consumer uses (an export, a parameter or return type, a class member), the change is breaking: add
a row to `MIGRATION.md` and mark the commit breaking (`feat(scope)!:` or a `BREAKING CHANGE:`
footer), so the changelog records it.

#### Build for specific targets

`./build.sh` runs these three builds, each with `--release` and `--scope polymesh`:

```bash
# For bundlers (webpack, rollup, etc.)
wasm-pack build --release --target bundler --out-dir pkg --scope polymesh

# For web browsers (ES modules)
wasm-pack build --release --target web --out-dir pkg-web --scope polymesh

# For Node.js
wasm-pack build --release --target nodejs --out-dir pkg-node --scope polymesh
```

For a build with debug symbols and without optimization, use `--dev` instead of `--release`.

### Build Options

The release profile in `Cargo.toml` optimizes for size, and `wasm-pack build --release` then runs
`wasm-opt` on the binary:

```toml
[profile.release]
opt-level = "s"
lto = true
```

The README quotes the resulting sizes ([Chain clients](README.md#chain-clients)): check them
after a change to the profile or the dependencies.

## Testing

### Tests and checks

CI runs each check in this table (`.github/workflows/ci.yml`). A script that reads a build fails
without it, so build first as the last column says.

| Script | What it checks | Build first |
| --- | --- | --- |
| `npm test` | `test:native`, then `test:wasm` | |
| `npm run test:native` | The native tests (`cargo test --lib`) | |
| `npm run test:native:client` | The native tests with the `polymesh-client` feature | |
| `npm run test:wasm` | The wasm-bindgen tests in Node.js (`wasm-pack test --node --release`) | |
| `npm run test:wasm:client` | The in-crate wasm tests and the client's (`tests/wasm_client.rs`), with the client built in | |
| `npm run test:browser` | The wasm tests in headless Firefox (see [Browser tests](#browser-tests)) | |
| `npm run lint` | rustfmt, and clippy with `-D warnings`, with and without `polymesh-client` | |
| `npm run coverage` | Native test coverage (`cargo llvm-cov`, from a clean coverage state), then `coverage:core` | No build: install `cargo-llvm-cov` and the `llvm-tools-preview` component |
| `npm run coverage:core` | Fails below 90% line coverage of `src/core/` and `src/recovery/` (without `recovery/bindings.rs`), and of any new directory under `src/` | `npm run coverage`, which runs it |
| `npm run check:bindings` | Every exported JS binding has a wasm test, or an entry in `scripts/binding-coverage-allow.json` (its header comment gives the matching rules) | `./build.sh` |
| `npm run check:bindings:client` | The same over the client's bindings, with `scripts/binding-coverage-allow-client.json`, which gives the reason each untested client binding is exempt (most need a live node) | `npm run build:node:client` |
| `npm run test:scripts` | The binding check itself, against its fixtures | |
| `npm run api:check` | The build's public types match `api/dart-wasm.d.ts` (see [The API snapshot](#the-api-snapshot)) | `./build.sh` |
| `npm run types-check` | `scripts/types-check.ts` against `pkg-node/` and `scripts/types-check-client.ts` against `pkg-node-client/`, and no snake_case parameter names | `./build.sh` and `npm run build:node:client` |
| `npm run examples:check` | Every example parses and type-checks (see [Checking the Examples](#checking-the-examples)) | `./build.sh` and `npm run build:node:client` |
| `npm run test:js` | Node.js checks that need JavaScript: objects stay usable after an error, `clear()`, and the JS-only methods wasm-bindgen generates | `./build.sh` |
| `node scripts/smoke.mjs` | `pkg-node/` loads, `version()` is the `Cargo.toml` version, and a mnemonic, a registration proof and an error work | `./build.sh` |
| `npm run smoke:package -- <tarball>` | The packed npm package installs and loads through every entry point (see [Build the npm package](#build-the-npm-package)) | `npm run package`, then `npm pack ./dist` |
| `npm run test:release` | The release scripts: changelog, version bump, tag and release range checks | |
| `node scripts/check-changelog.mjs` | `cliff.toml` neither drops, leaks, misfiles nor duplicates a commit since the last `v*` tag, and `CHANGELOG.md` starts with its header | A clone with the tags; `npm ci` installs git-cliff |

CI also runs clippy for `wasm32-unknown-unknown` (with each feature set), and the key file interop
check against polkadot.js and the JSON Schema (`scripts/key-file-interop/`);
`.github/workflows/ci.yml` has the commands.

### Test fixtures

The wasm tests read fixtures from `tests/fixtures/` (paths, proofs and states that need a ledger to build), generated by the ignored `dump_*` native tests in `src/test_support/fixtures.rs`. To regenerate them after a deliberate format change, run them all, then commit `tests/fixtures/`:

```bash
cargo test --lib dump_ -- --ignored
```

### Browser tests

The same wasm tests also run in headless Firefox. They need Firefox and `geckodriver`:

```bash
cargo install geckodriver
```

```bash
npm run test:browser
```

`npm run test:browser` runs `wasm-pack test --headless --firefox --release` with `WASM_BINDGEN_USE_BROWSER=1` and `WASM_BINDGEN_TEST_TIMEOUT=600`. Without `WASM_BINDGEN_USE_BROWSER=1`, `--headless` skips every test suite (they are configured for Node.js) and still exits 0. To use Chrome instead, install a `chromedriver` that matches the installed Chrome version and run:

```bash
WASM_BINDGEN_USE_BROWSER=1 wasm-pack test --headless --chrome
```

Without `--headless`, `wasm-pack test` serves the tests at a printed URL to open in any browser.

### Integration tests against a local chain

The Node.js examples in `examples/` run full flows (account and asset registration, minting, settlement, affirmations, claims) against a local development chain.

1. Build and start a Polymesh node from the `dart-patch28` branch of the Polymesh repository (spec `8002020`), the runtime the client's checked-in metadata is from:

   ```bash
   cargo build --release
   ```

   ```bash
   ./target/release/polymesh --dev --tmp
   ```

2. Build the Node.js package with `PolymeshClient` and the development-chain helpers the examples use (`onboardSigner`, `onboardConfidentialRoles`; the `dev-helpers` feature). The examples load it from `pkg-node-client/`:

   ```bash
   npm run build:node:client
   ```

3. Install the WebSocket package the examples load (`ws`, a devDependency), and run them:

   ```bash
   npm install
   ```

   ```bash
   node examples/node-example.js
   ```

   ```bash
   node examples/node-example-multi-leg.js
   ```

   ```bash
   node examples/node-example-instant-and-revert.js
   ```

   ```bash
   node examples/node-example-instant-settlement.js
   ```

   ```bash
   node examples/node-example-fee-relayer.js
   ```

The examples onboard their own identities and role claims, using Alice as the trusted claim issuer. `examples/node-example-keys.js` needs no chain, only `pkg-node/` from `./build.sh`.

## Checking the Examples

`npm run examples:check` runs `node --check` on every `examples/*.js` and `examples/web/*.js`, and type-checks them and `examples/*.ts` with `tsc --allowJs --checkJs --noEmit` (`scripts/tsconfig.examples-check.json`, strict) against the built `.d.ts` files, so build first:

```bash
./build.sh                  # pkg-web (web/basic-keys.js) and pkg-node (node-example-keys.js)
npm run build:node:client   # pkg-node-client: the client examples
npm run examples:check
```

The client examples are the main type check of the `PolymeshClient` and `PolymeshSigner` API, so a client method an example doesn't call is type-checked only if `scripts/types-check-client.ts` names it (`npm run types-check`). CI runs the check in its `build` job. The browser script is in `examples/web/`, whose `package.json` sets `"type": "module"`, so Node and tsc read it as an ES module on every Node version, without relying on Node's module syntax detection. `scripts/examples-env.d.ts` declares the few Node.js globals the examples use, so the check needs no `@types/node`.

## Upgrading DART

When `Cargo.toml` moves to a new `polymesh-dart` tag:

- Re-check the code that maps DART's errors to error codes against DART's `Error` and `KeyPairInconsistency`: both are `#[non_exhaustive]`, so a new variant falls into a wildcard arm without a compiler error. The mappings are `leg_decrypt_error` and `decrypt_as_mediator_or_auditor` (`src/core/decrypt.rs`), `bundle_error` (`src/settlement/instant.rs`), `is_key_mismatch` (`src/keys.rs`) and `trustee_error` (`src/trustee.rs`).
- Regenerate the fixtures ([Test fixtures](#test-fixtures)) and the test vectors in `tests/vectors/` only for a deliberate format change, and record it in MIGRATION.md.
- Check the chain's runtime: the client's API is generated from `metadata/polymesh-v8.2.2.scale` (see [`metadata/README.md`](metadata/README.md)).

## Additional Resources

- [wasm-bindgen Documentation](https://rustwasm.github.io/wasm-bindgen/)
- [WASM Pack Guide](https://rustwasm.github.io/wasm-pack/)
- [Polymesh DART Paper](https://assets.polymesh.network/P-DART-v1.pdf)
- [GitHub Repository](https://github.com/PolymeshAssociation/confidential-assets-wasm)
- [polymesh-dart](https://github.com/PolymeshAssociation/polymesh-dart) (the DART library)
