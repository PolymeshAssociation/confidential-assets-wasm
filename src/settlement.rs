use crate::{WasmError, WasmResult};
use codec::Encode;
use polymesh_dart::{
    AssetId, Balance, DecryptedLeg as NativeDecryptedLeg,
    InstantSettlementProof as NativeInstantSettlementProof,
    InstantSettlementProofBuilder as NativeInstantSettlementProofBuilder,
    LegBuilder as NativeLegBuilder, LegConfig as NativeLegConfig,
    LegEncrypted as NativeLegEncrypted, LegRole as NativeLegRole, LegRoleKind as NativeLegRoleKind,
    SettlementBuilder as NativeSettlementBuilder, SettlementProof as NativeSettlementProof,
};
use wasm_bindgen::prelude::*;

use crate::convert::{
    describe, is_array, parse_account_public_key, parse_balance, parse_memo, parse_u32, parse_u8,
    settlement_ref_to_js, submitter_context,
};
use crate::core::codec::decode_exact_with;
use crate::{
    AccountKeys, AccountPublicKey, AccountPublicKeys, AssetLeafPath, AssetState, AssetTreeRoot,
    BalanceLike, BytesLike, EncryptionKeyPair, EncryptionPublicKey, TextOrBytes,
};

mod leg;
pub use leg::*;

/// Builds a confidential settlement transaction with multiple legs.
///
/// A settlement transfers confidential assets between accounts while maintaining privacy
/// through zero-knowledge proofs. This builder collects all the legs (individual transfers)
/// and asset paths needed to create the settlement proof.
///
/// # Example
/// ```javascript
/// // Create a settlement builder
/// const builder = new SettlementBuilder("Transfer memo", blockNumber, assetTreeRoot);
///
/// // Add asset paths (only once per asset)
/// builder.addAssetPath(assetId, assetPath);
///
/// // Add transfer legs
/// const leg = new LegBuilder(senderKeys, receiverKeys, assetState, 1000n);
/// builder.addLeg(leg);
///
/// // Build the proof
/// const proof = builder.build();
/// const result = await signer.createSettlement(proof);
/// ```
#[wasm_bindgen]
pub struct SettlementBuilder {
    pub(crate) inner: NativeSettlementBuilder,
}

#[wasm_bindgen]
impl SettlementBuilder {
    /// Creates a new settlement builder.
    ///
    /// # Arguments
    /// * `memo` - The memo/description for this settlement. Accepts:
    ///   - A string, stored as its UTF-8 bytes. A string is never hex-decoded: `"0x12"` is the four
    ///     bytes `30 78 31 32`.
    ///   - A `Uint8Array`, stored as is.
    /// * `block_number` - The block number at which the asset tree root was captured (as a number).
    /// * `root` - The asset tree root at the specified block number.
    ///
    /// # Returns
    /// A new `SettlementBuilder` instance.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if the memo isn't a string or a `Uint8Array`, or `blockNumber`
    ///   isn't an integer from 0 to 2^32 - 1.
    ///
    /// # Example
    /// ```javascript
    /// const blockNumber = await assetCurveTree.getLastBlockNumber();
    /// const root = await assetCurveTree.getRoot(blockNumber);
    /// const builder = new SettlementBuilder("My settlement", blockNumber, root);
    /// ```
    #[wasm_bindgen(constructor)]
    pub fn new(
        memo: TextOrBytes,
        #[wasm_bindgen(unchecked_param_type = "number")] block_number: JsValue,
        root: &AssetTreeRoot,
    ) -> Result<SettlementBuilder, JsValue> {
        let memo = parse_memo(&memo)?;
        let block_number = parse_u32(&block_number, "blockNumber")?;
        Ok(SettlementBuilder {
            inner: NativeSettlementBuilder::new_root(&memo, block_number, root.root.clone()),
        })
    }

    /// Adds a transfer leg to the settlement.
    ///
    /// Multiple legs can be added to create a multi-leg settlement where multiple
    /// transfers happen atomically.
    ///
    /// # Arguments
    /// * `leg` - A `LegBuilder` containing the transfer details.
    ///
    /// # Example
    /// ```javascript
    /// const leg = new LegBuilder(senderKeys, receiverKeys, assetState, 1000n);
    /// builder.addLeg(leg);
    /// ```
    #[wasm_bindgen(js_name = addLeg)]
    pub fn add_leg(&mut self, leg: &LegBuilder) {
        self.inner.add_leg(leg.to_native());
    }

    /// Adds the curve tree path for an asset in the asset curve tree.
    ///
    /// This path is required for each unique asset used in the settlement legs.
    /// If multiple legs use the same asset, only add the path once.
    ///
    /// # Arguments
    /// * `asset_id` - The numeric identifier of the asset.
    /// * `path` - The asset's curve tree path in the asset curve tree.
    ///
    /// # Errors
    /// * Throws `DecodeFailed` if the path cannot be decoded.
    /// * Throws `InvalidInput` if the path has already been added for this asset, or `assetId`
    ///   isn't an integer from 0 to 2^32 - 1.
    ///
    /// # Example
    /// ```javascript
    /// const assetPath = await assetCurveTree.getLeafPath(assetState.leafIndex());
    /// builder.addAssetPath(assetId, assetPath);
    /// ```
    #[wasm_bindgen(js_name = addAssetPath)]
    pub fn add_asset_path(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "number")] asset_id: JsValue,
        path: &AssetLeafPath,
    ) -> Result<(), JsValue> {
        let asset_id = parse_u32(&asset_id, "assetId")?;
        let path = path.path.decode().map_err(|e| {
            WasmError::decode_failed(format!("Failed to decode asset leaf path: {}", e))
        })?;
        self.inner.add_path(asset_id, path).map_err(|e| {
            WasmError::invalid_input(format!("Failed to add asset leaf path: {}", e))
        })?;

        Ok(())
    }

    /// Builds the final settlement proof from all added legs and paths.
    ///
    /// Generates the zero-knowledge proof that can be submitted to the blockchain to create the
    /// settlement. The builder is not consumed: after a failed build (for example a missing
    /// asset path) add what is missing and call `build` again. Each call encrypts the legs with
    /// fresh randomness, so two successful calls give two different proofs.
    ///
    /// # Arguments
    /// * `submitter` - Optional account ID of the signer that submits the proof inside an
    ///   `InstantSettlementProof`, as 32 bytes (hex string or `Uint8Array`, e.g.
    ///   `PolymeshSigner.accountIdBytes()`). Omit it for a standalone transaction.
    ///
    /// # Returns
    /// A `SettlementProof` ready to be submitted on-chain.
    ///
    /// # Errors
    /// * `ProofFailed` if proof generation fails (e.g., missing asset paths).
    ///
    /// # Example
    /// ```javascript
    /// const proof = builder.build();
    /// const result = await signer.createSettlement(proof);
    /// ```
    #[wasm_bindgen(js_name = build)]
    pub fn build(&self, submitter: Option<BytesLike>) -> Result<SettlementProof, JsValue> {
        let ctx = submitter_context(submitter.as_deref())?;
        let mut rng = rand::rngs::OsRng;
        let proof = self
            .inner
            .clone()
            .build_with_context(&ctx, &mut rng)
            .map_err(|e| {
                WasmError::proof_failed(format!("Failed to build settlement proof: {}", e))
            })?;
        Ok(SettlementProof { inner: proof })
    }
}

/// Holds the information needed for a single transfer leg in a settlement.
///
/// A leg represents a confidential transfer of a specific amount of an asset from one
/// account to another. The leg builder contains all the public information needed to
/// encrypt the leg details and generate the settlement proof.
///
/// # Example
/// ```javascript
/// // Create a leg to transfer 1000 units from sender to receiver
/// const leg = new LegBuilder(
///     senderPublicKeys,
///     receiverPublicKeys,
///     assetState,
///     1000n  // amount as BigInt
/// );
///
/// // Add to settlement
/// settlementBuilder.addLeg(leg);
/// ```
// `sender`, `receiver` and `asset` have hand-written accessors: wasm-bindgen's generated setter
// for an exported-class field takes the value by move, which frees the caller's object.
#[wasm_bindgen(inspectable)]
pub struct LegBuilder {
    #[wasm_bindgen(skip)]
    pub sender: AccountPublicKeys,
    #[wasm_bindgen(skip)]
    pub receiver: AccountPublicKeys,
    #[wasm_bindgen(skip)]
    pub asset: AssetState,
    pub amount: Balance,
}

impl LegBuilder {
    pub fn to_native(&self) -> NativeLegBuilder {
        NativeLegBuilder {
            sender: self.sender.to_native(),
            receiver: self.receiver.to_native(),
            asset: self.asset.inner.clone(),
            amount: self.amount,
            config: NativeLegConfig::default(),
            public_enc_keys: vec![],
        }
    }
}

#[wasm_bindgen]
impl LegBuilder {
    /// The sender's account public keys (a copy).
    #[wasm_bindgen(getter)]
    pub fn sender(&self) -> AccountPublicKeys {
        self.sender
    }

    /// Sets the sender's account public keys. The object is copied, not consumed: it stays
    /// usable.
    #[wasm_bindgen(setter)]
    pub fn set_sender(&mut self, sender: &AccountPublicKeys) {
        self.sender = *sender;
    }

    /// The receiver's account public keys (a copy).
    #[wasm_bindgen(getter)]
    pub fn receiver(&self) -> AccountPublicKeys {
        self.receiver
    }

    /// Sets the receiver's account public keys. The object is copied, not consumed: it stays
    /// usable.
    #[wasm_bindgen(setter)]
    pub fn set_receiver(&mut self, receiver: &AccountPublicKeys) {
        self.receiver = *receiver;
    }

    /// The asset state (a copy).
    #[wasm_bindgen(getter)]
    pub fn asset(&self) -> AssetState {
        self.asset.clone()
    }

    /// Sets the asset state. The object is copied, not consumed: it stays usable.
    #[wasm_bindgen(setter)]
    pub fn set_asset(&mut self, asset: &AssetState) {
        self.asset = asset.clone();
    }

    /// Creates a new transfer leg for a settlement.
    ///
    /// # Arguments
    /// * `sender` - The sender's account public keys (`AccountPublicKeys`).
    /// * `receiver` - The receiver's account public keys (`AccountPublicKeys`).
    /// * `asset` - The asset state containing mediator and auditor encryption keys (`AssetState`).
    /// * `amount` - The amount to transfer. Accepts:
    ///   - JavaScript number (e.g., `1000`)
    ///   - JavaScript BigInt (e.g., `1000n`)
    ///   - Decimal string (e.g., `"1000"`)
    ///   - Hex string with 0x prefix (e.g., `"0x3e8"`)
    ///
    /// # Returns
    /// A new `LegBuilder` instance.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if the amount isn't a valid `BalanceLike`.
    ///
    /// # On-chain Data
    /// All the required information can be queried from on-chain:
    /// - `confidentialAssets.accountEncryptionKey(accountPublicKey)` - Get encryption keys
    /// - `confidentialAssets.keys(assetId)` - Get asset auditor/mediator keys
    ///
    /// # Example
    /// ```javascript
    /// const leg = new LegBuilder(
    ///     issuerPublicKeys,
    ///     investorPublicKeys,
    ///     assetState,
    ///     250n  // Transfer 250 units
    /// );
    /// settlementBuilder.addLeg(leg);
    /// ```
    #[wasm_bindgen(constructor)]
    pub fn new(
        sender: &AccountPublicKeys,
        receiver: &AccountPublicKeys,
        asset: &AssetState,
        amount: BalanceLike,
    ) -> Result<LegBuilder, JsValue> {
        let amount = parse_balance(&amount)?;
        Ok(LegBuilder {
            sender: *sender,
            receiver: *receiver,
            asset: asset.clone(),
            amount,
        })
    }
}

/// A collection of encrypted settlement legs.
///
/// This type represents multiple encrypted transfer legs, typically retrieved from
/// a settlement on-chain or extracted from a settlement proof. Each leg can be
/// independently decrypted if you have the appropriate keys.
///
/// # Example
/// ```javascript
/// const encryptedLegs = await client.getSettlementLegs(settlementRef);
/// console.log('Settlement has', encryptedLegs.legCount(), 'legs');
///
/// // Try to decrypt all legs
/// const decryptedLegs = encryptedLegs.tryDecrypt(accountKeys);
/// for (let i = 0; i < decryptedLegs.legCount(); i++) {
///     const leg = decryptedLegs.getLeg(i);
///     if (leg) {
///         console.log(`Leg ${i}: ${leg.amount} units`);
///     }
/// }
/// ```
#[wasm_bindgen]
pub struct SettlementLegsEncrypted {
    pub(crate) inner: Vec<NativeLegEncrypted>,
}

wasm_codec!(SettlementLegsEncrypted, inner: Vec<NativeLegEncrypted>, "encrypted legs");

#[wasm_bindgen]
impl SettlementLegsEncrypted {
    /// Gets the number of encrypted legs.
    ///
    /// # Returns
    /// The count of legs as a number.
    ///
    /// # Example
    /// ```javascript
    /// console.log('Number of legs:', encryptedLegs.legCount());
    /// ```
    #[wasm_bindgen(js_name = legCount)]
    pub fn leg_count(&self) -> usize {
        self.inner.len()
    }

    /// Gets an encrypted leg by its index.
    ///
    /// # Arguments
    /// * `index` - The zero-based index of the leg to retrieve.
    ///
    /// # Returns
    /// * `Some(SettlementLegEncrypted)` if the index is valid.
    /// * `None` if the index is out of bounds.
    ///
    /// # Errors
    /// * Throws an `InvalidInput` error if `index` isn't a `number` that is an integer from 0 to
    ///   2^32 - 1. Nothing is coerced: `"0"` and `-1` are rejected.
    ///
    /// # Example
    /// ```javascript
    /// const leg = encryptedLegs.getLeg(0);
    /// if (leg) {
    ///     const decrypted = leg.tryDecrypt(accountKeys);
    /// }
    /// ```
    #[wasm_bindgen(js_name = getLeg)]
    pub fn get_leg(
        &self,
        #[wasm_bindgen(unchecked_param_type = "number")] index: JsValue,
    ) -> Result<Option<SettlementLegEncrypted>, JsValue> {
        let index = parse_u32(&index, "index")? as usize;
        Ok(self
            .inner
            .get(index)
            .map(|leg| SettlementLegEncrypted { inner: leg.clone() }))
    }

    /// Attempts to decrypt all legs using account keys.
    ///
    /// This method tries to decrypt each leg. Successfully decrypted legs (where you are
    /// the sender or receiver) will be `Some`, while legs you're not involved in will be `None`.
    ///
    /// # Arguments
    /// * `account_keys` - The account keys to use for decryption.
    ///
    /// # Returns
    /// A `SettlementLegs` object where each leg is either decrypted (`Some`) or not (`None`).
    ///
    /// # Errors
    /// * Throws a `DecryptFailed` error naming the first leg that is malformed or fails to
    ///   decrypt for your role.
    ///
    /// # Example
    /// ```javascript
    /// const decryptedLegs = encryptedLegs.tryDecrypt(accountKeys);
    /// for (let i = 0; i < decryptedLegs.legCount(); i++) {
    ///     const leg = decryptedLegs.getLeg(i);
    ///     if (leg) {
    ///         console.log(`Leg ${i}: Received ${leg.amount} units`);
    ///     }
    /// }
    /// ```
    #[wasm_bindgen(js_name = tryDecrypt)]
    pub fn try_decrypt(&self, account_keys: &AccountKeys) -> Result<SettlementLegs, JsValue> {
        let mut legs = Vec::with_capacity(self.inner.len());
        for (leg_index, leg_enc) in self.inner.iter().enumerate() {
            let leg = leg_enc
                .try_decrypt_partial(&account_keys.inner)
                .map_err(|e| {
                    WasmError::decrypt_failed(format!("Failed to decrypt leg {}: {}", leg_index, e))
                })?
                .map(|(leg, role)| SettlementLeg::from_native(leg, role));
            legs.push(leg);
        }
        Ok(SettlementLegs { legs })
    }

    /// Attempts to decrypt all legs as a mediator or auditor.
    ///
    /// Each leg is decrypted as `SettlementLegEncrypted.tryDecryptAsMediatorOrAuditor` decrypts
    /// it, with the same `options`. The bounds apply to every leg, whatever its asset: for legs
    /// of several assets, pass bounds that hold for all of them (such as the largest total
    /// supply among those assets), leave `maxAmount` out, or decrypt per leg with `getLeg`.
    ///
    /// # Arguments
    /// * `keys` - The encryption key pair of the mediator or auditor.
    /// * `options` - Optional `DecryptOptions`: `{ affirmationKey?, maxAssetId?, maxAmount? }`, as
    ///   for `SettlementLegEncrypted.tryDecryptAsMediatorOrAuditor`.
    ///
    /// # Returns
    /// A `SettlementLegs` holding each decrypted leg, and `undefined` for each leg `keys` can't
    /// decrypt (not a party).
    ///
    /// # Errors
    /// The errors of `SettlementLegEncrypted.tryDecryptAsMediatorOrAuditor`. An error on any leg,
    /// such as `AmountMismatch` for a leg over `maxAmount`, throws for the whole call, with that
    /// leg's code and the message prefixed `Leg {index}: `. Errors are never turned into
    /// `undefined`. To keep the other legs when one fails, decrypt them one by one with
    /// `getLeg(index).tryDecryptAsMediatorOrAuditor(keys, options)`.
    ///
    /// # Example
    /// ```javascript
    /// const decryptedLegs = encryptedLegs.tryDecryptAsMediatorOrAuditor(
    ///     accountKeys.encryptionKeyPair(),
    ///     // `maxAmount` bounds every leg: the largest total supply among the legs' assets.
    ///     { affirmationKey: accountKeys.publicKeys().accountPublicKey(), maxAmount: largestSupply });
    /// for (let i = 0; i < decryptedLegs.legCount(); i++) {
    ///     const leg = decryptedLegs.getLeg(i);
    ///     if (leg?.role === 'Mediator') console.log(`Leg ${i}: mediator ${leg.roleIndex}`);
    /// }
    /// ```
    #[wasm_bindgen(js_name = tryDecryptAsMediatorOrAuditor)]
    pub fn try_decrypt_as_mediator_or_auditor(
        &self,
        keys: &EncryptionKeyPair,
        #[wasm_bindgen(unchecked_optional_param_type = "DecryptOptions | null")] options: Option<
            JsValue,
        >,
    ) -> Result<SettlementLegs, JsValue> {
        let options = DecryptOptions::parse(options)?;
        let mut legs = Vec::with_capacity(self.inner.len());
        for (index, leg_enc) in self.inner.iter().enumerate() {
            let leg = options
                .decrypt(leg_enc, keys)
                .map_err(|e| WasmError::new(e.code, format!("Leg {}: {}", index, e.message)))?;
            legs.push(leg);
        }

        Ok(SettlementLegs { legs })
    }
}

/// A collection of decrypted (or partially decrypted) settlement legs.
///
/// This type represents the result of attempting to decrypt multiple legs. Each leg
/// may be `Some` (successfully decrypted) or `None` (not decrypted, either because
/// you don't have the right keys or you're not involved in that leg).
///
/// # Example
/// ```javascript
/// const decryptedLegs = encryptedLegs.tryDecrypt(accountKeys);
/// for (let i = 0; i < decryptedLegs.legCount(); i++) {
///     const leg = decryptedLegs.getLeg(i);
///     if (leg) {
///         console.log(`Leg ${i}:`);
///         console.log('  Sender:', leg.sender.toJson());
///         console.log('  Receiver:', leg.receiver.toJson());
///         console.log('  Amount:', leg.amount);
///     } else {
///         console.log(`Leg ${i}: Could not decrypt (not involved)`);
///     }
/// }
/// ```
#[wasm_bindgen]
pub struct SettlementLegs {
    pub(crate) legs: Vec<Option<SettlementLeg>>,
}

#[wasm_bindgen]
impl SettlementLegs {
    /// Gets the total number of legs (both decrypted and not decrypted).
    ///
    /// # Returns
    /// The count of legs as a number.
    ///
    /// # Example
    /// ```javascript
    /// console.log('Total legs:', decryptedLegs.legCount());
    /// ```
    #[wasm_bindgen(js_name = legCount)]
    pub fn leg_count(&self) -> usize {
        self.legs.len()
    }

    /// Gets a decrypted leg by its index.
    ///
    /// # Arguments
    /// * `index` - The zero-based index of the leg to retrieve.
    ///
    /// # Returns
    /// * `Some(SettlementLeg)` if the index is valid and the leg was successfully decrypted.
    /// * `None` if the index is out of bounds or the leg could not be decrypted.
    ///
    /// # Errors
    /// * Throws an `InvalidInput` error if `index` isn't a `number` that is an integer from 0 to
    ///   2^32 - 1. Nothing is coerced: `"0"` and `-1` are rejected.
    ///
    /// # Example
    /// ```javascript
    /// const leg = decryptedLegs.getLeg(0);
    /// if (leg) {
    ///     console.log('Decrypted leg amount:', leg.amount);
    /// } else {
    ///     console.log('Leg not decrypted or index invalid');
    /// }
    /// ```
    #[wasm_bindgen(js_name = getLeg)]
    pub fn get_leg(
        &self,
        #[wasm_bindgen(unchecked_param_type = "number")] index: JsValue,
    ) -> Result<Option<SettlementLeg>, JsValue> {
        let index = parse_u32(&index, "index")? as usize;
        Ok(self.legs.get(index).cloned().flatten())
    }
}

/// Represents an encrypted settlement leg retrieved from the blockchain.
///
/// Settlement legs are encrypted so that only the sender, receiver, mediators,
/// and auditors can decrypt the transfer details. This type provides methods
/// to decrypt the leg if you have the appropriate keys.
///
/// # Example
/// ```javascript
/// // Retrieve encrypted legs from chain
/// const encryptedLegs = await client.getSettlementLegs(settlementRef);
/// const encryptedLeg = encryptedLegs.getLeg(0);
///
/// // Try to decrypt as account holder
/// const decrypted = encryptedLeg.tryDecrypt(accountKeys);
/// if (decrypted) {
///     console.log('Sender:', decrypted.sender);
///     console.log('Amount:', decrypted.amount);
/// }
/// ```
#[wasm_bindgen]
pub struct SettlementLegEncrypted {
    pub(crate) inner: NativeLegEncrypted,
}

wasm_codec!(
    SettlementLegEncrypted,
    inner: NativeLegEncrypted,
    decode = decode_leg_encrypted,
    doc = "This expects the SCALE encoding (compact length prefix + payload bytes): the format `toBytes()`/`toHex()` produce and the chain storage value's SCALE encoding. If your hex is the bare payload without the length prefix (e.g. from polkadot-js `Bytes.toHex()` or an indexer such as SubQuery), use `fromBareHex()` instead."
);

/// Decodes the SCALE encoding of an encrypted leg (compact length prefix + payload), as
/// `toBytes()`/`toHex()` produce it and as the chain stores it, for `fromBytes` and `fromHex`.
/// With the `decode_checks` feature the payload is validated too, so an invalid leg fails here
/// rather than silently returning `null` from a later `tryDecrypt()`. Hex of the bare payload
/// (polkadot-js `Bytes.toHex()`, an indexer) goes through `fromBareHex()` instead.
fn decode_leg_encrypted(bytes: &[u8]) -> WasmResult<NativeLegEncrypted> {
    let inner: NativeLegEncrypted = decode_exact_with(bytes, |_| {
        "Expected SCALE-encoded hex (compact length prefix + payload), as produced by \
         toHex(). If this hex is the bare payload (e.g. from polkadot-js Bytes.toHex() \
         or an indexer), use fromBareHex() instead."
            .to_string()
    })?;
    #[cfg(feature = "decode_checks")]
    {
        inner
            .decode()
            .map_err(|e| WasmError::decode_failed(format!("Invalid encrypted leg: {}", e)))?;
    }
    Ok(inner)
}

impl SettlementLegEncrypted {
    /// Decodes a leg from the hex of its bare payload, as `fromBareHex` does. For Rust callers.
    pub fn from_bare_hex(hex_str: &str) -> Result<SettlementLegEncrypted, JsValue> {
        let bytes = crate::core::codec::hex_decode(hex_str)?;
        // Bare payload bytes — wrap with the SCALE Vec<u8> compact-length prefix
        Self::from_bytes(&bytes.encode())
    }
}

#[wasm_bindgen]
impl SettlementLegEncrypted {
    /// Deserializes an encrypted leg from its bare (unprefixed) hexadecimal form.
    ///
    /// Expects the bare payload bytes without a SCALE length prefix — the format
    /// produced by polkadot-js `Bytes.toHex()` and stored by indexers (e.g.
    /// SubQuery). If your hex came from this class's `toHex()` (or is the full
    /// SCALE encoding with its length prefix), use `fromHex()` instead.
    ///
    /// The payload is validated, so an invalid leg fails here rather than
    /// silently returning `null` from a later `tryDecrypt()`.
    ///
    /// # Arguments
    /// * `hex_str` - A bare payload hex string (with or without "0x" prefix).
    ///
    /// # Returns
    /// The deserialized `SettlementLegEncrypted`.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if the hex string is invalid, and `DecodeFailed` (or
    ///   `TrailingBytes`) if the payload is not exactly one valid encrypted leg.
    ///
    /// # Example
    /// ```javascript
    /// // Hex as stored by an indexer (no SCALE length prefix)
    /// const encryptedLeg = SettlementLegEncrypted.fromBareHex(indexerRow.encryptedData);
    /// ```
    #[wasm_bindgen(js_name = fromBareHex)]
    pub fn from_bare_hex_js(
        #[wasm_bindgen(unchecked_param_type = "string")] hex_str: JsValue,
    ) -> Result<SettlementLegEncrypted, JsValue> {
        // Never through wasm-bindgen's `&str` glue (see `parse_string`).
        Self::from_bare_hex(&crate::convert::parse_string(&hex_str, "hex")?)
    }

    /// Attempts to decrypt the leg using account keys.
    ///
    /// This method tries to decrypt the leg if you are the sender or receiver of the transfer.
    ///
    /// # Arguments
    /// * `account_keys` - The account keys to use for decryption.
    ///
    /// # Returns
    /// * `Some(SettlementLeg)` if decryption succeeded (you are the sender or receiver).
    /// * `None` if you are not the sender or receiver of this leg.
    ///
    /// # Errors
    /// * Throws a `DecryptFailed` error if the leg is malformed or fails to decrypt for your role.
    ///
    /// # Example
    /// ```javascript
    /// const decrypted = encryptedLeg.tryDecrypt(accountKeys);
    /// if (decrypted) {
    ///     console.log('Sender:', decrypted.sender);
    ///     console.log('Receiver:', decrypted.receiver);
    ///     console.log('Amount:', decrypted.amount);
    /// } else {
    ///     console.log('Not involved in this leg');
    /// }
    /// ```
    #[wasm_bindgen(js_name = tryDecrypt)]
    pub fn try_decrypt(
        &self,
        account_keys: &AccountKeys,
    ) -> Result<Option<SettlementLeg>, JsValue> {
        let decrypted = self
            .inner
            .try_decrypt_partial(&account_keys.inner)
            .map_err(|e| WasmError::decrypt_failed(format!("Failed to decrypt leg: {}", e)))?;
        Ok(decrypted.map(|(leg, role)| SettlementLeg::from_native(leg, role)))
    }

    /// Attempts to decrypt the leg as a mediator or auditor.
    ///
    /// Mediators and auditors decrypt the legs of the assets they hold an encryption key of, to
    /// verify and approve transfers.
    ///
    /// # Arguments
    /// * `keys` - The encryption key pair of the mediator or auditor.
    /// * `options` - Optional `DecryptOptions` object. `null` or `undefined`, for the object or
    ///   any field, means the option is absent. Other properties are ignored.
    ///   - `affirmationKey` - The mediator's account (affirmation) public key, as an
    ///     `AccountPublicKeyLike` (any form `new AccountPublicKey()` accepts). With it a leg the
    ///     account mediates reports the `Mediator` role and the mediator's index; without it a
    ///     decrypted leg reports `Auditor`.
    ///   - `maxAssetId` - The largest asset ID to accept: a `number`, an integer from 0 to
    ///     2^32 - 1. It is a validity bound, not a speed-up: it checks the leg's asset ID, but
    ///     it does not shorten decryption of a leg `keys` can't decrypt, which is searched over
    ///     every asset ID to tell `AssetMismatch` from not a party.
    ///   - `maxAmount` - The largest amount to accept, as a `BalanceLike`. It bounds the amount
    ///     search, whose time grows with the bound: pass the asset's total supply.
    ///
    /// # Returns
    /// * The decrypted `SettlementLeg`.
    /// * `undefined` if `keys` can't decrypt the leg (not a party).
    ///
    /// # Errors
    /// * `InvalidInput` if `options` is not a plain object (such as the positional arguments of
    ///   v0.1), a property getter throws, `maxAssetId` is not an integer `number` from 0 to
    ///   2^32 - 1 (a string, a boolean or a `bigint` is not coerced), `maxAmount` is not a valid
    ///   balance, or `affirmationKey` is not an account public key form, such as an
    ///   `AccountPublicKeys` or an `EncryptionPublicKey`. The message names the option.
    /// * `DecodeFailed` if `affirmationKey` is not a valid key, or the leg is malformed.
    /// * `AssetMismatch` if `keys` decrypts the leg but its asset ID is over `maxAssetId`.
    /// * `AmountMismatch` if `keys` decrypts the leg but its amount is over `maxAmount`. One
    ///   exception: on a leg whose asset ID is public (built with a revealed asset ID; this
    ///   library never builds one), only the amount shows whether `keys` decrypts the leg, so a
    ///   leg over `maxAmount` returns `undefined`.
    /// * `DecryptFailed` if, without `maxAmount`, the amount of a leg `keys` decrypts is not a
    ///   leg amount, which a leg accepted by the chain can't cause.
    ///
    /// # Example
    /// ```javascript
    /// const decrypted = encryptedLeg.tryDecryptAsMediatorOrAuditor(accountKeys.encryptionKeyPair(), {
    ///     affirmationKey: accountKeys.publicKeys().accountPublicKey(),
    ///     maxAmount: totalSupply,
    /// });
    /// if (decrypted) {
    ///     console.log('Role:', decrypted.role, 'amount:', decrypted.amount);
    /// }
    /// ```
    #[wasm_bindgen(js_name = tryDecryptAsMediatorOrAuditor)]
    pub fn try_decrypt_as_mediator_or_auditor(
        &self,
        keys: &EncryptionKeyPair,
        #[wasm_bindgen(unchecked_optional_param_type = "DecryptOptions | null")] options: Option<
            JsValue,
        >,
    ) -> Result<Option<SettlementLeg>, JsValue> {
        let options = DecryptOptions::parse(options)?;
        Ok(options.decrypt(&self.inner, keys)?)
    }

    /// Returns the mediator index of `affirmation_key` in this leg, without decrypting the leg.
    ///
    /// Each mediator entry of the leg is checked with `encryption_key` for an encryption of
    /// `affirmation_key`. This works for any account, including a sender or receiver that also
    /// mediates the leg, for which `tryDecrypt` reports only the participant role.
    ///
    /// # Arguments
    /// * `encryption_key` - The encryption key pair of the account.
    /// * `affirmation_key` - The account public key of the account.
    ///
    /// # Returns
    /// The index the chain records the mediator's affirmation under
    /// (`legAffirmationStatus(settlementRef, legId, Mediator(index))`), or `undefined` when the
    /// account is not a mediator of the leg.
    ///
    /// # Errors
    /// * Throws `DecodeFailed` if the leg or `affirmation_key` cannot be decoded.
    ///
    /// # Example
    /// ```javascript
    /// const index = encryptedLeg.mediatorIndex(
    ///     accountKeys.encryptionKeyPair(), accountKeys.publicKeys().accountPublicKey());
    /// if (index !== undefined) {
    ///     const status = await api.query.confidentialAssets.legAffirmationStatus(
    ///         settlementRef, legId, { Mediator: index });
    /// }
    /// ```
    #[wasm_bindgen(js_name = mediatorIndex)]
    pub fn mediator_index(
        &self,
        encryption_key: &EncryptionKeyPair,
        affirmation_key: &AccountPublicKey,
    ) -> Result<Option<u8>, JsValue> {
        let mediator = self
            .inner
            .find_mediator(&encryption_key.inner, &affirmation_key.inner)
            .map_err(|e| WasmError::decode_failed(format!("Failed to find mediator: {}", e)))?;
        mediator
            .map(|(index, _)| {
                u8::try_from(index).map_err(|_| {
                    WasmError::internal(format!("Mediator index {} is out of range", index)).into()
                })
            })
            .transpose()
    }

    /// Returns whether `keys` are the sender or the receiver of this leg, without decrypting the
    /// leg's amount or asset ID.
    ///
    /// The check decrypts only the leg's sender and receiver keys with the account's encryption
    /// secret key, which costs the same whatever the amount. `tryDecrypt` also decrypts the
    /// amount, a discrete-log search that grows with the amount. A host scanning open legs
    /// (rebuilding settlement records during account state recovery) calls this first, and
    /// `tryDecrypt` only for the legs it is a party to.
    ///
    /// # Arguments
    /// * `keys` - The account keys to check.
    ///
    /// # Returns
    /// `"Sender"` or `"Receiver"`, the same strings as `SettlementLeg.role`, or `undefined` when
    /// the account is neither. A mediator or auditor of the leg is neither (see
    /// `mediatorIndex` and `tryDecryptAsMediatorOrAuditor`).
    ///
    /// If the account is also the leg's sender, for example in a self-transfer or as a mediator
    /// who is also the sender, it returns `"Sender"`: DART checks the sender first. On a
    /// self-transfer, don't conclude from `"Sender"` alone that no receiver action is owed.
    ///
    /// # Errors
    /// * `DecodeFailed` if the leg's payload is not a valid encrypted leg, unlike `tryDecrypt`,
    ///   which returns `undefined`. Catch errors per leg when scanning indexer legs, so one
    ///   malformed leg doesn't stop the scan.
    /// * `Internal` for any other failure, which valid account keys can't cause.
    ///
    /// # Example
    /// ```javascript
    /// const role = encryptedLeg.identifyRole(accountKeys);
    /// if (role !== undefined) {
    ///     const leg = encryptedLeg.tryDecrypt(accountKeys); // role === leg.role
    /// }
    /// ```
    #[wasm_bindgen(
        js_name = identifyRole,
        unchecked_return_type = "\"Sender\" | \"Receiver\" | undefined"
    )]
    pub fn identify_role(&self, keys: &AccountKeys) -> Result<JsValue, JsValue> {
        let role = crate::recovery::identify_role(&self.inner, &keys.inner)?;
        Ok(role.map_or(JsValue::UNDEFINED, JsValue::from_str))
    }
}

/// Represents a decrypted settlement leg with visible transfer details.
///
/// This type contains the plaintext information about a transfer after successful decryption.
/// The fields are readonly properties in JavaScript.
///
/// # Properties
/// * `role` - The caller's role in the leg: `Sender`, `Receiver`, `Mediator` or `Auditor`
/// * `roleIndex` - The caller's key index for a `Mediator` or `Auditor` role (number), otherwise
///   `undefined`
/// * `sender` - The sender's encryption public key (`EncryptionPublicKey`), or `undefined` when the
///   leg hides it from the receiver decrypting it
/// * `receiver` - The receiver's encryption public key (`EncryptionPublicKey`), or `undefined` when
///   the leg hides it from the sender decrypting it
/// * `assetId` - The asset identifier (number)
/// * `amount` - The transfer amount (`bigint`)
///
/// # Example
/// ```javascript
/// const leg = encryptedLeg.tryDecrypt(accountKeys);
/// if (leg) {
///     console.log('Decrypted leg details:');
///     console.log('Role:', leg.role);
///     console.log('Sender:', leg.sender?.toJson());
///     console.log('Receiver:', leg.receiver?.toJson());
///     console.log('Asset ID:', leg.assetId);
///     console.log('Amount:', leg.amount);
/// }
///
/// // As a mediator, `roleIndex` is the index the chain records the affirmation under.
/// const mediated = encryptedLeg.tryDecryptAsMediatorOrAuditor(encKeys, { affirmationKey: accountPublicKey });
/// if (mediated?.role === 'Mediator') {
///     const status = await api.query.confidentialAssets.legAffirmationStatus(
///         settlementRef, legId, { Mediator: mediated.roleIndex });
/// }
/// ```
// `getter_with_clone` only on the field that isn't `Copy`, as on `LegBuilder`.
#[wasm_bindgen(inspectable)]
#[derive(Clone, Debug)]
pub struct SettlementLeg {
    #[wasm_bindgen(readonly, getter_with_clone)]
    pub role: String,
    /// The caller's key index for this leg when `role` is `Mediator` or `Auditor`, otherwise
    /// `undefined`.
    ///
    /// For a mediator this is the index the chain records the mediator's affirmation under
    /// (`legAffirmationStatus(settlementRef, legId, Mediator(roleIndex))`), and the index
    /// `mediatorAffirmationProof` affirms with. It is the mediator's position in the leg's own
    /// mediator list, fixed when the settlement is created, so it does not change if the asset's
    /// mediators are updated later. For an auditor it is the index of the encryption key the
    /// leg was decrypted with.
    #[wasm_bindgen(readonly, js_name = "roleIndex")]
    pub role_index: Option<u8>,
    #[wasm_bindgen(readonly)]
    pub sender: Option<EncryptionPublicKey>,
    #[wasm_bindgen(readonly)]
    pub receiver: Option<EncryptionPublicKey>,
    #[wasm_bindgen(readonly, js_name = "assetId")]
    pub asset_id: AssetId,
    #[wasm_bindgen(readonly)]
    pub amount: Balance,
}

impl SettlementLeg {
    pub fn from_native(leg: NativeDecryptedLeg, role: NativeLegRole) -> SettlementLeg {
        SettlementLeg {
            role: match role.kind {
                NativeLegRoleKind::Sender => crate::recovery::ROLE_SENDER.to_string(),
                NativeLegRoleKind::Receiver => crate::recovery::ROLE_RECEIVER.to_string(),
                NativeLegRoleKind::Mediator => "Mediator".to_string(),
                NativeLegRoleKind::Auditor => "Auditor".to_string(),
            },
            role_index: role.index,
            sender: leg.sender.map(EncryptionPublicKey::from_native),
            receiver: leg.receiver.map(EncryptionPublicKey::from_native),
            asset_id: leg.asset_id,
            amount: leg.amount,
        }
    }
}

/// A zero-knowledge proof for creating a confidential settlement on-chain.
///
/// This proof demonstrates that a settlement is valid (senders have sufficient balances,
/// all transfers are properly encrypted) without revealing any confidential information.
/// The proof is generated by `SettlementBuilder.build()` and submitted via
/// `PolymeshSigner.createSettlement()`.
///
/// # Example
/// ```javascript
/// const proof = settlementBuilder.build();
/// const result = await signer.createSettlement(proof);
/// console.log('Settlement created:', result.settlementId());
/// ```
#[wasm_bindgen]
pub struct SettlementProof {
    pub(crate) inner: NativeSettlementProof,
}

wasm_codec!(SettlementProof, inner: NativeSettlementProof, "settlement proof");

#[wasm_bindgen]
impl SettlementProof {
    /// Gets the settlement memo/description.
    ///
    /// # Returns
    /// The memo's bytes, as a `Uint8Array`.
    ///
    /// # Example
    /// ```javascript
    /// const memo = proof.getMemo();
    /// console.log('Settlement memo:', memo);
    /// ```
    #[wasm_bindgen(js_name = getMemo)]
    pub fn get_memo(&self) -> Vec<u8> {
        self.inner.memo.to_vec()
    }

    /// Gets the settlement memo as text.
    ///
    /// # Returns
    /// The memo as a string if its bytes are valid UTF-8, or `undefined` otherwise.
    ///
    /// # Example
    /// ```javascript
    /// const memo = proof.getMemoText() ?? '(binary memo)';
    /// ```
    #[wasm_bindgen(js_name = getMemoText)]
    pub fn get_memo_text(&self) -> Option<String> {
        String::from_utf8(self.inner.memo.to_vec()).ok()
    }

    /// Gets the block number at which the asset tree root was captured.
    ///
    /// This is the block number used for the asset leaf paths in the proof.
    ///
    /// # Returns
    /// The block number as a number.
    ///
    /// # Example
    /// ```javascript
    /// const blockNumber = proof.getBlockNumber();
    /// console.log('Proof uses asset tree at block:', blockNumber);
    /// ```
    #[wasm_bindgen(js_name = getBlockNumber)]
    pub fn get_block_number(&self) -> u32 {
        self.inner.root_block
    }

    /// Gets the number of legs in this settlement.
    ///
    /// # Returns
    /// The count of transfer legs as a number.
    ///
    /// # Example
    /// ```javascript
    /// console.log('Settlement has', proof.getLegCount(), 'legs');
    /// ```
    #[wasm_bindgen(js_name = getLegCount)]
    pub fn get_leg_count(&self) -> usize {
        self.inner.legs.len()
    }

    /// Extracts the encrypted legs from the settlement proof.
    ///
    /// The encrypted legs contain the transfer details that can only be decrypted
    /// by the involved parties (sender, receiver, mediators, auditors).
    ///
    /// # Returns
    /// A `SettlementLegsEncrypted` object containing all encrypted legs.
    ///
    /// # Example
    /// ```javascript
    /// const encryptedLegs = proof.getEncryptedLegs();
    /// const decryptedLegs = encryptedLegs.tryDecrypt(accountKeys);
    /// ```
    #[wasm_bindgen(js_name = getEncryptedLegs)]
    pub fn get_encrypted_legs(&self) -> SettlementLegsEncrypted {
        let legs = self
            .inner
            .legs
            .iter()
            .map(|proof| proof.leg_enc().clone())
            .collect();

        SettlementLegsEncrypted { inner: legs }
    }

    /// Gets the settlement reference, as a "0x"-prefixed hex string.
    ///
    /// Instant affirmations are generated before the settlement is on-chain, so they take the
    /// reference from here.
    #[wasm_bindgen(js_name = settlementRef)]
    pub fn settlement_ref(&self) -> JsValue {
        settlement_ref_to_js(&self.inner.settlement_ref())
    }
}

/// Bundles a `SettlementProof` with every leg's sender, receiver and mediator affirmations into
/// an `InstantSettlementProof`, which creates and settles the settlement in one transaction.
///
/// Legs are added in order, each with its own leg ID, and every mediator of a leg must accept.
/// The chain verifies every proof in the bundle against the submitting signer's account, so the
/// settlement and every affirmation are generated with the same `submitter`.
///
/// # Example
/// ```javascript
/// const submitter = issuer.accountIdBytes();
/// const settlement = settlementBuilder.build(submitter);
/// const settlementRef = settlement.settlementRef();
/// const legs = settlement.getEncryptedLegs();
/// const sender = senderState.instantSenderAffirmProof(
///   senderKeys, senderPath, settlementRef, 0, legs.getLeg(0), assetId, amount, submitter);
/// const receiver = receiverState.instantReceiverAffirmProof(
///   receiverKeys, receiverPath, settlementRef, 0, legs.getLeg(0), assetId, amount, submitter);
///
/// const builder = new InstantSettlementProofBuilder(settlement);
/// builder.addLeg(sender, receiver);
/// builder.addMediatorAffirmation(0, mediatorKeys.mediatorAffirmationProof(
///   settlementRef, 0, legs.getLeg(0), true, assetId, amount, submitter));
/// const proof = builder.build();
/// await issuer.executeInstantSettlement(proof);
/// ```
#[wasm_bindgen]
pub struct InstantSettlementProofBuilder {
    inner: NativeInstantSettlementProofBuilder,
}

#[wasm_bindgen]
impl InstantSettlementProofBuilder {
    /// Starts a bundle for `settlement`.
    #[wasm_bindgen(constructor)]
    pub fn new(settlement: &SettlementProof) -> InstantSettlementProofBuilder {
        InstantSettlementProofBuilder {
            inner: NativeInstantSettlementProofBuilder::new(settlement.inner.clone()),
        }
    }

    /// Adds the sender and receiver affirmations of the next leg, whose leg ID is the number of
    /// legs added so far.
    ///
    /// # Errors
    /// * Throws an `InvalidInput` error if every leg of the settlement is already added, or if
    ///   either proof is for a different leg.
    #[wasm_bindgen(js_name = addLeg)]
    pub fn add_leg(
        &mut self,
        sender: &InstantSenderAffirmationProof,
        receiver: &InstantReceiverAffirmationProof,
    ) -> Result<(), JsValue> {
        self.inner
            .add_leg(sender.inner.clone(), receiver.inner.clone())
            .map_err(builder_error)?;
        Ok(())
    }

    /// Adds a mediator's affirmation to leg `leg_id`.
    ///
    /// # Errors
    /// * Throws an `InvalidInput` error if `leg_id` is not an integer from 0 to 255, if leg
    ///   `leg_id` is not added yet, if the proof is for a
    ///   different leg or rejects the leg, or if the leg already has an affirmation from the same
    ///   mediator.
    #[wasm_bindgen(js_name = addMediatorAffirmation)]
    pub fn add_mediator_affirmation(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "number")] leg_id: JsValue,
        proof: &MediatorAffirmationProof,
    ) -> Result<(), JsValue> {
        let leg_id = parse_u8(&leg_id, "legId")?;
        self.inner
            .add_mediator_affirmation(leg_id, proof.inner.clone())
            .map_err(builder_error)?;
        Ok(())
    }

    /// Builds the `InstantSettlementProof`.
    ///
    /// # Errors
    /// * Throws an `InvalidInput` error if a leg of the settlement has no affirmations, if a leg
    ///   with a hidden asset ID lacks an affirmation from one of its mediators (a leg with a
    ///   revealed asset ID takes its mediators from the asset, so the chain checks that count), or
    ///   if a leg has more mediators than the chain allows.
    #[wasm_bindgen(js_name = build)]
    pub fn build(&self) -> Result<InstantSettlementProof, JsValue> {
        let inner = self.inner.clone().build().map_err(builder_error)?;
        Ok(InstantSettlementProof { inner })
    }
}

fn builder_error(e: polymesh_dart::Error) -> JsValue {
    WasmError::invalid_input(format!("Failed to build instant settlement proof: {}", e)).into()
}

/// A settlement bundled with every leg's affirmations, for the `executeInstantSettlement`
/// transaction. Built with `InstantSettlementProofBuilder`.
#[wasm_bindgen]
pub struct InstantSettlementProof {
    pub(crate) inner: NativeInstantSettlementProof,
}

wasm_codec!(InstantSettlementProof, inner: NativeInstantSettlementProof, "instant settlement proof");

#[wasm_bindgen]
impl InstantSettlementProof {
    /// Gets the settlement reference, as a "0x"-prefixed hex string.
    #[wasm_bindgen(js_name = settlementRef)]
    pub fn settlement_ref(&self) -> JsValue {
        settlement_ref_to_js(&self.inner.settlement_ref())
    }

    /// Gets the number of legs.
    #[wasm_bindgen(js_name = legCount)]
    pub fn leg_count(&self) -> usize {
        self.inner.leg_count()
    }
}

/// Parses an optional `affirmationKey` with [`parse_account_public_key`]: an `AccountPublicKey`
/// (not consumed), a hex string, a `Uint8Array`, an `ArrayBuffer` or a Polkadot.js `Codec`.
/// `null` and `undefined` give `None`. B7: an `AccountPublicKeys` or an `EncryptionPublicKey`
/// (the same encoded length) is `InvalidInput`.
fn optional_account_public_key(value: Option<JsValue>) -> WasmResult<Option<AccountPublicKey>> {
    value
        .filter(|v| !v.is_null_or_undefined())
        .map(|v| {
            parse_account_public_key(&v)
                .map(AccountPublicKey::from_native)
                .map_err(|e| {
                    WasmError::new(e.code, format!("Invalid affirmationKey: {}", e.message))
                })
        })
        .transpose()
}

#[wasm_bindgen]
extern "C" {
    /// `Object.getPrototypeOf(v)`, imported with `catch`: a `Proxy`'s `getPrototypeOf` trap may
    /// throw, and an exception through the wasm frames would leave a `&self` borrow held.
    #[wasm_bindgen(catch, js_namespace = Object, js_name = getPrototypeOf)]
    fn try_get_prototype_of(v: &JsValue) -> Result<JsValue, JsValue>;
}

/// The parsed `DecryptOptions` of `tryDecryptAsMediatorOrAuditor` (the TS interface is in
/// `crate::ts_types`).
#[derive(Default)]
struct DecryptOptions {
    affirmation_key: Option<AccountPublicKey>,
    max_asset_id: Option<AssetId>,
    max_amount: Option<Balance>,
}

impl DecryptOptions {
    /// Parses `{ affirmationKey?, maxAssetId?, maxAmount? }`. `null` or `undefined`, for the
    /// object or a field, means absent, and other properties are ignored. The fields are read
    /// with `Reflect.get`, and a getter (or `Proxy` trap) that throws is `InvalidInput`.
    ///
    /// The object must be a plain object (its prototype `Object.prototype` or `null`). This
    /// rejects the v0.1 positional arguments, a `maxAssetId` number for a leg and an
    /// `affirmationKey` for the legs, which would otherwise be read as no options at all.
    fn parse(options: Option<JsValue>) -> WasmResult<DecryptOptions> {
        let Some(options) = options.filter(|v| !v.is_null_or_undefined()) else {
            return Ok(DecryptOptions::default());
        };
        let invalid = |reason: String| {
            WasmError::invalid_input(format!("Invalid decrypt options: {}", reason))
        };
        if !options.is_object() || is_array(&options) != Some(false) {
            return Err(invalid(format!(
                "expected an object such as {{ maxAmount }}, not {}",
                describe(&options)
            )));
        }
        let prototype = try_get_prototype_of(&options)
            .map_err(|_| invalid("reading its prototype threw".to_string()))?;
        let object_prototype = js_sys::Object::get_prototype_of(&js_sys::Object::new());
        if !(prototype.is_null() || js_sys::Object::is(&prototype, &object_prototype)) {
            return Err(invalid(
                "expected a plain object such as { maxAmount }, not a class instance (a key, \
                 a Uint8Array or another object)"
                    .to_string(),
            ));
        }
        let field = |name: &str| {
            let value = js_sys::Reflect::get(&options, &JsValue::from_str(name))
                .map_err(|_| invalid(format!("reading {} threw", name)))?;
            Ok::<_, WasmError>((!value.is_null_or_undefined()).then_some(value))
        };
        let affirmation_key = optional_account_public_key(field("affirmationKey")?)?;
        let max_asset_id = field("maxAssetId")?
            .map(|v| parse_u32(&v, "maxAssetId"))
            .transpose()?;
        let max_amount = field("maxAmount")?
            .map(|v| {
                parse_balance(&v).map_err(|e| {
                    WasmError::new(e.code, format!("Invalid maxAmount: {}", e.message))
                })
            })
            .transpose()?;
        Ok(DecryptOptions {
            affirmation_key,
            max_asset_id,
            max_amount,
        })
    }

    /// Decrypts `leg` with `keys` and these options: `None` if `keys` can't decrypt it.
    fn decrypt(
        &self,
        leg: &NativeLegEncrypted,
        keys: &EncryptionKeyPair,
    ) -> WasmResult<Option<SettlementLeg>> {
        let decrypted = crate::core::decrypt::decrypt_as_mediator_or_auditor(
            leg,
            &keys.inner,
            self.affirmation_key.as_ref().map(|k| &k.inner),
            self.max_asset_id,
            self.max_amount,
        )?;
        Ok(decrypted.map(|(leg, role)| SettlementLeg::from_native(leg.into(), role)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MasterSeed;
    use rand::RngCore as _;
    use wasm_bindgen::JsCast;
    use wasm_bindgen_test::*;

    fn new_keys() -> AccountKeys {
        let mut seed = [0u8; 32];
        rand::rngs::OsRng.fill_bytes(&mut seed);
        MasterSeed::from_bytes(seed.to_vec())
            .unwrap()
            .derive_account_keys(JsValue::from(0))
            .unwrap()
    }

    /// Builds `AssetState` 7 with `mediators` as its mediators, from the `{ encKeys, mediators }`
    /// object form.
    fn asset_with_mediators(mediators: &[&AccountKeys]) -> AssetState {
        let keys = js_sys::Object::new();
        let hex = |bytes: Vec<u8>| JsValue::from_str(&format!("0x{}", hex::encode(bytes)));
        let enc_keys = js_sys::Array::new();
        let mediator_keys = js_sys::Array::new();
        for mediator in mediators {
            let public = mediator.public_keys();
            enc_keys.push(&hex(public.encryption_public_key().to_bytes()));
            mediator_keys.push(&hex(public.account_public_key().to_bytes()));
        }
        js_sys::Reflect::set(&keys, &"encKeys".into(), &enc_keys).unwrap();
        js_sys::Reflect::set(&keys, &"mediators".into(), &mediator_keys).unwrap();
        AssetState::new(JsValue::from(7), keys.into(), None).unwrap()
    }

    /// Builds `AssetState` 7 with `mediator` as its only mediator.
    fn asset_with_mediator(mediator: &AccountKeys) -> AssetState {
        asset_with_mediators(&[mediator])
    }

    fn encrypt_leg(
        sender: &AccountKeys,
        receiver: &AccountKeys,
        asset: &AssetState,
        amount: u64,
    ) -> SettlementLegEncrypted {
        let leg = LegBuilder::new(
            &sender.public_keys(),
            &receiver.public_keys(),
            asset,
            JsValue::from_f64(amount as f64).unchecked_into(),
        )
        .unwrap();
        let inner = leg
            .to_native()
            .encrypt::<_, polymesh_dart::PolymeshLimits>(&mut rand::rngs::OsRng)
            .unwrap()
            .leg_enc()
            .unwrap();
        SettlementLegEncrypted { inner }
    }

    fn encrypted_leg(mediator: &AccountKeys, amount: u64) -> SettlementLegEncrypted {
        encrypt_leg(
            &new_keys(),
            &new_keys(),
            &asset_with_mediator(mediator),
            amount,
        )
    }

    /// Decrypts `leg` as `mediator`, passing its account key so DART reports the Mediator role.
    fn decrypt_as_mediator(leg: &SettlementLegEncrypted, mediator: &AccountKeys) -> SettlementLeg {
        let affirmation_key: JsValue = mediator.public_keys().account_public_key().into();
        leg.try_decrypt_as_mediator_or_auditor(
            &mediator.encryption_key_pair(),
            options(&[("affirmationKey", affirmation_key)]),
        )
        .unwrap()
        .unwrap()
    }

    #[wasm_bindgen_test]
    fn master_seed_rejects_short_seed() {
        assert!(MasterSeed::from_bytes(vec![1, 2]).is_err());
        assert!(MasterSeed::from_bytes(vec![7u8; 31]).is_err());
        assert!(MasterSeed::from_bytes(vec![7u8; 32]).is_ok());
    }

    #[wasm_bindgen_test]
    fn asset_state_from_object_and_hex() {
        let mediator = new_keys();
        let asset = asset_with_mediator(&mediator);
        let hex = format!("0x{}", hex::encode(asset.inner.keys.encode()));
        assert!(AssetState::new(JsValue::from(7), JsValue::from_str(&hex), None).is_ok());
        let empty = AssetState::new(
            JsValue::from(7),
            js_sys::Uint8Array::new_with_length(0).into(),
            None,
        );
        assert_eq!(
            empty
                .err()
                .and_then(|e| e.dyn_into::<js_sys::Error>().ok())
                .map(|e| String::from(e.message()))
                .as_deref(),
            Some("Asset keys bytes are empty")
        );
    }

    #[wasm_bindgen_test]
    fn mediator_role_needs_affirmation_key() {
        let mediator = new_keys();
        let leg = encrypted_leg(&mediator, 100);
        let enc = mediator.encryption_key_pair();

        let as_auditor = leg
            .try_decrypt_as_mediator_or_auditor(&enc, None)
            .unwrap()
            .unwrap();
        assert_eq!(as_auditor.role, "Auditor");
        assert_eq!(as_auditor.amount, 100);

        let affirmation_key: JsValue = mediator.public_keys().account_public_key().into();
        let as_mediator = leg
            .try_decrypt_as_mediator_or_auditor(
                &enc,
                options(&[("affirmationKey", affirmation_key)]),
            )
            .unwrap()
            .unwrap();
        assert_eq!(as_mediator.role, "Mediator");
        assert_eq!(as_mediator.role_index, Some(0));
    }

    #[wasm_bindgen_test]
    fn mediator_role_index_is_each_mediators_own_index() {
        let first = new_keys();
        let second = new_keys();
        let leg = encrypt_leg(
            &new_keys(),
            &new_keys(),
            &asset_with_mediators(&[&first, &second]),
            100,
        );

        let first_leg = decrypt_as_mediator(&leg, &first);
        let second_leg = decrypt_as_mediator(&leg, &second);
        assert_eq!(first_leg.role, "Mediator");
        assert_eq!(second_leg.role, "Mediator");

        // Each mediator gets its own index, and together they cover the leg's two slots.
        let mut indexes = [first_leg.role_index, second_leg.role_index];
        indexes.sort();
        assert_eq!(indexes, [Some(0), Some(1)]);
    }

    #[wasm_bindgen_test]
    fn sender_and_receiver_have_no_role_index() {
        let sender = new_keys();
        let receiver = new_keys();
        let mediator = new_keys();
        let leg = encrypt_leg(&sender, &receiver, &asset_with_mediator(&mediator), 100);

        let as_sender = leg.try_decrypt(&sender).unwrap().unwrap();
        assert_eq!(as_sender.role, "Sender");
        assert_eq!(as_sender.role_index, None);

        let as_receiver = leg.try_decrypt(&receiver).unwrap().unwrap();
        assert_eq!(as_receiver.role, "Receiver");
        assert_eq!(as_receiver.role_index, None);
    }

    /// The fields of a decrypted `SettlementLeg` are readonly getters: assigning one changes
    /// nothing. `leg.role = 5` used to trap in the generated string setter, and `leg.assetId = -1`
    /// stored 2^32 - 1.
    #[wasm_bindgen_test]
    fn settlement_leg_role_is_readonly() {
        let sender = new_keys();
        let leg = encrypt_leg(&sender, &new_keys(), &asset_with_mediator(&new_keys()), 100);
        let decrypted: SettlementLeg = leg.try_decrypt(&sender).unwrap().unwrap();
        let other_key: JsValue = decrypted.receiver.into();
        let decrypted = JsValue::from(decrypted);
        for (field, value) in [
            ("role", JsValue::from(5)),
            ("role", JsValue::from_str("Auditor")),
            ("roleIndex", JsValue::from(1)),
            ("assetId", JsValue::from(-1)),
            ("amount", bigint(5)),
            ("sender", other_key.clone()),
            ("receiver", other_key.clone()),
        ] {
            let key = JsValue::from_str(field);
            let before = js_sys::Reflect::get(&decrypted, &key).unwrap();
            assert_eq!(
                js_sys::Reflect::set(&decrypted, &key, &value),
                Ok(false),
                "{} has no setter",
                field
            );
            let after = js_sys::Reflect::get(&decrypted, &key).unwrap();
            if !before.is_object() {
                assert!(js_sys::Object::is(&before, &after), "{} changed", field);
            }
        }
        assert_eq!(
            js_sys::Reflect::get(&decrypted, &"role".into())
                .unwrap()
                .as_string()
                .as_deref(),
            Some("Sender")
        );
    }

    #[wasm_bindgen_test]
    fn mediator_index_matches_decrypted_role_index() {
        let first = new_keys();
        let second = new_keys();
        let other = new_keys();
        let leg = encrypt_leg(
            &new_keys(),
            &new_keys(),
            &asset_with_mediators(&[&first, &second]),
            100,
        );

        for mediator in [&first, &second] {
            let index = leg
                .mediator_index(
                    &mediator.encryption_key_pair(),
                    &mediator.public_keys().account_public_key(),
                )
                .unwrap();
            assert!(index.is_some());
            assert_eq!(index, decrypt_as_mediator(&leg, mediator).role_index);
        }

        let index = leg
            .mediator_index(
                &other.encryption_key_pair(),
                &other.public_keys().account_public_key(),
            )
            .unwrap();
        assert_eq!(index, None);
    }

    #[wasm_bindgen_test]
    fn mediator_index_of_sender_that_mediates() {
        let sender = new_keys();
        let leg = encrypt_leg(&sender, &new_keys(), &asset_with_mediator(&sender), 100);

        assert_eq!(leg.try_decrypt(&sender).unwrap().unwrap().role, "Sender");
        let index = leg
            .mediator_index(
                &sender.encryption_key_pair(),
                &sender.public_keys().account_public_key(),
            )
            .unwrap();
        assert_eq!(index, Some(0));
    }

    #[wasm_bindgen_test]
    fn identify_role_sender_receiver_none() {
        let sender = new_keys();
        let receiver = new_keys();
        let mediator = new_keys();
        let leg: SettlementLegEncrypted =
            encrypt_leg(&sender, &receiver, &asset_with_mediator(&mediator), 100);

        let role = |keys: &AccountKeys| leg.identify_role(keys).unwrap().as_string();
        assert_eq!(role(&sender).as_deref(), Some("Sender"));
        assert_eq!(role(&receiver).as_deref(), Some("Receiver"));
        // The same strings as `SettlementLeg.role`.
        assert_eq!(
            role(&sender).unwrap(),
            leg.try_decrypt(&sender).unwrap().unwrap().role
        );
        assert_eq!(
            role(&receiver).unwrap(),
            leg.try_decrypt(&receiver).unwrap().unwrap().role
        );
        // Not a party: `undefined`, also for a mediator of the leg.
        assert!(leg.identify_role(&new_keys()).unwrap().is_undefined());
        assert!(leg.identify_role(&mediator).unwrap().is_undefined());

        // A leg whose payload is not a `LegEncryption` (`fromBytes` would reject it).
        let bytes = vec![0xffu8; 40].encode();
        let malformed = SettlementLegEncrypted {
            inner: codec::Decode::decode(&mut &bytes[..]).unwrap(),
        };
        let err = malformed.identify_role(&sender).unwrap_err();
        let code = js_sys::Reflect::get(&err, &"code".into()).unwrap();
        assert_eq!(code.as_string().as_deref(), Some("DecodeFailed"));
    }

    /// `identifyRole` answers for a leg holding the largest amount a leg may hold, where
    /// `tryDecrypt` would have to search the whole 48-bit amount range.
    ///
    /// The guarantee that no amount is decrypted comes from DART's investor-only path,
    /// `is_party(&keys.enc, true, None, None)`, which decrypts only the sender and receiver keys.
    /// This test can't observe the absence of decryption directly: it shows correct answers at
    /// `MAX_BALANCE`, and finishing in seconds means no 2^48 amount search ran.
    #[wasm_bindgen_test]
    fn identify_role_does_not_decrypt_amount() {
        let sender = new_keys();
        let receiver = new_keys();
        let asset = asset_with_mediator(&new_keys());

        // `2n**63n` exceeds DART's `MAX_BALANCE` (2^48 - 1): no leg can hold it.
        let too_large: BalanceLike =
            JsValue::from(js_sys::BigInt::from(1u64 << 63)).unchecked_into();
        let builder = LegBuilder::new(
            &sender.public_keys(),
            &receiver.public_keys(),
            &asset,
            too_large,
        )
        .unwrap();
        assert!(builder
            .to_native()
            .encrypt::<_, polymesh_dart::PolymeshLimits>(&mut rand::rngs::OsRng)
            .is_err());

        let leg = encrypt_leg(&sender, &receiver, &asset, polymesh_dart::MAX_BALANCE);
        let role = |keys: &AccountKeys| leg.identify_role(keys).unwrap().as_string();
        assert_eq!(role(&sender).as_deref(), Some("Sender"));
        assert_eq!(role(&receiver).as_deref(), Some("Receiver"));
        assert!(leg.identify_role(&new_keys()).unwrap().is_undefined());
    }

    #[wasm_bindgen_test]
    fn invalid_max_amount_throws() {
        let mediator = new_keys();
        let leg = encrypted_leg(&mediator, 100);
        let enc = mediator.encryption_key_pair();
        for bad in [
            JsValue::from_f64(-1.0),
            JsValue::from_f64(1.5),
            JsValue::from_f64(js_sys::Number::MAX_SAFE_INTEGER + 2.0),
            JsValue::from_str("abc"),
        ] {
            assert!(leg
                .try_decrypt_as_mediator_or_auditor(&enc, options(&[("maxAmount", bad)]))
                .is_err());
        }
        let ok =
            leg.try_decrypt_as_mediator_or_auditor(&enc, options(&[("maxAmount", bigint(1000))]));
        assert_eq!(ok.unwrap().unwrap().amount, 100);
    }

    #[wasm_bindgen_test]
    fn affirmation_key_rejects_other_key_types() {
        let mediator = new_keys();
        let leg = encrypted_leg(&mediator, 100);
        let enc = mediator.encryption_key_pair();
        let public_keys = mediator.public_keys();
        let code = |err: JsValue| {
            js_sys::Reflect::get(&err, &"code".into())
                .unwrap()
                .as_string()
                .unwrap()
        };
        for wrong in [
            JsValue::from(public_keys),
            JsValue::from(public_keys.encryption_public_key()),
        ] {
            let err = leg
                .try_decrypt_as_mediator_or_auditor(&enc, options(&[("affirmationKey", wrong)]))
                .err()
                .unwrap();
            assert_eq!(code(err), "InvalidInput");
        }
        let legs = SettlementLegsEncrypted {
            inner: vec![leg.inner.clone()],
        };
        let err = legs
            .try_decrypt_as_mediator_or_auditor(
                &enc,
                options(&[("affirmationKey", public_keys.into())]),
            )
            .err()
            .unwrap();
        assert_eq!(code(err), "InvalidInput");
        // An `AccountPublicKey` instance is accepted, and not consumed.
        let key = JsValue::from(public_keys.account_public_key());
        for _ in 0..2 {
            assert!(leg
                .try_decrypt_as_mediator_or_auditor(
                    &enc,
                    options(&[("affirmationKey", key.clone())])
                )
                .is_ok());
        }
        assert_eq!(decrypt_as_mediator(&leg, &mediator).role, "Mediator");
    }

    /// A revoked `Proxy` (on which `Array.isArray` throws) is `InvalidInput`, and the identity
    /// point `DecodeFailed`, each with the `Invalid affirmationKey:` prefix.
    #[wasm_bindgen_test]
    fn affirmation_key_rejects_revoked_proxy_and_identity() {
        let mediator = new_keys();
        let leg = encrypted_leg(&mediator, 100);
        let enc = mediator.encryption_key_pair();
        let error = |err: JsValue| {
            let code = js_sys::Reflect::get(&err, &"code".into()).unwrap();
            let err: js_sys::Error = err.dyn_into().unwrap();
            (code.as_string().unwrap(), String::from(err.message()))
        };
        let revoked = js_sys::Function::new_no_args(
            "const r = Proxy.revocable({}, {}); r.revoke(); return r.proxy;",
        )
        .call0(&JsValue::NULL)
        .unwrap();
        let (code, message) = error(
            leg.try_decrypt_as_mediator_or_auditor(
                &enc,
                options(&[("affirmationKey", revoked.clone())]),
            )
            .err()
            .unwrap(),
        );
        assert_eq!(code, "InvalidInput");
        assert!(message.starts_with("Invalid affirmationKey: "), "{message}");
        let legs = SettlementLegsEncrypted {
            inner: vec![leg.inner.clone()],
        };
        let err = legs
            .try_decrypt_as_mediator_or_auditor(&enc, options(&[("affirmationKey", revoked)]))
            .err()
            .unwrap();
        assert_eq!(error(err).0, "InvalidInput");

        let zero = JsValue::from(js_sys::Uint8Array::new_with_length(32));
        let (code, message) = error(
            leg.try_decrypt_as_mediator_or_auditor(&enc, options(&[("affirmationKey", zero)]))
                .err()
                .unwrap(),
        );
        assert_eq!(code, "DecodeFailed");
        assert_eq!(
            message,
            "Invalid affirmationKey: Failed to decode account public key: the identity point is \
             not a valid key"
        );
        assert_eq!(decrypt_as_mediator(&leg, &mediator).role, "Mediator");
    }

    /// `getMemo` returns the memo's bytes; `getMemoText` returns them only if they are UTF-8.
    #[wasm_bindgen_test]
    fn memo_getters_return_bytes_and_text() {
        use crate::test_support::{fixed_keys, TestLedger};
        let mut ledger = TestLedger::new();
        let asset = ledger.create_asset(&[], &[]);
        let proof = |memo: &[u8]| {
            let inner = NativeSettlementBuilder::<()>::new(memo)
                .leg(NativeLegBuilder {
                    sender: fixed_keys("sender").public_keys(),
                    receiver: fixed_keys("receiver").public_keys(),
                    asset: asset.clone(),
                    amount: 1,
                    config: NativeLegConfig::default(),
                    public_enc_keys: vec![],
                })
                .encrypt_and_prove(&mut rand::rngs::OsRng, ledger.asset_tree())
                .unwrap();
            SettlementProof { inner }
        };
        let text = proof(b"0x12");
        assert_eq!(text.get_memo(), b"0x12".to_vec());
        assert_eq!(text.get_memo_text().as_deref(), Some("0x12"));
        let binary = proof(&[0xff, 0x00]);
        assert_eq!(binary.get_memo(), vec![0xff, 0x00]);
        assert_eq!(binary.get_memo_text(), None);
        // A memo with trailing bytes after the proof is rejected with `TrailingBytes`.
        let mut padded = text.to_bytes();
        padded.push(0);
        let err = SettlementProof::from_bytes(&padded).err().unwrap();
        let code = js_sys::Reflect::get(&err, &"code".into()).unwrap();
        assert_eq!(code.as_string().as_deref(), Some("TrailingBytes"));
    }

    #[wasm_bindgen_test]
    fn asset_state_frozen_and_trailing_bytes() {
        let mediator = new_keys();
        let asset = asset_with_mediator(&mediator);
        let keys = asset.inner.keys.encode();
        assert!(!asset.is_frozen());
        let frozen = AssetState::new(
            JsValue::from(7),
            js_sys::Uint8Array::from(&keys[..]).into(),
            Some(JsValue::TRUE),
        );
        assert!(frozen.unwrap().is_frozen());

        let mut padded = keys.clone();
        padded.push(0);
        assert!(AssetState::new(
            JsValue::from(7),
            js_sys::Uint8Array::from(&padded[..]).into(),
            None
        )
        .is_err());
        let mut padded = asset.to_bytes();
        padded.push(0);
        assert!(AssetState::from_bytes(&padded).is_err());
    }

    #[wasm_bindgen_test]
    fn public_keys_reject_trailing_bytes() {
        let public_keys = new_keys().public_keys();
        let mut padded = public_keys.account_public_key().to_bytes();
        padded.push(0);
        assert!(AccountPublicKey::from_bytes(&padded).is_err());
        assert!(AccountPublicKey::new(js_sys::Uint8Array::from(&padded[..]).into()).is_err());
        let mut padded = public_keys.to_bytes();
        padded.push(0);
        assert!(AccountPublicKeys::from_bytes(&padded).is_err());
    }

    /// A JS object with `fields`, as the decrypt options.
    fn options(fields: &[(&str, JsValue)]) -> Option<JsValue> {
        let object = js_sys::Object::new();
        for (name, value) in fields {
            js_sys::Reflect::set(&object, &JsValue::from_str(name), value).unwrap();
        }
        Some(object.into())
    }

    /// The `code` and `message` of a thrown `DartWasmError`.
    fn thrown(err: JsValue) -> (String, String) {
        let code = js_sys::Reflect::get(&err, &"code".into()).unwrap();
        let err: js_sys::Error = err.dyn_into().unwrap();
        (code.as_string().unwrap(), String::from(err.message()))
    }

    fn js_eval(source: &str) -> JsValue {
        js_sys::Function::new_no_args(source)
            .call0(&JsValue::NULL)
            .unwrap()
    }

    fn bigint(n: u64) -> JsValue {
        js_sys::BigInt::from(n).into()
    }

    type LegFields = (
        String,
        Option<u8>,
        Option<Vec<u8>>,
        Option<Vec<u8>>,
        AssetId,
        Balance,
    );

    /// The fields of a decrypted leg, to compare two decryptions.
    fn leg_fields(leg: &SettlementLeg) -> LegFields {
        (
            leg.role.clone(),
            leg.role_index,
            leg.sender.as_ref().map(|k| k.to_bytes()),
            leg.receiver.as_ref().map(|k| k.to_bytes()),
            leg.asset_id,
            leg.amount,
        )
    }

    #[wasm_bindgen_test]
    fn decrypt_options_object() {
        let mediator = new_keys();
        let leg = encrypted_leg(&mediator, 100);
        let legs = SettlementLegsEncrypted {
            inner: vec![leg.inner.clone()],
        };
        let enc = mediator.encryption_key_pair();
        let account_key: JsValue = mediator.public_keys().account_public_key().into();

        // No options, `undefined`, `null`, `{}` and all-absent fields: decrypted as the Auditor.
        let absent = [
            None,
            Some(JsValue::UNDEFINED),
            Some(JsValue::NULL),
            options(&[]),
            options(&[
                ("affirmationKey", JsValue::NULL),
                ("maxAssetId", JsValue::UNDEFINED),
                ("maxAmount", JsValue::NULL),
            ]),
        ];
        for options in absent {
            let decrypted = leg
                .try_decrypt_as_mediator_or_auditor(&enc, options.clone())
                .unwrap()
                .unwrap();
            assert_eq!(decrypted.role, "Auditor");
            assert_eq!((decrypted.asset_id, decrypted.amount), (7, 100));
            let all = legs
                .try_decrypt_as_mediator_or_auditor(&enc, options)
                .unwrap();
            assert_eq!(
                all.get_leg(JsValue::from(0)).unwrap().unwrap().role,
                "Auditor"
            );
        }

        // Every field set, the bounds equal to the leg's values, and an unknown property, ignored.
        let all_fields = options(&[
            ("affirmationKey", account_key.clone()),
            ("maxAssetId", JsValue::from_f64(7.0)),
            ("maxAmount", bigint(100)),
            ("unknown", JsValue::from_str("ignored")),
        ]);
        let decrypted = leg
            .try_decrypt_as_mediator_or_auditor(&enc, all_fields.clone())
            .unwrap()
            .unwrap();
        assert_eq!(decrypted.role, "Mediator");
        assert_eq!(decrypted.role_index, Some(0));
        assert_eq!(decrypted.amount, 100);
        let all = legs
            .try_decrypt_as_mediator_or_auditor(&enc, all_fields)
            .unwrap();
        assert_eq!(
            all.get_leg(JsValue::from(0)).unwrap().unwrap().role,
            "Mediator"
        );
        // Every `BalanceLike` form of maxAmount, and the largest maxAssetId.
        for max_amount in [
            JsValue::from_f64(100.0),
            JsValue::from_str("100"),
            JsValue::from_str("0x64"),
        ] {
            let options = options(&[
                ("maxAssetId", JsValue::from_f64(f64::from(u32::MAX))),
                ("maxAmount", max_amount),
            ]);
            let decrypted = leg
                .try_decrypt_as_mediator_or_auditor(&enc, options)
                .unwrap();
            assert_eq!(decrypted.unwrap().amount, 100);
        }

        // Each field is parsed strictly; nothing is coerced.
        let invalid = |options: Option<JsValue>, prefix: &str| {
            let (code, message) = thrown(
                leg.try_decrypt_as_mediator_or_auditor(&enc, options.clone())
                    .err()
                    .unwrap(),
            );
            assert_eq!(code, "InvalidInput", "{message}");
            assert!(message.starts_with(prefix), "{message}");
            let (code, message) = thrown(
                legs.try_decrypt_as_mediator_or_auditor(&enc, options)
                    .err()
                    .unwrap(),
            );
            assert_eq!(code, "InvalidInput", "{message}");
            assert!(message.starts_with(prefix), "{message}");
        };
        for bad in [
            JsValue::from_str("1"),
            JsValue::TRUE,
            JsValue::from_f64(1.5),
            JsValue::from_f64(-1.0),
            JsValue::from_f64(f64::from(u32::MAX) + 1.0),
            JsValue::from_f64(f64::NAN),
            JsValue::from_f64(f64::INFINITY),
            bigint(1),
            js_sys::Array::of1(&JsValue::from_f64(1.0)).into(),
        ] {
            invalid(
                options(&[("maxAssetId", bad)]),
                "Invalid maxAssetId: expected an integer from 0 to 2^32 - 1, not ",
            );
        }
        for bad in [
            JsValue::from_str("abc"),
            JsValue::from_f64(-1.0),
            JsValue::TRUE,
        ] {
            invalid(options(&[("maxAmount", bad)]), "Invalid maxAmount: ");
        }
        invalid(
            options(&[("affirmationKey", mediator.public_keys().into())]),
            "Invalid affirmationKey: ",
        );

        // The options must be a plain object: the old positional arguments (a `maxAssetId`
        // number for a leg, a key for the legs) are rejected rather than read as no options.
        for bad in [
            JsValue::from_f64(5.0),
            JsValue::from_str(&format!("0x{}", "00".repeat(32))),
            JsValue::TRUE,
            bigint(5),
            js_sys::Array::new().into(),
            js_sys::Uint8Array::new_with_length(32).into(),
            account_key.clone(),
            js_eval("return () => {};"),
        ] {
            invalid(Some(bad), "Invalid decrypt options: ");
        }

        // A throwing getter, a throwing `Proxy` trap and a revoked `Proxy` are `InvalidInput`,
        // and leave the leg and the legs usable.
        invalid(
            Some(js_eval(
                "return { get maxAmount() { throw new Error('getter'); } };",
            )),
            "Invalid decrypt options: ",
        );
        for bad in [
            js_eval("return new Proxy({}, { get() { throw new Error('trap'); } });"),
            js_eval("const r = Proxy.revocable({}, {}); r.revoke(); return r.proxy;"),
        ] {
            invalid(Some(bad), "Invalid decrypt options: ");
        }
        assert_eq!(
            leg.try_decrypt_as_mediator_or_auditor(&enc, None)
                .unwrap()
                .unwrap()
                .amount,
            100
        );
        assert!(legs.try_decrypt_as_mediator_or_auditor(&enc, None).is_ok());
        assert_eq!(decrypt_as_mediator(&leg, &mediator).role, "Mediator");
    }

    #[wasm_bindgen_test]
    fn legs_and_leg_decrypt_agree() {
        let mediator = new_keys();
        let asset = asset_with_mediator(&mediator);
        let other_asset = asset_with_mediator(&new_keys());
        let encrypted = [
            encrypt_leg(&new_keys(), &new_keys(), &asset, 100),
            encrypt_leg(&new_keys(), &new_keys(), &other_asset, 50),
            encrypt_leg(&new_keys(), &new_keys(), &asset, 200),
        ];
        let legs = SettlementLegsEncrypted {
            inner: encrypted.iter().map(|leg| leg.inner.clone()).collect(),
        };
        let enc = mediator.encryption_key_pair();
        let account_key: JsValue = mediator.public_keys().account_public_key().into();

        let agreeing = [
            None,
            options(&[("affirmationKey", account_key.clone())]),
            options(&[("maxAssetId", JsValue::from_f64(7.0))]),
            options(&[
                ("affirmationKey", account_key.clone()),
                ("maxAssetId", JsValue::from_f64(100.0)),
                ("maxAmount", bigint(1000)),
            ]),
        ];
        for options in agreeing {
            let all = legs
                .try_decrypt_as_mediator_or_auditor(&enc, options.clone())
                .unwrap();
            assert_eq!(all.leg_count(), encrypted.len());
            for (index, leg) in encrypted.iter().enumerate() {
                let one = leg
                    .try_decrypt_as_mediator_or_auditor(&enc, options.clone())
                    .unwrap();
                assert_eq!(
                    all.get_leg(JsValue::from(index))
                        .unwrap()
                        .as_ref()
                        .map(leg_fields),
                    one.as_ref().map(leg_fields),
                    "leg {index}"
                );
            }
            // The other asset's leg isn't the mediator's.
            assert!(all.get_leg(JsValue::from(1)).unwrap().is_none());
            assert_eq!(all.get_leg(JsValue::from(2)).unwrap().unwrap().amount, 200);
        }

        // An error on one leg throws for the whole call, with that leg's code and index.
        let errors = [
            (options(&[("maxAmount", bigint(150))]), "AmountMismatch", 2),
            (
                options(&[("maxAssetId", JsValue::from_f64(6.0))]),
                "AssetMismatch",
                0,
            ),
        ];
        for (options, expected, index) in errors {
            let (leg_code, leg_message) = thrown(
                encrypted[index]
                    .try_decrypt_as_mediator_or_auditor(&enc, options.clone())
                    .err()
                    .unwrap(),
            );
            let (code, message) = thrown(
                legs.try_decrypt_as_mediator_or_auditor(&enc, options)
                    .err()
                    .unwrap(),
            );
            assert_eq!((code.as_str(), leg_code.as_str()), (expected, expected));
            assert_eq!(message, format!("Leg {index}: {leg_message}"));
        }
    }

    #[wasm_bindgen_test]
    fn max_amount_exceeded_is_error_not_none() {
        let mediator = new_keys();
        let leg = encrypted_leg(&mediator, 100);
        let legs = SettlementLegsEncrypted {
            inner: vec![leg.inner.clone()],
        };
        let enc = mediator.encryption_key_pair();
        let account_key: JsValue = mediator.public_keys().account_public_key().into();
        let stranger = new_keys().encryption_key_pair();

        let cases = [
            (options(&[("maxAmount", bigint(99))]), "AmountMismatch"),
            (
                options(&[
                    ("affirmationKey", account_key.clone()),
                    ("maxAmount", JsValue::from_f64(0.0)),
                ]),
                "AmountMismatch",
            ),
            (
                options(&[("maxAssetId", JsValue::from_f64(6.0))]),
                "AssetMismatch",
            ),
            (
                options(&[
                    ("maxAssetId", JsValue::from_f64(0.0)),
                    ("maxAmount", bigint(1000)),
                ]),
                "AssetMismatch",
            ),
        ];
        for (options, expected) in cases {
            // A party to the leg whose bound the leg exceeds: an error, not `undefined`.
            let (code, message) = thrown(
                leg.try_decrypt_as_mediator_or_auditor(&enc, options.clone())
                    .err()
                    .unwrap(),
            );
            assert_eq!(code, expected, "{message}");
            let (code, message) = thrown(
                legs.try_decrypt_as_mediator_or_auditor(&enc, options.clone())
                    .err()
                    .unwrap(),
            );
            assert_eq!(code, expected, "{message}");
            assert!(message.starts_with("Leg 0: "), "{message}");
            // Not a party, with the same bounds: `undefined`.
            assert!(leg
                .try_decrypt_as_mediator_or_auditor(&stranger, options.clone())
                .unwrap()
                .is_none());
            let all = legs
                .try_decrypt_as_mediator_or_auditor(&stranger, options)
                .unwrap();
            assert_eq!(all.leg_count(), 1);
            assert!(all.get_leg(JsValue::from(0)).unwrap().is_none());
        }

        // Bounds equal to the leg's values decrypt it.
        let exact = options(&[
            ("maxAssetId", JsValue::from_f64(7.0)),
            ("maxAmount", bigint(100)),
        ]);
        let decrypted = leg
            .try_decrypt_as_mediator_or_auditor(&enc, exact)
            .unwrap()
            .unwrap();
        assert_eq!((decrypted.asset_id, decrypted.amount), (7, 100));
    }

    /// `frozen` is part of the asset's commitment, the leaf the chain stores in the asset tree.
    #[wasm_bindgen_test]
    fn asset_state_frozen_flag() {
        let asset = asset_with_mediator(&new_keys());
        let keys = asset.inner.keys.encode();
        let state = |frozen: Option<bool>| {
            AssetState::new(
                JsValue::from(7),
                js_sys::Uint8Array::from(&keys[..]).into(),
                frozen.map(JsValue::from),
            )
            .unwrap()
        };
        let commitment = |asset: &AssetState| asset.inner.commitment().unwrap().encode();
        let (default, unfrozen, frozen) = (state(None), state(Some(false)), state(Some(true)));
        assert!(!default.is_frozen() && !unfrozen.is_frozen() && frozen.is_frozen());
        assert_eq!(commitment(&default), commitment(&unfrozen));
        assert_eq!(commitment(&default), commitment(&asset));
        // The keys are the same: the flag alone changes the leaf.
        assert_eq!(frozen.inner.keys.encode(), unfrozen.inner.keys.encode());
        assert_ne!(commitment(&frozen), commitment(&unfrozen));
    }

    /// A failed `build` leaves the builder usable: adding the missing asset path then builds a
    /// settlement that verifies.
    #[wasm_bindgen_test]
    fn build_failure_keeps_builder() {
        use crate::test_support::TestLedger;
        use crate::AssetLeafPathAndRoot;
        let mut ledger = TestLedger::new();
        let asset = ledger.create_asset(&[], &[]);
        let path_and_root = ledger.asset_path(asset.asset_id);
        let wasm_path_and_root = AssetLeafPathAndRoot {
            path: path_and_root.clone(),
        };
        let root: AssetTreeRoot = wasm_path_and_root.get_root().unwrap();
        let block_number = wasm_path_and_root.get_block_number().unwrap();
        let memo: TextOrBytes = JsValue::from_str("memo").unchecked_into();
        let mut builder = SettlementBuilder::new(memo, JsValue::from(block_number), &root).unwrap();
        let leg = LegBuilder::new(
            &new_keys().public_keys(),
            &new_keys().public_keys(),
            &AssetState {
                inner: asset.clone(),
            },
            JsValue::from_f64(10.0).unchecked_into(),
        )
        .unwrap();
        builder.add_leg(&leg);

        // No path for the leg's asset: the build fails, twice, and the builder is kept.
        for _ in 0..2 {
            let (code, message) = thrown(builder.build(None).err().unwrap());
            assert_eq!(code, "ProofFailed", "{message}");
        }
        builder
            .add_asset_path(
                JsValue::from(asset.asset_id),
                &AssetLeafPath {
                    path: path_and_root.path.clone(),
                },
            )
            .unwrap();
        let proof = builder.build(None).unwrap();
        ledger.verify_settlement(&proof.inner).unwrap();
        assert_eq!(proof.get_leg_count(), 1);
    }
}
