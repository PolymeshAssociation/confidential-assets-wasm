use crate::{WasmError, WasmResult};
use codec::{Decode, Encode};
use polymesh_dart::{AssetId, AssetState as NativeAssetState};
use wasm_bindgen::prelude::*;

use crate::convert::{parse_asset_keys, parse_optional_bool, parse_u32};
use crate::core::codec::decode_exact;
use crate::keys::check_asset_keys;

/// `fromBytes` of `AssetState`: exactly one state, with every key checked by
/// [`check_asset_keys`].
fn decode_asset_state(bytes: &[u8]) -> WasmResult<NativeAssetState> {
    let state: NativeAssetState = decode_exact(bytes, "asset state")?;
    check_asset_keys(&state.keys, "asset state")?;
    Ok(state)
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
/// const assetState = new AssetState(assetId, assetKeys.unwrap());
///
/// // From keys (each in any form its key class takes, such as hex)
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
    /// * `assetId` - The unique identifier for this confidential asset (as a number).
    /// * `assetKeys` - An `AssetKeysLike`: the SCALE-encoded `AssetKeys` as a hex string, a
    ///   `Uint8Array`, an `ArrayBuffer` or a Polkadot.js `Codec` (the chain's `Keys` value, such
    ///   as `keys.unwrap()`), or an object `{ encKeys, mediators }` (or `enc_keys`, the chain's
    ///   name) where `encKeys` are the auditor and mediator encryption public keys
    ///   (`EncryptionPublicKeyLike`) and `mediators` the mediator account public keys
    ///   (`AccountPublicKeyLike`). A number array is not bytes: it is `InvalidInput`.
    /// * `frozen` - Whether the asset is frozen: `true` or `false`. `null` or `undefined` means
    ///   `false`. Pass a boolean, such as the chain's `assetFrozen(assetId).isSome`, not the
    ///   Codec itself.
    ///
    /// # Returns
    /// A new `AssetState` object.
    ///
    /// # Errors
    /// * `DecodeFailed` if the bytes don't decode, or any key isn't a point on the curve or is the
    ///   identity, and `TrailingBytes` if the bytes have data after the keys.
    /// * In the object form, a key that doesn't parse throws what it throws on its own (same
    ///   code), its message prefixed `Failed to decode asset keys from object: encKeys[0]: `; a
    ///   missing or duplicated field is `DecodeFailed` (``… missing field `mediators` ``), and a
    ///   field that isn't an array `InvalidInput`.
    /// * `InvalidInput` if `assetKeys` is none of these forms (a number, an array, `null`), its
    ///   hex isn't hex, or a getter, `Proxy` trap or `toU8a()` throws.
    /// * `InvalidInput` if `frozen` is not a boolean, `null` or `undefined` (`"false"`, `1` or a
    ///   Codec is not coerced).
    ///
    /// # Examples
    /// ```javascript
    /// // From Polkadot.js chain data (recommended)
    /// const assetKeys = await api.query.confidentialAssets.keys(assetId);
    /// const frozen = await api.query.confidentialAssets.assetFrozen(assetId);
    /// const assetState = new AssetState(assetId, assetKeys.unwrap(), frozen.isSome);
    ///
    /// // Use in settlement legs
    /// const leg = new LegBuilder(senderKeys, receiverKeys, assetState, amount);
    /// ```
    #[wasm_bindgen(constructor)]
    pub fn new(
        #[wasm_bindgen(js_name = assetId, unchecked_param_type = "number")] asset_id: JsValue,
        #[wasm_bindgen(js_name = assetKeys, unchecked_param_type = "AssetKeysLike")]
        asset_keys: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "boolean | null")] frozen: Option<JsValue>,
    ) -> Result<AssetState, JsValue> {
        let asset_id = parse_u32(&asset_id, "assetId")?;
        let keys = parse_asset_keys(&asset_keys)?;
        let frozen = parse_optional_bool(frozen, "frozen")?.unwrap_or(false);
        Ok(AssetState {
            inner: NativeAssetState {
                asset_id,
                frozen,
                keys,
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
    /// const pathAndRoot = await assetCurveTree.getLeafPathAndRoot(leafIndex, blockNumber);
    /// settlementBuilder.addAssetPath(assetId, pathAndRoot.path());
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

    /// Gets the number of distinct encryption keys the asset's legs are encrypted to: its
    /// auditors' and its mediators' encryption keys together (the chain's `enc_keys`, a set). The
    /// chain keeps no separate auditor list, so the number of auditors can't be read from the
    /// state; `mediatorCount()` counts the mediators' account keys.
    ///
    /// # Example
    /// ```javascript
    /// console.log('Encryption keys (auditors and mediators):', assetState.encryptionKeyCount());
    /// ```
    #[wasm_bindgen(js_name = encryptionKeyCount)]
    pub fn encryption_key_count(&self) -> usize {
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
