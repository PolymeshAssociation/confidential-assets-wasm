//! The Polymesh chain API (`Api`, the chain's `types` and `api` call builders), generated at
//! compile time by polymesh-api's codegen macro.
//!
//! It is generated from the checked-in Polymesh v8.2.1 metadata
//! (`metadata/polymesh-v8.2.1.v14.scale`, see `metadata/README.md`), so building the client needs
//! no node. The `download_metadata` feature generates it from a running node instead.
//!
//! This replaces the `polymesh-api` crate, whose `polymesh_v8` feature bundles an earlier
//! runtime's metadata (8.0.1 in 3.14.0, 8.2.0 in 3.14.1) and has no way to supply another file.
//! The macro and its output are that crate's, so its paths (`polymesh_api::types::...`) carry
//! over as `crate::polymesh_api::...`.

// The generated code tests polymesh-api's features. This crate mirrors `serde` (see Cargo.toml),
// which polymesh-api-client needs, but not `std`, `type_info` or `ink`. It also exports more than
// the client uses, and its call builders take one argument per call parameter.
#![allow(dead_code, unexpected_cfgs, clippy::too_many_arguments)]

pub use polymesh_api_client as client;
pub use polymesh_api_client::ChainApi;

#[cfg_attr(
    not(feature = "download_metadata"),
    polymesh_api_codegen_macro::codegen_api(metadata_file = "metadata/polymesh-v8.2.1.v14.scale")
)]
#[cfg_attr(
    feature = "download_metadata",
    polymesh_api_codegen_macro::codegen_api(metadata_url = "POLYMESH_NODE_URL")
)]
mod polymesh {}

pub use polymesh::*;

// The codegen macro reads the metadata file itself, which Cargo doesn't track. Including it here
// rebuilds this module when the file changes. A `const` that nothing uses isn't in the binary.
#[cfg(not(feature = "download_metadata"))]
const _: &[u8] = include_bytes!("../metadata/polymesh-v8.2.1.v14.scale");
