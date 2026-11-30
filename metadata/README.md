# Chain metadata

The `polymesh-client` feature generates its chain API (`src/polymesh_api.rs`) at compile time from
the file below, so building the client needs no node.

| File | What it is |
|---|---|
| `polymesh-v8.2.1.scale` | Polymesh v8.2.1 runtime metadata, V14: the hex-decoded `result` of `state_getMetadata` from a node of the `polymeshassociation/polymesh:8.2.1-mainnet-debian` image run with `--dev`. `System.Version`: `spec_name` `polymesh_dev`, `spec_version` `8002010`, `impl_version` `0`, `transaction_version` `8`, as in the `v8.2.1` tag of the Polymesh repository. polymesh-api's codegen reads only V14, which is what `state_getMetadata` returns. |

A test (`src/polymesh_api.rs`, run by `npm run test:native:client`) checks that the file is that
runtime, and that no storage entry has a `Compact` key: polymesh-api-codegen 3.9.1 drops the
`Compact` wrapper from storage key types, so its query for such an entry would build the wrong key
([polymesh-api#9](https://github.com/PolymeshAssociation/polymesh-api/issues/9)).

## Updating for a new runtime

1. Save the metadata of a node running the new runtime:

   ```sh
   curl -s -H 'Content-Type: application/json' \
     -d '{"id":1,"jsonrpc":"2.0","method":"state_getMetadata","params":[]}' http://127.0.0.1:9944 |
     node -e 'let s="";process.stdin.on("data",d=>s+=d).on("end",()=>process.stdout.write(Buffer.from(JSON.parse(s).result.slice(2),"hex")))' \
     > metadata/polymesh-vX.Y.Z.scale
   ```

2. Point `src/polymesh_api.rs` (the macro, the `include_bytes!` and the test) and the `Cargo.toml`
   comments at the new file, and set the test's expected `spec_name` and `spec_version` to the
   new runtime's.

To build against a running node instead, enable the `download_metadata` feature. It reads the
metadata from `POLYMESH_NODE_URL` (default `ws://localhost:9944`) at compile time.
