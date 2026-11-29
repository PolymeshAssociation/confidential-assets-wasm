# Chain metadata

The `polymesh-client` feature generates its chain API (`src/polymesh_api.rs`) at compile time from
the file below, so building the client needs no node.

| File | What it is |
|---|---|
| `polymesh-v8.2.1.scale` | Polymesh v8.2.1 runtime metadata, V16, as saved by `polymesh-types` (`scripts/fetchDefinitions.ts`, polkadot.js `api.runtimeMetadata.toHex()`) when it was updated for the 8.2.1 chain (commit `03bf5cd`). It is the hex-decoded `result` of that `metadata.json`. `System.Version`: `spec_name` `polymesh_dev`, `spec_version` `8002010`, `impl_version` `0`, `transaction_version` `8`, as in the `v8.2.1` tag of the Polymesh repository. |
| `polymesh-v8.2.1.v14.scale` | The same metadata as V14, derived from `polymesh-v8.2.1.scale` by `scripts/metadata-v14`. polymesh-api's codegen reads only V14. The codegen macro reads this file. |

The V14 file keeps the V16 type registry and every pallet's storage, calls, events, constants and
errors. It drops what V14 has no place for: docs and deprecation info on pallets, associated types,
view functions, runtime APIs, outer enums and custom metadata. Conversion also fails if a storage entry other than
`ConfidentialAssets.SettlementLegCount` has a `Compact` value or key: polymesh-api's codegen
drops the `Compact` wrapper from storage types, so the client reads such an entry without the
generated query (see `KNOWN_COMPACT_STORAGE` in `scripts/metadata-v14/src/main.rs`). CI checks that it is up to date, and
that `polymesh-v8.2.1.scale` is the baseline runtime (`spec_name` `polymesh_dev`, `spec_version`
`8002010`, the tool's `EXPECTED_SPEC_NAME` and `EXPECTED_SPEC_VERSION`):

```sh
cargo run --locked --manifest-path scripts/metadata-v14/Cargo.toml -- \
  check metadata/polymesh-v8.2.1.scale metadata/polymesh-v8.2.1.v14.scale
```

## Updating for a new runtime

1. Save the metadata of a node running the new runtime as `{"result": "0x6d657461..."}`, for example with `polymesh-types`' `fetchDefinitions.ts`. Then write its bytes:
   `cargo run --manifest-path scripts/metadata-v14/Cargo.toml -- extract metadata.json metadata/polymesh-vX.Y.Z.scale`
2. Derive the V14 file:
   `cargo run --manifest-path scripts/metadata-v14/Cargo.toml -- convert metadata/polymesh-vX.Y.Z.scale metadata/polymesh-vX.Y.Z.v14.scale`
   Both commands print `System.Version`. Check it against the runtime's `spec_version`.
3. Point `src/polymesh_api.rs`, `Cargo.toml` and the CI check at the new files, and set
   `EXPECTED_SPEC_NAME` and `EXPECTED_SPEC_VERSION` in `scripts/metadata-v14/src/main.rs` to the
   new runtime's.

To build against a running node instead, enable the `download_metadata` feature. It reads the
metadata from `POLYMESH_NODE_URL` (default `ws://localhost:9944`) at compile time.
