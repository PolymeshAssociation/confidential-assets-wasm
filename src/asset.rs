use crate::{WasmError, WasmResult};
use codec::{Decode, Encode};
use polymesh_dart::{
    AccountPublicKey as NativeAccountPublicKey, AssetId, AssetState as NativeAssetState, MediatorId,
};
use std::collections::BTreeSet;
use wasm_bindgen::prelude::*;

use crate::convert::{
    name_field, parse_account_public_key, parse_asset_keys, parse_optional_bool, parse_u32,
};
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
/// This type contains the Asset ID, the encryption public keys of the asset's auditors and
/// mediators, the mediators' account public keys, and whether the asset is frozen. Settlement legs
/// are encrypted to these keys, so that the mediators and auditors can decrypt them.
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
    /// * `assetId` - The Asset ID, an integer `number` from 0 to 2^32 - 1.
    /// * `assetKeys` - An `AssetKeysLike`: the SCALE-encoded `AssetKeys` as a hex string, a
    ///   `Uint8Array`, an `ArrayBuffer` or a Polkadot.js `Codec` (the chain's `Keys` value, such
    ///   as `keys.unwrap()`), or a plain object `{ encKeys, mediators }` (or `enc_keys`, the
    ///   chain's name) where `encKeys` are the auditor and mediator encryption public keys
    ///   (`EncryptionPublicKeyLike`) and `mediators` the mediator account public keys
    ///   (`AccountPublicKeyLike`). A number array is not bytes: it is `InvalidInput`.
    /// * `frozen` - Whether the asset is frozen: `true` or `false`. `null` or `undefined` means
    ///   `false`. Pass a boolean, such as the chain's `assetFrozen(assetId).isSome`, not the
    ///   Codec itself.
    ///
    /// # Errors
    /// * `InvalidInput` if `assetId` isn't an integer `number` from 0 to 2^32 - 1.
    /// * `DecodeFailed` if the bytes don't decode, or any key isn't a point on the curve or is the
    ///   identity, and `TrailingBytes` if the bytes have data after the keys.
    /// * In the object form, a key that doesn't parse throws what it throws on its own (same
    ///   code), its message prefixed `Invalid encKeys[0]: `; a field that is missing or isn't an
    ///   array, or both `encKeys` and `enc_keys`, is `InvalidInput`.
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

    /// The Asset ID.
    #[wasm_bindgen(js_name = assetId)]
    pub fn asset_id(&self) -> AssetId {
        self.inner.asset_id
    }

    /// Gets the leaf index of this asset in the asset curve tree.
    ///
    /// It is the Asset ID, as a `bigint`: the chain inserts each asset at the leaf of its ID. Pass
    /// it to `AssetCurveTree.getLeafPathAndRoot` for a settlement's asset path.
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

    /// The number of the asset's mediators (their account public keys).
    ///
    /// # Example
    /// ```javascript
    /// console.log('Mediators:', assetState.mediatorCount());
    /// ```
    #[wasm_bindgen(js_name = mediatorCount)]
    pub fn mediator_count(&self) -> usize {
        self.inner.keys.mediators.len()
    }

    /// Returns the position of the mediator account key `affirmationKey` among the asset's
    /// mediators, or `undefined` if it isn't one of them.
    ///
    /// The mediators are a set, in the chain's order, so this is the index the chain checks a
    /// mediator affirmation against on a leg of this asset whose asset ID is revealed, while
    /// the asset's mediators are these. An instant settlement's legs take the asset's mediators
    /// when it executes: pass this index of the asset's current state to
    /// `AccountKeys.revealedAssetMediatorAffirmationProof`. A settlement on chain keeps the
    /// mediators it was created with: use the client build's `getLegMediatorIndex` for it.
    ///
    /// # Arguments
    /// * `affirmationKey` - The mediator's account public key, as an `AccountPublicKeyLike`.
    ///
    /// # Errors
    /// * `InvalidInput` if `affirmationKey` is not an account public key form, the message
    ///   prefixed `Invalid affirmationKey: `, or if its position is over 255, the largest
    ///   mediator index.
    /// * `DecodeFailed` if `affirmationKey` is not a valid key.
    ///
    /// # Example
    /// ```javascript
    /// const assetState = await client.getAssetState(assetId);
    /// const mediatorIndex = assetState.mediatorIndex(mediatorKeys.publicKeys().accountPublicKey());
    /// ```
    #[wasm_bindgen(js_name = mediatorIndex)]
    pub fn mediator_index(
        &self,
        #[wasm_bindgen(js_name = affirmationKey, unchecked_param_type = "AccountPublicKeyLike")]
        affirmation_key: JsValue,
    ) -> Result<Option<u8>, JsValue> {
        let affirmation_key = parse_account_public_key(&affirmation_key)
            .map_err(|e| name_field("affirmationKey", e))?;
        Ok(mediator_position(
            &self.inner.keys.mediators,
            &affirmation_key,
        )?)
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

    /// The asset state as a JSON string, for debugging.
    ///
    /// # Errors
    /// * `Internal` if serialization fails, which indicates a bug.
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

/// The position of `key` in `mediators`, a mediator set in the chain's order, as a leg's mediator
/// index: `None` if it isn't in the set, and `InvalidInput` if its position is over 255.
pub(crate) fn mediator_position(
    mediators: &BTreeSet<NativeAccountPublicKey>,
    key: &NativeAccountPublicKey,
) -> WasmResult<Option<MediatorId>> {
    mediators
        .iter()
        .position(|m| m == key)
        .map(|index| {
            MediatorId::try_from(index).map_err(|_| {
                WasmError::invalid_input(format!(
                    "The mediator's position {} is over 255, the largest mediator index",
                    index
                ))
            })
        })
        .transpose()
}
