//! Derives V14 chain metadata from newer (V16) metadata, for polymesh-api's codegen.
//!
//! polymesh-api-codegen 3.8/3.9 reads only V14 metadata. A Polymesh v8.2.1 node serves V14 from
//! `state_getMetadata`, but the metadata saved for v8.2.1 is the V16 that polkadot.js fetches
//! (`api.runtimeMetadata.toHex()`). V16 holds everything V14 does: the same type registry, and
//! per pallet the same storage, calls, events, constants and errors. This tool drops what V14
//! has no place for (docs and deprecation info, associated types, view functions, runtime APIs,
//! outer enums, custom metadata) and finds the two type ids V14 names but V16 doesn't: the
//! runtime and the unchecked extrinsic. The output is deterministic.
//!
//! Usage (from the repository root):
//!
//! ```text
//! cargo run --manifest-path scripts/metadata-v14/Cargo.toml -- extract <rpc.json> <out.scale>
//! cargo run --manifest-path scripts/metadata-v14/Cargo.toml -- convert <in.scale> <out.v14.scale>
//! cargo run --manifest-path scripts/metadata-v14/Cargo.toml -- check <in.scale> <v14.scale>
//! ```
//!
//! `extract` writes the bytes of a saved `state_getMetadata`-style JSON response (`{"result":
//! "0x6d657461..."}`). `check` fails unless `<in.scale>` is the baseline runtime
//! ([`EXPECTED_SPEC_NAME`] at [`EXPECTED_SPEC_VERSION`], from its `System.Version`) and
//! `<v14.scale>` is exactly what `convert` would write. Every command prints the input's
//! `System.Version`.

use std::process::ExitCode;

use codec::{Decode, Encode};
use frame_metadata::{v14, v16, RuntimeMetadata, RuntimeMetadataPrefixed};
use scale_info::{form::PortableForm, PortableRegistry};

type Result<T> = std::result::Result<T, String>;

/// The `spec_name` of the runtime the client is built for: Polymesh v8.2.1's develop runtime.
const EXPECTED_SPEC_NAME: &str = "polymesh_dev";
/// The `spec_version` of Polymesh v8.2.1 (`8_002_010`).
const EXPECTED_SPEC_VERSION: u32 = 8_002_010;

/// The storage entries whose value or key is a `Compact` integer, as `Pallet.Entry`.
///
/// polymesh-api's codegen (3.8 and 3.9) drops the `Compact` wrapper from storage value and key
/// types, so its generated query for such an entry decodes (or hashes) a plain integer, which is
/// wrong. The client reads each entry listed here without the generated query (see
/// `SettlementLegCountValue` in `src/client.rs`). Conversion fails if the metadata has any other.
const KNOWN_COMPACT_STORAGE: &[&str] = &["ConfidentialAssets.SettlementLegCount"];

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args.as_slice() {
        ["extract", json, out] => extract(json, out),
        ["convert", input, out] => convert_file(input).and_then(|v14| write(out, &v14)),
        ["check", input, expected] => check(input, expected),
        _ => Err(
            "usage: metadata-v14 (extract <rpc.json> <out.scale> | convert <in.scale> \
                  <out.v14.scale> | check <in.scale> <v14.scale>)"
                .into(),
        ),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn read(path: &str) -> Result<Vec<u8>> {
    std::fs::read(path).map_err(|e| format!("{path}: {e}"))
}

fn write(path: &str, bytes: &[u8]) -> Result<()> {
    std::fs::write(path, bytes).map_err(|e| format!("{path}: {e}"))?;
    println!("wrote {path} ({} bytes)", bytes.len());
    Ok(())
}

fn extract(json: &str, out: &str) -> Result<()> {
    let value: serde_json::Value =
        serde_json::from_slice(&read(json)?).map_err(|e| format!("{json}: {e}"))?;
    let hex_str = value
        .get("result")
        .and_then(|r| r.as_str())
        .ok_or_else(|| format!("{json}: no string `result` field"))?;
    let hex_str = hex_str
        .strip_prefix("0x")
        .ok_or_else(|| format!("{json}: `result` has no 0x prefix"))?;
    let bytes = hex::decode(hex_str).map_err(|e| format!("{json}: {e}"))?;
    decode(&bytes)?;
    write(out, &bytes)
}

fn check(input: &str, expected: &str) -> Result<()> {
    let (spec_name, spec_version) = version(&v16_of(input)?)?;
    check_version(&spec_name, spec_version).map_err(|e| format!("{input}: {e}"))?;
    let derived = convert_file(input)?;
    if read(expected)? != derived {
        return Err(format!(
            "{expected} is not the V14 metadata derived from {input}; regenerate it with \
             `convert {input} {expected}`"
        ));
    }
    println!("{expected} matches {input}");
    Ok(())
}

fn decode(bytes: &[u8]) -> Result<RuntimeMetadata> {
    let mut input = bytes;
    let prefixed =
        RuntimeMetadataPrefixed::decode(&mut input).map_err(|e| format!("metadata: {e}"))?;
    if !input.is_empty() {
        return Err(format!("metadata: {} trailing bytes", input.len()));
    }
    if prefixed.0 != frame_metadata::META_RESERVED {
        return Err("metadata: no `meta` magic".into());
    }
    Ok(prefixed.1)
}

/// Fails unless the runtime is the baseline: [`EXPECTED_SPEC_NAME`] at [`EXPECTED_SPEC_VERSION`].
fn check_version(spec_name: &str, spec_version: u32) -> Result<()> {
    if spec_name != EXPECTED_SPEC_NAME || spec_version != EXPECTED_SPEC_VERSION {
        return Err(format!(
            "metadata is spec_name {spec_name}, spec_version {spec_version}; the baseline is \
             spec_name {EXPECTED_SPEC_NAME}, spec_version {EXPECTED_SPEC_VERSION}"
        ));
    }
    Ok(())
}

fn v16_of(input: &str) -> Result<v16::RuntimeMetadataV16> {
    match decode(&read(input)?)? {
        RuntimeMetadata::V16(m) => Ok(m),
        other => Err(format!(
            "{input}: expected V16 metadata, got V{}",
            other.version()
        )),
    }
}

fn convert_file(input: &str) -> Result<Vec<u8>> {
    let metadata = v16_of(input)?;
    print_version(&metadata)?;
    let v14 = to_v14(metadata)?;
    Ok(RuntimeMetadataPrefixed::from(v14).encode())
}

/// The `spec_name` and `spec_version` of the `System.Version` constant.
fn version(m: &v16::RuntimeMetadataV16) -> Result<(String, u32)> {
    let (spec_name, _, _, spec_version, _, _, _) = runtime_version(m)?;
    Ok((spec_name, spec_version))
}

type RuntimeVersion = (String, String, u32, u32, u32, Vec<([u8; 8], u32)>, u32);

/// The `System.Version` constant (`sp_version::RuntimeVersion`).
fn runtime_version(m: &v16::RuntimeMetadataV16) -> Result<RuntimeVersion> {
    let value = m
        .pallets
        .iter()
        .find(|p| p.name == "System")
        .and_then(|p| p.constants.iter().find(|c| c.name == "Version"))
        .map(|c| c.value.clone())
        .ok_or("metadata has no System.Version constant")?;
    RuntimeVersion::decode(&mut value.as_slice()).map_err(|e| format!("System.Version: {e}"))
}

/// Prints the `System.Version` constant.
fn print_version(m: &v16::RuntimeMetadataV16) -> Result<()> {
    let (spec_name, impl_name, _, spec_version, impl_version, _, transaction_version) =
        runtime_version(m)?;
    println!(
        "System.Version: spec_name {spec_name}, impl_name {impl_name}, spec_version \
         {spec_version}, impl_version {impl_version}, transaction_version {transaction_version}"
    );
    Ok(())
}

fn path_of(types: &PortableRegistry, id: u32) -> Vec<String> {
    types
        .resolve(id)
        .map(|t| t.path.segments.clone())
        .unwrap_or_default()
}

/// The one type whose path is `path` and whose type parameters, in order, are `params`.
fn find_type(types: &PortableRegistry, path: &[String], params: &[Option<u32>]) -> Result<u32> {
    let found: Vec<u32> = types
        .types
        .iter()
        .filter(|t| t.ty.path.segments == path)
        .filter(|t| {
            params.is_empty()
                || t.ty
                    .type_params
                    .iter()
                    .map(|p| p.ty.map(|ty| ty.id))
                    .take(params.len())
                    .eq(params.iter().copied())
        })
        .map(|t| t.id)
        .collect();
    match found.as_slice() {
        [id] => Ok(*id),
        _ => Err(format!(
            "expected one type `{}`, found {}",
            path.join("::"),
            found.len()
        )),
    }
}

/// The storage entries whose value, or one of whose keys, is a `Compact` integer, as
/// `Pallet.Entry`, in metadata order.
fn compact_storage(m: &v16::RuntimeMetadataV16) -> Vec<String> {
    let is_compact = |id: u32| {
        matches!(
            m.types.resolve(id).map(|t| &t.type_def),
            Some(scale_info::TypeDef::Compact(_))
        )
    };
    let mut found = Vec::new();
    for p in &m.pallets {
        for e in p.storage.iter().flat_map(|s| &s.entries) {
            let compact = match &e.ty {
                v14::StorageEntryType::Plain(value) => is_compact(value.id),
                v14::StorageEntryType::Map {
                    hashers,
                    key,
                    value,
                } => {
                    // Several keys are one tuple type, one field per hasher.
                    let keys = match m.types.resolve(key.id).map(|t| &t.type_def) {
                        Some(scale_info::TypeDef::Tuple(t)) if hashers.len() > 1 => {
                            t.fields.iter().map(|f| f.id).collect()
                        }
                        _ => vec![key.id],
                    };
                    is_compact(value.id) || keys.into_iter().any(is_compact)
                }
            };
            if compact {
                found.push(format!("{}.{}", p.name, e.name));
            }
        }
    }
    found
}

/// Fails unless the compact storage entries are exactly [`KNOWN_COMPACT_STORAGE`].
fn check_compact_storage(found: &[String]) -> Result<()> {
    if found
        .iter()
        .map(String::as_str)
        .ne(KNOWN_COMPACT_STORAGE.iter().copied())
    {
        return Err(format!(
            "the storage entries with a Compact value or key are {found:?}, not \
             {KNOWN_COMPACT_STORAGE:?}. polymesh-api's codegen generates a wrong query for \
             them: read each one without it in the client (as src/client.rs reads \
             SettlementLegCount), then update KNOWN_COMPACT_STORAGE"
        ));
    }
    Ok(())
}

fn to_v14(m: v16::RuntimeMetadataV16) -> Result<v14::RuntimeMetadataV14> {
    check_compact_storage(&compact_storage(&m))?;
    let ext = &m.extrinsic;
    if !ext.versions.contains(&4) {
        return Err(format!(
            "extrinsic versions {:?} do not include 4",
            ext.versions
        ));
    }
    // V14 lists one set of signed extensions; V16 lists them per extension version. Version 0 is
    // the one extrinsic v4 uses.
    if ext
        .transaction_extensions_by_version
        .keys()
        .ne([0u8].iter())
    {
        return Err(format!(
            "expected only transaction extension version 0, found {:?}",
            ext.transaction_extensions_by_version
                .keys()
                .collect::<Vec<_>>()
        ));
    }
    let signed_extensions = ext
        .transaction_extensions_by_version
        .get(&0)
        .into_iter()
        .flatten()
        .map(|index| {
            let te = usize::try_from(index.0)
                .ok()
                .and_then(|i| ext.transaction_extensions.get(i))
                .ok_or_else(|| format!("transaction extension index {} out of range", index.0))?;
            Ok(v14::SignedExtensionMetadata {
                identifier: te.identifier.clone(),
                ty: te.ty,
                additional_signed: te.implicit,
            })
        })
        .collect::<Result<Vec<_>>>()?;

    // The runtime type lives next to `RuntimeCall` (for example
    // `polymesh_runtime_develop::runtime::Runtime`).
    let mut runtime_path = path_of(&m.types, ext.call_ty.id);
    match runtime_path.last_mut() {
        Some(last) if last == "RuntimeCall" => *last = "Runtime".into(),
        _ => {
            return Err(format!(
                "unexpected call type `{}`",
                runtime_path.join("::")
            ))
        }
    }
    let runtime_ty = find_type(&m.types, &runtime_path, &[])?;
    let extrinsic_path: Vec<String> = [
        "sp_runtime",
        "generic",
        "unchecked_extrinsic",
        "UncheckedExtrinsic",
    ]
    .map(String::from)
    .to_vec();
    let extrinsic_ty = find_type(
        &m.types,
        &extrinsic_path,
        &[
            Some(ext.address_ty.id),
            Some(ext.call_ty.id),
            Some(ext.signature_ty.id),
        ],
    )?;

    let pallets = m.pallets.into_iter().map(pallet).collect();
    Ok(v14::RuntimeMetadataV14 {
        types: m.types,
        pallets,
        extrinsic: v14::ExtrinsicMetadata {
            ty: extrinsic_ty.into(),
            version: 4,
            signed_extensions,
        },
        ty: runtime_ty.into(),
    })
}

fn pallet(p: v16::PalletMetadata<PortableForm>) -> v14::PalletMetadata<PortableForm> {
    v14::PalletMetadata {
        name: p.name,
        storage: p.storage.map(|s| v14::PalletStorageMetadata {
            prefix: s.prefix,
            entries: s
                .entries
                .into_iter()
                .map(|e| v14::StorageEntryMetadata {
                    name: e.name,
                    modifier: e.modifier,
                    ty: e.ty,
                    default: e.default,
                    docs: e.docs,
                })
                .collect(),
        }),
        calls: p.calls.map(|c| v14::PalletCallMetadata { ty: c.ty }),
        event: p.event.map(|e| v14::PalletEventMetadata { ty: e.ty }),
        constants: p
            .constants
            .into_iter()
            .map(|c| v14::PalletConstantMetadata {
                name: c.name,
                ty: c.ty,
                value: c.value,
                docs: c.docs,
            })
            .collect(),
        error: p.error.map(|e| v14::PalletErrorMetadata { ty: e.ty }),
        index: p.index,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn baseline_version_passes() {
        assert_eq!(check_version("polymesh_dev", 8_002_010), Ok(()));
    }

    #[test]
    fn baseline_compact_storage_is_known() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../metadata/polymesh-v8.2.1.scale"
        );
        let found = compact_storage(&v16_of(path).unwrap());
        assert_eq!(found, KNOWN_COMPACT_STORAGE);
        assert_eq!(check_compact_storage(&found), Ok(()));
    }

    #[test]
    fn unknown_compact_storage_fails() {
        let e = check_compact_storage(&[]).unwrap_err();
        assert!(e.contains("are []"), "{e}");
        let found = ["ConfidentialAssets.SettlementLegCount", "Other.Entry"].map(String::from);
        let e = check_compact_storage(&found).unwrap_err();
        assert!(e.contains("Other.Entry"), "{e}");
    }

    #[test]
    fn other_version_fails() {
        let e = check_version("polymesh_dev", 8_002_000).unwrap_err();
        assert!(e.contains("spec_version 8002000"), "{e}");
        assert!(e.contains("8002010"), "{e}");
        let e = check_version("polymesh_testnet", 8_002_010).unwrap_err();
        assert!(e.contains("spec_name polymesh_testnet"), "{e}");
    }
}
