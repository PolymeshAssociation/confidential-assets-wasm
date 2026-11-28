use crate::{WasmError, WasmResult};
use codec::{Decode, Encode};
use polymesh_dart::{
    AccountPublicKey as NativeAccountPublicKey, AssetId, AssetKeys as NativeAssetKeys,
    AssetState as NativeAssetState, EncryptionPublicKey as NativeEncryptionPublicKey,
};
use wasm_bindgen::prelude::*;

use crate::convert::{array_buffer_bytes, is_array, uint8_array_bytes};
use crate::core::codec::{decode_exact, hex_decode, lower_hex_prefix};
use crate::keys::{check_account_public_key, check_encryption_public_key, hex_key_error_code};

/// Convert the chain's `AssetKeys` value to native `AssetKeys`. Accepts SCALE bytes as a hex string,
/// `Uint8Array`, `ArrayBuffer` or number array, or an object `{ encKeys, mediators }`.
fn convert_chain_asset_keys(keys: JsValue) -> WasmResult<NativeAssetKeys> {
    let bytes = if let Some(hex) = keys.as_string() {
        hex_decode(&hex)?
    } else if let Some(bytes) = uint8_array_bytes(&keys).or_else(|| array_buffer_bytes(&keys)) {
        bytes
    } else {
        // Not `dyn_ref::<js_sys::Array>()`: its `Array.isArray` throws for a revoked `Proxy`
        // through a non-`catch` import.
        match is_array(&keys) {
            Some(true) => byte_array(&keys)?,
            Some(false) => return convert_asset_keys_object(keys),
            None => return Err(WasmError::invalid_input("Asset keys could not be read")),
        }
    };
    if bytes.is_empty() {
        return Err(WasmError::invalid_input("Asset keys bytes are empty"));
    }
    let keys = decode_exact(&bytes, "asset keys from bytes")?;
    check_asset_keys(&keys, "asset keys from bytes")?;
    Ok(keys)
}

/// Checks every key of `keys` as the key classes do: each auditor or mediator encryption key
/// (`enc_keys`) and each mediator account key (`mediators`) must be a point on the curve other
/// than the identity. An identity encryption key would reveal the leg's amount to anyone.
/// Otherwise `DecodeFailed` `Failed to decode {label}: {field}: …`.
pub(crate) fn check_asset_keys(keys: &NativeAssetKeys, label: &str) -> WasmResult<()> {
    for key in &keys.enc_keys {
        check_encryption_public_key(key, &format!("{}: enc_keys", label))?;
    }
    for key in &keys.mediators {
        check_account_public_key(key, &format!("{}: mediators", label))?;
    }
    Ok(())
}

/// `fromBytes` of `AssetState`: exactly one state, with every key checked by
/// [`check_asset_keys`].
fn decode_asset_state(bytes: &[u8]) -> WasmResult<NativeAssetState> {
    let state: NativeAssetState = decode_exact(bytes, "asset state")?;
    check_asset_keys(&state.keys, "asset state")?;
    Ok(state)
}

/// The bytes of a number array, each element an integer from 0 to 255. Anything else, such as
/// `"x"`, `256`, `1.5`, `null` or a hole, is `InvalidInput`: it is not coerced to a byte. Its
/// `length` and elements are read through `Reflect`, which catches a `Proxy` trap that throws.
fn byte_array(array: &JsValue) -> WasmResult<Vec<u8>> {
    let length = js_sys::Reflect::get(array, &JsValue::from_str("length"))
        .ok()
        .and_then(|n| n.as_f64())
        .filter(|n| n.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(n))
        .ok_or_else(|| WasmError::invalid_input("Asset keys byte array has no valid length"))?;
    (0..length as u32)
        .map(|i| {
            let element = js_sys::Reflect::get_u32(array, i).ok();
            element
                .and_then(|v| v.as_f64())
                .filter(|n| n.fract() == 0.0 && (0.0..=255.0).contains(n))
                .map(|n| n as u8)
                .ok_or_else(|| {
                    WasmError::invalid_input(format!(
                        "Asset keys byte array element {} must be an integer from 0 to 255",
                        i
                    ))
                })
        })
        .collect()
}

/// The `{ enc_keys | encKeys, mediators }` hex-string shape of `AssetKeys`, read as strings so that
/// each key's prefix can be normalised: polymesh-dart's serde visitor strips only a lowercase `0x`.
#[derive(serde::Deserialize)]
struct AssetKeysObject {
    #[serde(alias = "encKeys")]
    enc_keys: Vec<String>,
    mediators: Vec<String>,
}

/// Converts `{ enc_keys | encKeys, mediators }` with hex-string keys (`0x`, `0X` or no prefix).
/// A wrong shape is `DecodeFailed`; a key that isn't hex is `InvalidInput`, and hex that isn't a
/// key, a point off the curve or the identity is `DecodeFailed`, as in the `AccountPublicKey` and
/// `EncryptionPublicKey` constructors.
fn convert_asset_keys_object(keys: JsValue) -> WasmResult<NativeAssetKeys> {
    let object: AssetKeysObject = serde_wasm_bindgen::from_value(keys).map_err(|e| {
        WasmError::decode_failed(format!("Failed to decode asset keys from object: {}", e))
    })?;
    let key_error = |s: &str, e: polymesh_dart::Error| {
        WasmError::new(
            hex_key_error_code(s),
            format!("Failed to decode asset keys from object: {}", e),
        )
    };
    let enc_keys = object
        .enc_keys
        .iter()
        .map(|s| {
            NativeEncryptionPublicKey::from_str(&lower_hex_prefix(s)).map_err(|e| key_error(s, e))
        })
        .collect::<WasmResult<_>>()?;
    let mediators = object
        .mediators
        .iter()
        .map(|s| {
            NativeAccountPublicKey::from_str(&lower_hex_prefix(s)).map_err(|e| key_error(s, e))
        })
        .collect::<WasmResult<_>>()?;
    let keys = NativeAssetKeys {
        enc_keys,
        mediators,
    };
    check_asset_keys(&keys, "asset keys from object")?;
    Ok(keys)
}

/// Represents the confidential asset state stored in the asset curve tree.
///
/// This type contains the asset's unique identifier and the encryption public keys
/// of all mediators and auditors associated with the asset. This information is needed
/// to encrypt settlement legs so that mediators and auditors can decrypt and verify
/// confidential transactions.
///
/// # Examples
/// ```javascript
/// // From Polkadot.js chain data (recommended)
/// const assetKeys = await api.query.confidentialAssets.keys(assetId);
/// const assetState = new AssetState(assetId, assetKeys.unwrap().toU8a());
///
/// // From hex keys
/// const assetState = new AssetState(assetId, {
///     encKeys: ["0x5678...", "0xabcd..."], // auditor and mediator encryption public keys
///     mediators: ["0x1234..."],            // mediator account public keys
/// });
///
/// // Use in settlement legs
/// const leg = new LegBuilder(senderKeys, receiverKeys, assetState, amount);
/// ```
#[wasm_bindgen]
#[derive(Clone, Debug, Encode, Decode)]
pub struct AssetState {
    pub(crate) inner: NativeAssetState,
}

wasm_codec!(AssetState, inner: NativeAssetState, decode = decode_asset_state);

#[wasm_bindgen]
impl AssetState {
    /// Creates a new asset state from the chain's `confidentialAssets.keys(assetId)` and
    /// `confidentialAssets.assetFrozen(assetId)` values.
    ///
    /// # Arguments
    /// * `asset_id` - The unique identifier for this confidential asset (as a number).
    /// * `asset_keys` - Either the SCALE-encoded `AssetKeys` as a `Uint8Array` or hex string, or an object
    ///   `{ encKeys, mediators }` where `encKeys` are the auditor and mediator encryption public keys
    ///   and `mediators` are the mediator account public keys, each as a hex string.
    /// * `frozen` - Whether the asset is frozen. Defaults to `false`.
    ///
    /// # Returns
    /// A new `AssetState` object.
    ///
    /// # Errors
    /// * Throws an error if any key cannot be decoded or is invalid, or the bytes have trailing data.
    ///
    /// # Examples
    /// ```javascript
    /// // From Polkadot.js chain data (recommended)
    /// const assetKeys = await api.query.confidentialAssets.keys(assetId);
    /// const frozen = await api.query.confidentialAssets.assetFrozen(assetId);
    /// const assetState = new AssetState(assetId, assetKeys.unwrap().toU8a(), frozen.isSome);
    ///
    /// // Use in settlement legs
    /// const leg = new LegBuilder(senderKeys, receiverKeys, assetState, amount);
    /// ```
    #[wasm_bindgen(constructor)]
    pub fn new(
        asset_id: AssetId,
        asset_keys: JsValue,
        frozen: Option<bool>,
    ) -> Result<AssetState, JsValue> {
        Ok(AssetState {
            inner: NativeAssetState {
                asset_id,
                frozen: frozen.unwrap_or(false),
                keys: convert_chain_asset_keys(asset_keys)?,
            },
        })
    }

    /// Gets the unique asset identifier.
    ///
    /// # Returns
    /// The asset ID as a number.
    ///
    /// # Example
    /// ```javascript
    /// const assetId = assetState.assetId();
    /// console.log('Asset ID:', assetId);
    /// ```
    #[wasm_bindgen(js_name = assetId)]
    pub fn asset_id(&self) -> AssetId {
        self.inner.asset_id
    }

    /// Gets the leaf index of this asset in the asset curve tree.
    ///
    /// The leaf index is used to retrieve the asset's curve tree path for settlement proofs.
    /// Currently this is the same as the asset ID, but may change in future versions.
    ///
    /// # Returns
    /// The leaf index as a `bigint` (u64).
    ///
    /// # Example
    /// ```javascript
    /// const leafIndex = assetState.leafIndex();
    /// const path = await assetCurveTree.getLeafPath(leafIndex);
    /// settlementBuilder.addAssetPath(assetId, path);
    /// ```
    #[wasm_bindgen(js_name = leafIndex)]
    pub fn leaf_index(&self) -> u64 {
        self.inner.asset_id as _
    }

    /// Gets the number of mediators associated with this asset.
    ///
    /// # Returns
    /// The count of mediators as a number.
    ///
    /// # Example
    /// ```javascript
    /// console.log('Mediators:', assetState.mediatorCount());
    /// ```
    #[wasm_bindgen(js_name = mediatorCount)]
    pub fn mediator_count(&self) -> usize {
        self.inner.keys.mediators.len()
    }

    /// Returns `true` if the asset is frozen. The chain rejects new settlements for a frozen asset.
    ///
    /// # Example
    /// ```javascript
    /// const assetState = await client.getAssetState(assetId);
    /// if (assetState.isFrozen()) {
    ///     console.log('Asset is frozen');
    /// }
    /// ```
    #[wasm_bindgen(js_name = isFrozen)]
    pub fn is_frozen(&self) -> bool {
        self.inner.frozen
    }

    /// Gets the number of auditors associated with this asset.
    ///
    /// # Returns
    /// The count of auditors as a number.
    ///
    /// # Example
    /// ```javascript
    /// console.log('Auditors:', assetState.auditorCount());
    /// ```
    #[wasm_bindgen(js_name = auditorCount)]
    pub fn auditor_count(&self) -> usize {
        self.inner.keys.enc_keys.len()
    }

    /// Exports the asset state as a JSON string for debugging purposes.
    ///
    /// # Returns
    /// A JSON string representation of the asset state.
    ///
    /// # Errors
    /// * Throws an error if serialization to JSON fails.
    ///
    /// # Example
    /// ```javascript
    /// console.log('Asset State:', assetState.toJson());
    /// ```
    #[wasm_bindgen(js_name = toJson)]
    pub fn to_json(&self) -> Result<String, JsValue> {
        serde_json::to_string(&self.inner)
            .map_err(|e| WasmError::internal(format!("Failed to serialize to JSON: {}", e)))
            .map_err(JsValue::from)
    }
}
