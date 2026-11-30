//! The Polymesh chain API (`Api`, the chain's `types` and `api` call builders), generated at
//! compile time by polymesh-api's codegen macro.
//!
//! It is generated from the checked-in Polymesh v8.2.1 metadata
//! (`metadata/polymesh-v8.2.1.scale`, see `metadata/README.md`), so building the client needs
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
    polymesh_api_codegen_macro::codegen_api(metadata_file = "metadata/polymesh-v8.2.1.scale")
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
const _: &[u8] = include_bytes!("../metadata/polymesh-v8.2.1.scale");

#[cfg(all(test, not(feature = "download_metadata"), not(target_arch = "wasm32")))]
mod tests {
    use codec::Decode;
    use frame_metadata::{v14::StorageEntryType, RuntimeMetadata, RuntimeMetadataPrefixed};
    use scale_info::{form::PortableForm, PortableRegistry, TypeDef};

    fn metadata() -> frame_metadata::v14::RuntimeMetadataV14 {
        let bytes = include_bytes!("../metadata/polymesh-v8.2.1.scale");
        match RuntimeMetadataPrefixed::decode(&mut &bytes[..]).unwrap().1 {
            RuntimeMetadata::V14(metadata) => metadata,
            _ => panic!("the codegen reads only V14 metadata"),
        }
    }

    /// The metadata is Polymesh v8.2.1's develop runtime: `System.Version` starts with
    /// `spec_name`, `impl_name`, `authoring_version` and `spec_version`.
    #[test]
    fn metadata_is_polymesh_v8_2_1() {
        let metadata = metadata();
        let system = metadata
            .pallets
            .iter()
            .find(|p| p.name == "System")
            .unwrap();
        let version = system
            .constants
            .iter()
            .find(|c| c.name == "Version")
            .unwrap();
        let mut input = &version.value[..];
        let spec_name = String::decode(&mut input).unwrap();
        let _impl_name = String::decode(&mut input).unwrap();
        let _authoring_version = u32::decode(&mut input).unwrap();
        let spec_version = u32::decode(&mut input).unwrap();
        assert_eq!(
            (spec_name.as_str(), spec_version),
            ("polymesh_dev", 8_002_010)
        );
    }

    /// No storage entry has a `Compact` key, or a tuple key with a `Compact` part.
    /// polymesh-api-codegen 3.9.1 drops the wrapper from storage key types, so its query for such
    /// an entry would build the wrong key (polymesh-api#9).
    #[test]
    fn no_storage_entry_has_a_compact_key() {
        let metadata = metadata();
        let compact = |types: &PortableRegistry, id: u32| {
            matches!(
                types.resolve(id).map(|t| &t.type_def),
                Some(TypeDef::<PortableForm>::Compact(_))
            )
        };
        let mut found = Vec::new();
        for pallet in &metadata.pallets {
            for entry in pallet.storage.iter().flat_map(|s| &s.entries) {
                let StorageEntryType::Map { key, .. } = &entry.ty else {
                    continue;
                };
                let parts = match metadata.types.resolve(key.id).map(|t| &t.type_def) {
                    Some(TypeDef::Tuple(tuple)) => tuple.fields.iter().map(|f| f.id).collect(),
                    _ => vec![key.id],
                };
                if parts.into_iter().any(|id| compact(&metadata.types, id)) {
                    found.push(format!("{}.{}", pallet.name, entry.name));
                }
            }
        }
        assert_eq!(found, Vec::<String>::new());
    }
}
