use crate::{WasmError, WasmResult};
use codec::Encode;
use polymesh_dart::{
    AssetId, Balance, BatchedSettlementLegAffirmations as NativeBatchedSettlementLegAffirmations,
    BatchedSettlementProof as NativeBatchedSettlementProof, DecryptedLeg as NativeDecryptedLeg,
    LegBuilder as NativeLegBuilder, LegConfig as NativeLegConfig,
    LegEncrypted as NativeLegEncrypted, LegRef, LegRole as NativeLegRole,
    SettlementBuilder as NativeSettlementBuilder, SettlementProof as NativeSettlementProof,
};
use wasm_bindgen::prelude::*;

use crate::convert::{
    name_field, parse_account_public_key, parse_balance, parse_memo, parse_proof_context,
    parse_u32, settlement_ref_to_js, PlainObject,
};
use crate::core::codec::{decode_exact_with, hex_encode};
use crate::core::decrypt::decrypt_as_sender_or_receiver;
use crate::recovery::Role;
use crate::{
    AccountKeys, AccountPublicKey, AccountPublicKeys, AssetLeafPath, AssetState, AssetTreeRoot,
    BalanceLike, EncryptionKeyPair, EncryptionPublicKey, TextOrBytes,
};

mod instant;
mod leg;
pub use instant::*;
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
    /// * `blockNumber` - The block number at which the asset tree root was captured (as a number).
    /// * `root` - The asset tree root at the specified block number.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if the memo isn't a string or a `Uint8Array`, or `blockNumber`
    ///   isn't an integer from 0 to 2^32 - 1.
    ///
    /// # Example
    /// ```javascript
    /// const assetPath = await assetCurveTree.getLeafPathAndRoot(assetState.leafIndex());
    /// const builder = new SettlementBuilder(
    ///     "My settlement", assetPath.rootBlock(), assetPath.root());
    /// ```
    #[wasm_bindgen(constructor)]
    pub fn new(
        memo: TextOrBytes,
        #[wasm_bindgen(js_name = blockNumber, unchecked_param_type = "number")]
        block_number: JsValue,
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
    /// * `assetId` - The Asset ID, an integer `number` from 0 to 2^32 - 1.
    /// * `path` - The asset's curve tree path in the asset curve tree, from the same tree root as
    ///   the builder's `root` (`AssetLeafPathAndRoot.path()`).
    ///
    /// # Errors
    /// * Throws `DecodeFailed` if the path cannot be decoded.
    /// * Throws `InvalidInput` if the path has already been added for this asset, or `assetId`
    ///   isn't an integer from 0 to 2^32 - 1.
    ///
    /// # Example
    /// ```javascript
    /// const assetPath =
    ///     await assetCurveTree.getLeafPathAndRoot(assetState.leafIndex(), blockNumber);
    /// builder.addAssetPath(assetId, assetPath.path());
    /// ```
    #[wasm_bindgen(js_name = addAssetPath)]
    pub fn add_asset_path(
        &mut self,
        #[wasm_bindgen(js_name = assetId, unchecked_param_type = "number")] asset_id: JsValue,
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
    /// Submit the proof with the chain's `createSettlement` extrinsic, or bundle it with every leg's
    /// affirmations into an `InstantSettlementProof` (`InstantSettlementProofBuilder`), which
    /// creates and settles the settlement in one transaction.
    ///
    /// # Arguments
    /// * `submitter` - The account that signs the bundle's `executeInstantSettlement` (see
    ///   `InstantSettlementProofBuilder`), an `AccountIdLike`: its 32-byte account ID or its SS58
    ///   address. Leave it out for a settlement submitted on its own.
    ///
    /// # Errors
    /// * `InvalidInput` if `submitter` isn't an `AccountIdLike`.
    /// * `ProofFailed` if proof generation fails (e.g., missing asset paths).
    ///
    /// # Example
    /// ```javascript
    /// const proof = builder.build();
    /// const result = await signer.createSettlement(proof);
    ///
    /// // For an instant settlement that `signer` submits:
    /// const bundled = builder.build(signer.accountId());
    /// ```
    #[wasm_bindgen(js_name = build)]
    pub fn build(
        &self,
        #[wasm_bindgen(unchecked_optional_param_type = "AccountIdLike | RelayerContext | null")]
        submitter: Option<JsValue>,
    ) -> Result<SettlementProof, JsValue> {
        let ctx = parse_proof_context(submitter)?.bytes();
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
// Every field has hand-written accessors. wasm-bindgen's generated setter for an exported-class
// field (`sender`, `receiver`, `asset`) takes the value by move, which frees the caller's object,
// and its setter for a `u64` field (`amount`) converts with ToBigInt64, which wraps `-1n` to
// 2^64 - 1 and `2n ** 64n` to 0.
#[wasm_bindgen]
pub struct LegBuilder {
    #[wasm_bindgen(skip)]
    pub sender: AccountPublicKeys,
    #[wasm_bindgen(skip)]
    pub receiver: AccountPublicKeys,
    #[wasm_bindgen(skip)]
    pub asset: AssetState,
    #[wasm_bindgen(skip)]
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

    /// The amount to transfer, as a `bigint`.
    #[wasm_bindgen(getter)]
    pub fn amount(&self) -> Balance {
        self.amount
    }

    /// Sets the amount to transfer, a `BalanceLike` read as the constructor reads its `amount`.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if the amount isn't a valid `BalanceLike` (nothing is coerced or
    ///   wrapped: `-1n`, `2n ** 64n`, `true` and `1.5` all throw). The amount is left unchanged.
    #[wasm_bindgen(setter)]
    pub fn set_amount(&mut self, amount: BalanceLike) -> Result<(), JsValue> {
        self.amount = parse_balance(&amount, "amount")?;
        Ok(())
    }

    /// Creates a new transfer leg for a settlement.
    ///
    /// # Arguments
    /// * `sender` - The sender's account public keys (`AccountPublicKeys`).
    /// * `receiver` - The receiver's account public keys (`AccountPublicKeys`).
    /// * `asset` - The asset state containing mediator and auditor encryption keys (`AssetState`).
    /// * `amount` - The amount to transfer. Accepts:
    ///   - JavaScript number that is a safe integer (e.g., `1000`)
    ///   - JavaScript BigInt (e.g., `1000n`)
    ///   - Decimal string (e.g., `"1000"`)
    ///   - Hex string with 0x prefix (e.g., `"0x3e8"`)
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
        let amount = parse_balance(&amount, "amount")?;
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

wasm_codec!(
    SettlementLegsEncrypted,
    inner: Vec<NativeLegEncrypted>,
    decode = decode_legs_encrypted
);

/// Decodes the SCALE encoding of a list of encrypted legs, for `fromBytes` and `fromHex`, and
/// validates each leg's payload as [`decode_leg_encrypted`] does.
fn decode_legs_encrypted(bytes: &[u8]) -> WasmResult<Vec<NativeLegEncrypted>> {
    let legs: Vec<NativeLegEncrypted> = decode_exact_with(bytes, |cause| {
        format!("Failed to decode encrypted legs: {}", cause)
    })?;
    for (index, leg) in legs.iter().enumerate() {
        check_leg_payload(leg).map_err(|e| leg_error(index, e))?;
    }
    Ok(legs)
}

#[wasm_bindgen]
impl SettlementLegsEncrypted {
    /// The number of encrypted legs.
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
    /// The leg, or `undefined` if `index` is not less than `legCount()`.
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
    /// This method tries to decrypt each leg as `SettlementLegEncrypted.tryDecrypt` does: the
    /// result's `getLeg(i)` is the decrypted leg where these keys are its sender or receiver, and
    /// `undefined` for the other legs.
    ///
    /// # Arguments
    /// * `keys` - The account keys to use for decryption.
    ///
    /// # Errors
    /// The errors of `SettlementLegEncrypted.tryDecrypt`. An error on any leg throws for the whole
    /// call, with that leg's code and the message prefixed `Leg {index}: `. To keep the other legs
    /// when one fails, decrypt them one by one with `getLeg(index).tryDecrypt(keys)`.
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
    pub fn try_decrypt(&self, keys: &AccountKeys) -> Result<SettlementLegs, JsValue> {
        let mut legs = Vec::with_capacity(self.inner.len());
        for (index, leg_enc) in self.inner.iter().enumerate() {
            let leg = decrypt_as_sender_or_receiver(leg_enc, &keys.inner)
                .map_err(|e| leg_error(index, e))?;
            legs.push(leg.map(|(leg, role)| SettlementLeg::from_native(leg, role)));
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
    ///     {
    ///         affirmationKey: accountKeys.publicKeys().accountPublicKey(),
    ///         maxAmount: largestSupply,
    ///     });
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
                .map_err(|e| leg_error(index, e))?;
            legs.push(leg);
        }

        Ok(SettlementLegs { legs })
    }
}

/// A collection of decrypted (or partially decrypted) settlement legs.
///
/// This type represents the result of attempting to decrypt multiple legs. `getLeg(i)` is the
/// decrypted leg, or `undefined` for a leg the keys couldn't decrypt (not a party to it).
///
/// # Example
/// ```javascript
/// const decryptedLegs = encryptedLegs.tryDecrypt(accountKeys);
/// for (let i = 0; i < decryptedLegs.legCount(); i++) {
///     const leg = decryptedLegs.getLeg(i);
///     if (leg) {
///         console.log(`Leg ${i}:`);
///         console.log('  Sender:', leg.sender?.toHex() ?? '(hidden)');
///         console.log('  Receiver:', leg.receiver?.toHex() ?? '(hidden)');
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
    /// The total number of legs, decrypted or not.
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
    /// The decrypted leg, or `undefined` if the leg wasn't decrypted or `index` is not less than
    /// `legCount()`.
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
/// `toBytes()`/`toHex()` produce it and as the chain stores it, for `fromBytes` and `fromHex`,
/// and validates the payload ([`check_leg_payload`]). Hex of the bare payload (polkadot-js
/// `Bytes.toHex()`, an indexer) goes through `fromBareHex()` instead.
fn decode_leg_encrypted(bytes: &[u8]) -> WasmResult<NativeLegEncrypted> {
    let inner: NativeLegEncrypted = decode_exact_with(bytes, |_| {
        "Expected SCALE-encoded hex (compact length prefix + payload), as produced by \
         toHex(). If this hex is the bare payload (e.g. from polkadot-js Bytes.toHex() \
         or an indexer), use fromBareHex() instead."
            .to_string()
    })?;
    check_leg_payload(&inner)?;
    Ok(inner)
}

/// `DecodeFailed` unless `leg`'s payload decodes as a DART leg encryption, so a malformed leg is
/// refused when it is read, before it reaches a decrypt or a proof.
fn check_leg_payload(leg: &NativeLegEncrypted) -> WasmResult<()> {
    leg.decode()
        .map(drop)
        .map_err(|e| WasmError::decode_failed(format!("Invalid encrypted leg: {}", e)))
}

impl SettlementLegEncrypted {
    /// Decodes a leg from the hex of its bare payload, as `fromBareHex` does. For Rust callers.
    pub fn from_bare_hex(hex_str: &str) -> WasmResult<SettlementLegEncrypted> {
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
    /// The payload is validated: an invalid leg fails here with `DecodeFailed`.
    ///
    /// # Arguments
    /// * `hex` - A bare payload hex string (with or without "0x" prefix).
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
        #[wasm_bindgen(unchecked_param_type = "string")] hex: JsValue,
    ) -> Result<SettlementLegEncrypted, JsValue> {
        // Never through wasm-bindgen's `&str` glue (see `parse_string`).
        Ok(Self::from_bare_hex(&crate::convert::parse_string(
            &hex, "hex",
        )?)?)
    }

    /// Attempts to decrypt the leg using account keys.
    ///
    /// This method tries to decrypt the leg if you are the sender or receiver of the transfer.
    ///
    /// # Arguments
    /// * `keys` - The account keys to use for decryption.
    ///
    /// # Returns
    /// The decrypted leg, or `undefined` if the keys are neither its sender nor its receiver. A
    /// leg can hide the counterparty from the sender or the receiver (DART's `PartyVisibility`);
    /// the hidden side's `sender` or `receiver` is then `undefined`. A leg whose sender and
    /// receiver are both the account has the role `Sender`, and the account's encryption key as
    /// both `sender` and `receiver`, whatever it hides.
    ///
    /// # Errors
    /// * `DecodeFailed` if the leg is malformed.
    /// * `DecryptFailed` if the keys are the leg's sender or receiver but the leg doesn't decrypt.
    ///
    /// # Example
    /// ```javascript
    /// const decrypted = encryptedLeg.tryDecrypt(accountKeys);
    /// if (decrypted) {
    ///     console.log('Sender:', decrypted.sender?.toHex() ?? '(hidden)');
    ///     console.log('Receiver:', decrypted.receiver?.toHex() ?? '(hidden)');
    ///     console.log('Amount:', decrypted.amount);
    /// } else {
    ///     console.log('Not involved in this leg');
    /// }
    /// ```
    #[wasm_bindgen(js_name = tryDecrypt)]
    pub fn try_decrypt(&self, keys: &AccountKeys) -> Result<Option<SettlementLeg>, JsValue> {
        let decrypted = decrypt_as_sender_or_receiver(&self.inner, &keys.inner)?;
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
    ///     decrypted leg reports `Auditor`. A leg whose asset ID is revealed holds no mediator
    ///     entries, so its mediators decrypt it as `Auditor` either way; the chain holds their
    ///     index (the client build's `getLegMediatorIndex`).
    ///   - `maxAssetId` - The largest asset ID to search for: a `number`, an integer from 0 to
    ///     2^32 - 1, such as the largest asset ID on chain. It bounds the search for a hidden
    ///     asset ID (a leg whose asset ID is public needs none). A bound below the leg's asset
    ///     ID hides the leg, except from a mediator that passes its `affirmationKey`: the search
    ///     can't tell it from a leg of another key, so it returns `undefined`.
    ///   - `maxAmount` - The largest amount to accept, as a `BalanceLike`. It bounds the amount
    ///     search, whose time grows with the bound (up to the largest amount a leg can hold):
    ///     pass the asset's total supply.
    ///
    /// # Returns
    /// The decrypted leg, or `undefined` if `keys` can't decrypt it (not a party).
    ///
    /// # Errors
    /// * `InvalidInput` if `options` is not a plain object (such as a number or a key), a
    ///   property getter throws, `maxAssetId` is not an integer `number` from 0 to
    ///   2^32 - 1 (a string, a boolean or a `bigint` is not coerced), `maxAmount` is not a valid
    ///   balance, or `affirmationKey` is not an account public key form, such as an
    ///   `AccountPublicKeys` or an `EncryptionPublicKey`. The message names the option.
    /// * `DecodeFailed` if `affirmationKey` is not a valid key, or the leg is malformed.
    /// * `AssetMismatch` if the leg's asset ID is over `maxAssetId`, for a mediator that passes
    ///   its `affirmationKey`.
    /// * `AmountMismatch` if `keys` decrypts the leg but its amount is over `maxAmount`. One
    ///   exception: on a leg whose asset ID is public (built with a revealed asset ID; this
    ///   library never builds one), only the amount shows whether `keys` decrypts the leg, so a
    ///   leg over `maxAmount` returns `undefined`.
    /// * `DecryptFailed` if, without `maxAmount`, the amount of a leg `keys` decrypts is not a
    ///   leg amount, which a leg accepted by the chain can't cause.
    ///
    /// # Example
    /// ```javascript
    /// const encKeys = accountKeys.encryptionKeyPair();
    /// const decrypted = encryptedLeg.tryDecryptAsMediatorOrAuditor(encKeys, {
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

    /// Returns the mediator index of `affirmationKey` in this leg, without decrypting the leg.
    ///
    /// Each mediator entry of the leg is checked with `keys` for an encryption of
    /// `affirmationKey`. This works for any account, including a sender or receiver that also
    /// mediates the leg, for which `tryDecrypt` reports only the participant role.
    ///
    /// # Arguments
    /// * `keys` - The encryption key pair of the account.
    /// * `affirmationKey` - The account public key of the account, in any form the
    ///   `AccountPublicKey` constructor accepts.
    ///
    /// # Returns
    /// The index the chain records the mediator's affirmation under
    /// (`legAffirmationStatus(settlementRef, legId, Mediator(index))`), or `undefined` when the
    /// account is not a mediator of the leg. A leg whose asset ID is revealed holds no mediator
    /// entries, so it is always `undefined` there: the chain holds the index
    /// (the client build's `getLegMediatorIndex`).
    ///
    /// # Errors
    /// * Throws `InvalidInput` if `affirmationKey` is not an account public key form, such as an
    ///   `AccountPublicKeys` or an `EncryptionPublicKey`.
    /// * Throws `DecodeFailed` if the leg or `affirmationKey` cannot be decoded.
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
        keys: &EncryptionKeyPair,
        #[wasm_bindgen(js_name = affirmationKey, unchecked_param_type = "AccountPublicKeyLike")]
        affirmation_key: JsValue,
    ) -> Result<Option<u8>, JsValue> {
        let affirmation_key = parse_account_public_key(&affirmation_key)
            .map_err(|e| name_field("affirmationKey", e))?;
        // `affirmationKey` is a valid point and `keys` a valid key pair, so the leg's encoding is
        // the only thing that can fail to decode.
        let mediator = self
            .inner
            .find_mediator(&keys.inner, &affirmation_key)
            .map_err(|e| {
                WasmError::decode_failed(format!("Failed to decode encrypted leg: {}", e))
            })?;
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
    /// An account that is both the leg's sender and its receiver gets `"Sender"`: DART checks the
    /// sender first. `tryDecrypt` then gives the account's encryption key as both `sender` and
    /// `receiver`, and the receiver's proofs build for the leg too, so a receiver action is
    /// owed as well. A mediator who is also the sender gets `"Sender"` the same way.
    ///
    /// # Errors
    /// * `DecodeFailed` if the leg's payload is not a valid encrypted leg, as `tryDecrypt` throws.
    ///   Catch errors per leg when scanning indexer legs, so one malformed leg doesn't stop the
    ///   scan.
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
        Ok(role.map_or(JsValue::UNDEFINED, |role| JsValue::from_str(role.as_str())))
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
///     console.log('Sender:', leg.sender?.toHex() ?? '(hidden)');
///     console.log('Receiver:', leg.receiver?.toHex() ?? '(hidden)');
///     console.log('Asset ID:', leg.assetId);
///     console.log('Amount:', leg.amount);
/// }
///
/// // As a mediator, `roleIndex` is the index the chain records the affirmation under.
/// const mediated = encryptedLeg.tryDecryptAsMediatorOrAuditor(
///     encKeys, { affirmationKey: accountPublicKey });
/// if (mediated?.role === 'Mediator') {
///     const status = await api.query.confidentialAssets.legAffirmationStatus(
///         settlementRef, legId, { Mediator: mediated.roleIndex });
/// }
/// ```
// `role` is a getter, not a field, so its `.d.ts` type can be the `LegRole` union.
#[wasm_bindgen]
#[derive(Clone, Debug)]
pub struct SettlementLeg {
    role: Role,
    /// The caller's key index for this leg when `role` is `Mediator` or `Auditor`, otherwise
    /// `undefined`.
    ///
    /// For a mediator this is the index the chain records the mediator's affirmation under
    /// (`legAffirmationStatus(settlementRef, legId, Mediator(roleIndex))`), and the index
    /// `mediatorAffirmationProof` affirms with. It is the mediator's position in the leg's own
    /// mediator list, fixed when the settlement is created, so it does not change if the asset's
    /// mediators are updated later. For an auditor it is the index of the encryption key the
    /// leg was decrypted with, which is also what a mediator of a leg whose asset ID is revealed
    /// gets, as such a leg holds no mediator entries.
    #[wasm_bindgen(readonly, js_name = "roleIndex")]
    pub role_index: Option<u8>,
    /// The sender's encryption public key, or `undefined` when the leg hides it from the
    /// receiver decrypting it.
    #[wasm_bindgen(readonly)]
    pub sender: Option<EncryptionPublicKey>,
    /// The receiver's encryption public key, or `undefined` when the leg hides it from the
    /// sender decrypting it.
    #[wasm_bindgen(readonly)]
    pub receiver: Option<EncryptionPublicKey>,
    #[wasm_bindgen(readonly, js_name = "assetId")]
    pub asset_id: AssetId,
    #[wasm_bindgen(readonly)]
    pub amount: Balance,
    /// The leg's mediator affirmation keys, in the leg's order, when the leg was decrypted as a
    /// mediator or auditor. `None` for a sender- or receiver-decrypted leg, and for a leg whose
    /// asset ID is revealed: read it with `mediators()`.
    mediators: Option<Vec<AccountPublicKey>>,
}

impl SettlementLeg {
    pub fn from_native(leg: NativeDecryptedLeg, role: NativeLegRole) -> SettlementLeg {
        SettlementLeg {
            role: role.kind.into(),
            role_index: role.index,
            sender: leg.sender.map(EncryptionPublicKey::from_native),
            receiver: leg.receiver.map(EncryptionPublicKey::from_native),
            asset_id: leg.asset_id,
            amount: leg.amount,
            mediators: None,
        }
    }
}

#[wasm_bindgen]
impl SettlementLeg {
    /// The caller's role in the leg: `Sender`, `Receiver`, `Mediator` or `Auditor`.
    #[wasm_bindgen(getter, unchecked_return_type = "LegRole")]
    pub fn role(&self) -> String {
        self.role.as_str().to_string()
    }

    /// The leg's mediator affirmation keys, in the leg's order, when this leg was decrypted as
    /// a mediator or auditor: every mediator entry is encrypted to every asset encryption key,
    /// so either recovers the whole list.
    ///
    /// `undefined` when the leg was decrypted as its sender or receiver (the entries aren't
    /// encrypted to them), and for a leg whose asset ID is revealed: such a leg holds no
    /// mediator entries, and the chain stores their index instead.
    ///
    /// # Example
    /// ```javascript
    /// const leg = encryptedLeg.tryDecryptAsMediatorOrAuditor(encKeyPair, { affirmationKey });
    /// console.log('Mediators:', leg.mediators()?.map((key) => key.toHex()));
    /// ```
    #[wasm_bindgen(js_name = mediators, unchecked_return_type = "AccountPublicKey[] | undefined")]
    pub fn mediators(&self) -> Option<Vec<AccountPublicKey>> {
        self.mediators.clone()
    }
}

/// A zero-knowledge proof that creates a confidential settlement on-chain.
///
/// Creating a settlement proves each leg is well-formed: its encrypted leg is consistent
/// with the sender, receiver, asset and amount the settlement was built with, under the
/// asset's keys. It proves nothing about balances: that a sender holds enough is proven
/// by the sender's affirmation of each leg.
///
/// The proof is generated by `SettlementBuilder.build()` and submitted with the chain's
/// `createSettlement` extrinsic.
///
/// # Example
/// ```javascript
/// const proof = settlementBuilder.build();
/// const result = await signer.createSettlement(proof);
/// console.log('Settlement created:', result.settlementRef());
/// ```
#[wasm_bindgen]
pub struct SettlementProof {
    pub(crate) inner: NativeSettlementProof,
}

wasm_codec!(SettlementProof, inner: NativeSettlementProof, "settlement proof");

#[wasm_bindgen]
impl SettlementProof {
    /// The settlement memo's bytes, as `SettlementBuilder` was given it.
    ///
    /// # Example
    /// ```javascript
    /// const memo = proof.memo();
    /// console.log('Settlement memo:', memo);
    /// ```
    #[wasm_bindgen(js_name = memo)]
    pub fn memo(&self) -> Vec<u8> {
        self.inner.memo.to_vec()
    }

    /// The settlement memo as text: a string if its bytes are valid UTF-8, or `undefined`
    /// otherwise.
    ///
    /// # Example
    /// ```javascript
    /// const memo = proof.memoText() ?? '(binary memo)';
    /// ```
    #[wasm_bindgen(js_name = memoText)]
    pub fn memo_text(&self) -> Option<String> {
        String::from_utf8(self.inner.memo.to_vec()).ok()
    }

    /// Gets the block number of the asset curve tree root the proof was built against: the
    /// block of the asset leaf paths given to `SettlementBuilder`. Account proofs name the same
    /// value `rootBlock()`.
    ///
    /// # Example
    /// ```javascript
    /// console.log('Proof uses the asset tree at block:', proof.rootBlock());
    /// ```
    #[wasm_bindgen(js_name = rootBlock)]
    pub fn root_block(&self) -> u32 {
        self.inner.root_block
    }

    /// The number of legs in this settlement.
    #[wasm_bindgen(js_name = legCount)]
    pub fn leg_count(&self) -> usize {
        self.inner.legs.len()
    }

    /// Gets the settlement reference: `0x` + the lowercase hex of its 32 bytes. It is fixed by
    /// the proof, so it is known before the settlement is on chain: the parties of an instant
    /// settlement build their affirmations for `{ settlementRef, legId }` from it.
    ///
    /// # Example
    /// ```javascript
    /// const settlement = builder.build(submitter);
    /// const settlementRef = settlement.settlementRef();
    /// const leg = settlement.encryptedLegs().getLeg(0);
    /// ```
    #[wasm_bindgen(js_name = settlementRef, unchecked_return_type = "string")]
    pub fn settlement_ref(&self) -> JsValue {
        settlement_ref_to_js(&self.inner.settlement_ref())
    }

    /// Extracts the encrypted legs from the settlement proof.
    ///
    /// The encrypted legs contain the transfer details that can only be decrypted
    /// by the involved parties (sender, receiver, mediators, auditors).
    ///
    /// # Example
    /// ```javascript
    /// const encryptedLegs = proof.encryptedLegs();
    /// const decryptedLegs = encryptedLegs.tryDecrypt(accountKeys);
    /// ```
    #[wasm_bindgen(js_name = encryptedLegs)]
    pub fn encrypted_legs(&self) -> SettlementLegsEncrypted {
        let legs = self
            .inner
            .legs
            .iter()
            .map(|proof| proof.leg_enc().clone())
            .collect();

        SettlementLegsEncrypted { inner: legs }
    }
}

/// A settlement proof with its legs' sender and receiver affirmations, for the chain's
/// `batchedSettlement` extrinsic: creating the settlement and affirming its legs in one
/// transaction.
///
/// Built by `BatchedSettlementProofBuilder`.
#[wasm_bindgen]
#[derive(Clone)]
pub struct BatchedSettlementProof {
    pub(crate) inner: NativeBatchedSettlementProof,
}

wasm_codec!(BatchedSettlementProof, inner: NativeBatchedSettlementProof, "batched settlement proof");

#[wasm_bindgen]
impl BatchedSettlementProof {
    /// The settlement proof inside the batch.
    #[wasm_bindgen(js_name = settlement)]
    pub fn settlement(&self) -> SettlementProof {
        SettlementProof {
            inner: self.inner.settlement.clone(),
        }
    }
}

/// Builds a `BatchedSettlementProof` for `settlement`: add each leg's sender and receiver
/// affirmations with `addSenderAffirmation` / `addReceiverAffirmation`, then `build()`.
///
/// Each affirmation is placed by its leg reference, as `InstantSettlementProofBuilder` places
/// its proofs, and must have been built for the transaction's context (its `submitter`). The
/// settlement proof itself must also have been built with `build(submitter)` for the same
/// submitter, as the chain checks it under the batch's context.
#[wasm_bindgen]
pub struct BatchedSettlementProofBuilder {
    settlement: NativeSettlementProof,
    legs: Vec<NativeBatchedSettlementLegAffirmations>,
}

impl BatchedSettlementProofBuilder {
    /// The leg ID and the affirmations of the leg `leg_ref`, if it is a leg of this settlement.
    /// Otherwise `InvalidInput`.
    fn leg_mut(
        &mut self,
        leg_ref: &LegRef,
    ) -> WasmResult<(usize, &mut NativeBatchedSettlementLegAffirmations)> {
        let settlement_ref = self.settlement.settlement_ref();
        if leg_ref.settlement != settlement_ref {
            return Err(WasmError::invalid_input(format!(
                "The proof is for leg {} of settlement {}, not a leg of settlement {}",
                leg_ref.leg_id,
                hex_encode(&leg_ref.settlement.0),
                hex_encode(&settlement_ref.0)
            )));
        }
        let leg = usize::from(leg_ref.leg_id);
        let leg_count = self.legs.len();
        let entry = self.legs.get_mut(leg).ok_or_else(|| {
            WasmError::invalid_input(format!(
                "The proof is for leg {}, but the settlement has {} legs",
                leg, leg_count
            ))
        })?;
        Ok((leg, entry))
    }
}

#[wasm_bindgen]
impl BatchedSettlementProofBuilder {
    /// Starts a batch for `settlement`. The builder keeps a copy: `settlement` stays usable.
    #[wasm_bindgen(constructor)]
    pub fn new(settlement: &SettlementProof) -> BatchedSettlementProofBuilder {
        BatchedSettlementProofBuilder {
            settlement: settlement.inner.clone(),
            legs: vec![
                NativeBatchedSettlementLegAffirmations {
                    sender: None,
                    receiver: None,
                };
                settlement.inner.legs.len()
            ],
        }
    }

    /// Adds a leg's sender affirmation. The leg is the one the proof is for (its `legRef()`).
    ///
    /// # Errors
    /// * `InvalidInput` if the proof is for a leg of another settlement or one this settlement
    ///   doesn't have, or the leg's sender affirmation is already added.
    #[wasm_bindgen(js_name = addSenderAffirmation)]
    pub fn add_sender_affirmation(&mut self, proof: &SenderAffirmationProof) -> WasmResult<()> {
        let (leg, entry) = self.leg_mut(&proof.inner.leg_ref)?;
        instant::add_party(&mut entry.sender, &proof.inner, leg, "sender")
    }

    /// Adds a leg's receiver affirmation. The leg is the one the proof is for (its `legRef()`).
    ///
    /// # Errors
    /// * `InvalidInput` if the proof is for a leg of another settlement or one this settlement
    ///   doesn't have, or the leg's receiver affirmation is already added.
    #[wasm_bindgen(js_name = addReceiverAffirmation)]
    pub fn add_receiver_affirmation(&mut self, proof: &ReceiverAffirmationProof) -> WasmResult<()> {
        let (leg, entry) = self.leg_mut(&proof.inner.leg_ref)?;
        instant::add_party(&mut entry.receiver, &proof.inner, leg, "receiver")
    }

    /// Builds the `BatchedSettlementProof` with every leg's affirmations added so far. The
    /// builder is not consumed.
    #[wasm_bindgen(js_name = build)]
    pub fn build(&self) -> BatchedSettlementProof {
        let leg_affirmations = bounded_collections::BoundedVec::truncate_from(self.legs.clone());
        BatchedSettlementProof {
            inner: NativeBatchedSettlementProof {
                settlement: self.settlement.clone(),
                leg_affirmations,
            },
        }
    }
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
    /// Parses `{ affirmationKey?, maxAssetId?, maxAmount? }`, a [`PlainObject`]: `null` or
    /// `undefined`, for the object or a field, means absent. A number or a key in place of the
    /// object is `InvalidInput`, not read as no options at all.
    ///
    /// `affirmationKey` is parsed with [`parse_account_public_key`] (an `AccountPublicKey`, not
    /// consumed, a hex string, a `Uint8Array`, an `ArrayBuffer` or a `Codec`; an
    /// `AccountPublicKeys` or an `EncryptionPublicKey`, the same encoded length, is
    /// `InvalidInput`).
    fn parse(options: Option<JsValue>) -> WasmResult<DecryptOptions> {
        let Some(options) = PlainObject::parse_optional(
            options,
            "options",
            "{ affirmationKey?, maxAssetId?, maxAmount? }",
        )?
        else {
            return Ok(DecryptOptions::default());
        };
        let affirmation_key = options
            .optional("affirmationKey", parse_account_public_key)?
            .map(AccountPublicKey::from_native);
        let max_asset_id = options.optional("maxAssetId", |v| parse_u32(v, "maxAssetId"))?;
        let max_amount = options.optional("maxAmount", |v| parse_balance(v, "maxAmount"))?;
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
        let Some((decrypted_leg, role)) = decrypted else {
            return Ok(None);
        };
        let mediators = crate::core::decrypt::mediator_affirmation_keys(
            leg,
            &keys.inner,
            self.affirmation_key.as_ref().map(|k| &k.inner),
            &role,
        )?;
        let mut settlement_leg = SettlementLeg::from_native(decrypted_leg.into(), role);
        settlement_leg.mediators = mediators.map(|keys| {
            keys.into_iter()
                .map(AccountPublicKey::from_native)
                .collect()
        });
        Ok(Some(settlement_leg))
    }
}

/// `e`, raised for the leg at `index`, with its message prefixed `Leg {index}: `.
fn leg_error(index: usize, e: WasmError) -> WasmError {
    WasmError::new(e.code, format!("Leg {}: {}", index, e.message))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{dart_error, object};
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
        let message = empty
            .err()
            .and_then(|e| e.dyn_into::<js_sys::Error>().ok())
            .map(|e| String::from(e.message()))
            .unwrap_or_default();
        assert!(
            message.starts_with("Failed to decode asset keys from Uint8Array: "),
            "{message}"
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
        assert_eq!(as_auditor.role(), "Auditor");
        assert_eq!(as_auditor.amount, 100);

        let affirmation_key: JsValue = mediator.public_keys().account_public_key().into();
        let as_mediator = leg
            .try_decrypt_as_mediator_or_auditor(
                &enc,
                options(&[("affirmationKey", affirmation_key)]),
            )
            .unwrap()
            .unwrap();
        assert_eq!(as_mediator.role(), "Mediator");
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
        assert_eq!(first_leg.role(), "Mediator");
        assert_eq!(second_leg.role(), "Mediator");

        // Each mediator gets its own index, and together they cover the leg's two slots.
        let mut indexes = [first_leg.role_index, second_leg.role_index];
        indexes.sort();
        assert_eq!(indexes, [Some(0), Some(1)]);
    }

    #[wasm_bindgen_test]
    fn mediators_list_is_the_legs_mediators_for_mediator_and_auditor() {
        let sender = new_keys();
        let first = new_keys();
        let second = new_keys();
        let leg = encrypt_leg(
            &sender,
            &new_keys(),
            &asset_with_mediators(&[&first, &second]),
            100,
        );
        // The leg's order is the asset's mediator set order (by key bytes), not the order above.
        let mut expected: Vec<String> = [&first, &second]
            .iter()
            .map(|mediator| mediator.public_keys().account_public_key().to_hex())
            .collect();
        expected.sort();
        let hexes = |leg: &SettlementLeg| {
            leg.mediators()
                .map(|keys| keys.iter().map(|key| key.to_hex()).collect::<Vec<_>>())
        };

        // As a mediator, and as an auditor (the same key without its affirmation key).
        assert_eq!(
            hexes(&decrypt_as_mediator(&leg, &second)),
            Some(expected.clone())
        );
        let as_auditor = leg
            .try_decrypt_as_mediator_or_auditor(&first.encryption_key_pair(), None)
            .unwrap()
            .unwrap();
        assert_eq!(as_auditor.role(), "Auditor");
        assert_eq!(hexes(&as_auditor), Some(expected));

        // As the sender there is no mediator list.
        let as_sender = leg.try_decrypt(&sender).unwrap().unwrap();
        assert!(as_sender.mediators().is_none());

        // A revealed-asset leg holds no mediator entries.
        let revealed = encrypt_revealed_leg(&asset_with_mediators(&[&first, &second]), 100);
        assert!(decrypt_as_mediator(&revealed, &first).mediators().is_none());
    }

    #[wasm_bindgen_test]
    fn sender_and_receiver_have_no_role_index() {
        let sender = new_keys();
        let receiver = new_keys();
        let mediator = new_keys();
        let leg = encrypt_leg(&sender, &receiver, &asset_with_mediator(&mediator), 100);

        let as_sender = leg.try_decrypt(&sender).unwrap().unwrap();
        assert_eq!(as_sender.role(), "Sender");
        assert_eq!(as_sender.role_index, None);

        let as_receiver = leg.try_decrypt(&receiver).unwrap().unwrap();
        assert_eq!(as_receiver.role(), "Receiver");
        assert_eq!(as_receiver.role_index, None);
    }

    /// A leg can hide the counterparty from its sender or receiver. Each still decrypts it, with
    /// the hidden key `undefined`, alone and through `SettlementLegsEncrypted.tryDecrypt`.
    #[wasm_bindgen_test]
    fn parties_decrypt_legs_that_hide_the_counterparty() {
        use polymesh_dart::PartyVisibility::*;
        let sender = new_keys();
        let receiver = new_keys();
        let asset = asset_with_mediator(&new_keys());
        let key = |keys: &AccountKeys| Some(keys.inner.public_keys().enc);
        let leg_key = |key: &Option<EncryptionPublicKey>| key.map(|k| k.inner);
        let cases = [(FullVisibility, true, true), (NoVisibility, false, false)];
        for (visibility, sender_sees_receiver, receiver_sees_sender) in cases {
            let builder = LegBuilder::new(
                &sender.public_keys(),
                &receiver.public_keys(),
                &asset,
                JsValue::from_f64(100.0).unchecked_into(),
            )
            .unwrap();
            let mut native = builder.to_native();
            native.config.visibility = visibility;
            let inner = native
                .encrypt::<_, polymesh_dart::PolymeshLimits>(&mut rand::rngs::OsRng)
                .unwrap()
                .leg_enc()
                .unwrap();
            let leg = SettlementLegEncrypted { inner };

            let as_sender = leg.try_decrypt(&sender).unwrap().unwrap();
            assert_eq!(leg_key(&as_sender.sender), key(&sender));
            let expected = if sender_sees_receiver {
                key(&receiver)
            } else {
                None
            };
            assert_eq!(leg_key(&as_sender.receiver), expected, "{:?}", visibility);
            assert_eq!(as_sender.amount, 100);

            let as_receiver = leg.try_decrypt(&receiver).unwrap().unwrap();
            assert_eq!(leg_key(&as_receiver.receiver), key(&receiver));
            let expected = if receiver_sees_sender {
                key(&sender)
            } else {
                None
            };
            assert_eq!(leg_key(&as_receiver.sender), expected, "{:?}", visibility);

            let legs = SettlementLegsEncrypted {
                inner: vec![leg.inner.clone()],
            };
            let decrypted = legs.try_decrypt(&receiver).unwrap();
            let first = decrypted.get_leg(JsValue::from(0)).unwrap().unwrap();
            assert_eq!(leg_fields(&first), leg_fields(&as_receiver));
            assert!(leg.try_decrypt(&new_keys()).unwrap().is_none());
        }
    }

    /// A malformed leg throws `DecodeFailed`: from `tryDecrypt`, alone and through
    /// `SettlementLegsEncrypted.tryDecrypt` with the leg's index in the message, and when a list
    /// of legs holding it is read.
    #[wasm_bindgen_test]
    fn investor_decrypt_of_a_malformed_leg_throws() {
        let bytes = codec::Encode::encode(&vec![0xffu8; 40]);
        let malformed: NativeLegEncrypted = codec::Decode::decode(&mut &bytes[..]).unwrap();
        let keys = new_keys();
        let leg = SettlementLegEncrypted {
            inner: malformed.clone(),
        };
        assert_eq!(
            dart_error(leg.try_decrypt(&keys).unwrap_err()).0,
            "DecodeFailed"
        );
        let legs = SettlementLegsEncrypted {
            inner: vec![malformed],
        };
        let (code, message) = dart_error(legs.try_decrypt(&keys).err().unwrap());
        assert_eq!(code, "DecodeFailed");
        assert!(message.starts_with("Leg 0: "), "{}", message);
        // Reading the legs refuses it before any decrypt, with the leg's index.
        let err = SettlementLegsEncrypted::from_bytes(&legs.inner.encode())
            .err()
            .unwrap();
        assert_eq!(err.code, crate::ErrorCode::DecodeFailed);
        assert!(err.message.starts_with("Leg 0: "), "{}", err.message);
    }

    /// The fields of a decrypted `SettlementLeg` are readonly getters: assigning one, whatever the
    /// value, changes nothing.
    #[wasm_bindgen_test]
    fn settlement_leg_role_is_readonly() {
        let sender = new_keys();
        let leg = encrypt_leg(&sender, &new_keys(), &asset_with_mediator(&new_keys()), 100);
        let decrypted: SettlementLeg = leg.try_decrypt(&sender).unwrap().unwrap();
        let other_key: JsValue = decrypted.receiver.into();
        let decrypted = JsValue::from(decrypted);
        // `role` is a getter giving the role's name.
        let role = JsValue::from_str("role");
        assert_eq!(js_sys::Reflect::get(&decrypted, &role).unwrap(), "Sender");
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
                    mediator.public_keys().account_public_key().into(),
                )
                .unwrap();
            assert!(index.is_some());
            assert_eq!(index, decrypt_as_mediator(&leg, mediator).role_index);
        }

        let index = leg
            .mediator_index(
                &other.encryption_key_pair(),
                other.public_keys().account_public_key().into(),
            )
            .unwrap();
        assert_eq!(index, None);

        // The affirmation key may be any account public key form, such as hex; the keys of
        // another class are `InvalidInput` naming the argument.
        let hex = JsValue::from_str(&first.public_keys().account_public_key().to_hex());
        let index = leg
            .mediator_index(&first.encryption_key_pair(), hex)
            .unwrap();
        assert_eq!(index, decrypt_as_mediator(&leg, &first).role_index);
        let err = leg
            .mediator_index(&first.encryption_key_pair(), first.public_keys().into())
            .unwrap_err();
        let (code, message) = dart_error(err);
        assert_eq!(code, "InvalidInput");
        assert!(message.starts_with("Invalid affirmationKey: "), "{message}");
    }

    #[wasm_bindgen_test]
    fn mediator_index_of_sender_that_mediates() {
        let sender = new_keys();
        let leg = encrypt_leg(&sender, &new_keys(), &asset_with_mediator(&sender), 100);

        assert_eq!(leg.try_decrypt(&sender).unwrap().unwrap().role(), "Sender");
        let index = leg
            .mediator_index(
                &sender.encryption_key_pair(),
                sender.public_keys().account_public_key().into(),
            )
            .unwrap();
        assert_eq!(index, Some(0));
    }

    /// A leg of `amount` of `asset` with its asset ID revealed, which `LegBuilder` doesn't build.
    fn encrypt_revealed_leg(asset: &AssetState, amount: u64) -> SettlementLegEncrypted {
        let mut leg = LegBuilder::new(
            &new_keys().public_keys(),
            &new_keys().public_keys(),
            asset,
            JsValue::from_f64(amount as f64).unchecked_into(),
        )
        .unwrap()
        .to_native();
        leg.config.reveal_asset_id = true;
        let inner = leg
            .encrypt::<_, polymesh_dart::PolymeshLimits>(&mut rand::rngs::OsRng)
            .unwrap()
            .leg_enc()
            .unwrap();
        SettlementLegEncrypted { inner }
    }

    fn some_leg_ref() -> JsValue {
        object(&[
            (
                "settlementRef",
                JsValue::from_str(&format!("0x{}", "11".repeat(32))),
            ),
            ("legId", JsValue::from(0)),
        ])
    }

    /// `{ assetId, amount? }`.
    fn leg_check(asset_id: u32, amount: Option<u64>) -> JsValue {
        let mut fields = vec![("assetId", JsValue::from(asset_id))];
        if let Some(amount) = amount {
            fields.push(("amount", bigint(amount)));
        }
        object(&fields)
    }

    /// Each mediator of a leg whose asset ID is revealed affirms at its `AssetState.mediatorIndex`,
    /// with and without a `submitter` and an amount to check: the proof is DART's revealed kind,
    /// carries the index and verifies against the mediator key at that index only.
    #[wasm_bindgen_test]
    fn revealed_asset_mediator_affirmation_verifies_at_its_index() {
        let first = new_keys();
        let second = new_keys();
        let asset = asset_with_mediators(&[&first, &second]);
        let leg = encrypt_revealed_leg(&asset, 100);
        let mediators: Vec<_> = asset.inner.keys.mediators.iter().cloned().collect();
        let submitter = [5u8; 32];

        for mediator in [&first, &second] {
            let index = asset
                .mediator_index(mediator.public_keys().account_public_key().into())
                .unwrap()
                .unwrap();
            assert_eq!(mediators[index as usize], mediator.inner.acct.public);
            let other = &mediators[1 - index as usize];
            for (amount, submitter) in [(None, None), (Some(100), Some(submitter))] {
                for accept in [true, false] {
                    let proof = mediator
                        .revealed_asset_mediator_affirmation_proof(
                            some_leg_ref(),
                            &leg,
                            JsValue::from(index),
                            JsValue::from(accept),
                            leg_check(7, amount),
                            submitter.map(|s| JsValue::from_str(&format!("0x{}", hex::encode(s)))),
                        )
                        .unwrap();
                    assert!(proof.inner.is_asset_id_revealed());
                    assert_eq!((proof.inner.key_index, proof.inner.accept), (index, accept));
                    let ctx = submitter.map_or_else(Vec::new, |a| {
                        crate::core::proof_context::ProofContext::Submitter(a).bytes()
                    });
                    let at_index = mediators[index as usize];
                    proof
                        .inner
                        .verify_with_context(&ctx, &leg.inner, |_, _| Ok(at_index))
                        .expect("the proof verifies against the mediator at its index");
                    let other_key = *other;
                    assert!(proof
                        .inner
                        .verify_with_context(&ctx, &leg.inner, |_, _| Ok(other_key))
                        .is_err());
                }
            }
        }
    }

    /// On a leg whose asset ID is hidden, `mediatorAffirmationProof` is `NotMediator` for an
    /// account that can't decrypt the leg and for an auditor that can, and builds for the
    /// mediator.
    #[wasm_bindgen_test]
    fn mediator_affirmation_of_a_non_mediator() {
        let mediator = new_keys();
        let auditor = new_keys();
        let hex = |bytes: Vec<u8>| JsValue::from_str(&format!("0x{}", hex::encode(bytes)));
        let public = mediator.public_keys();
        let keys = object(&[
            (
                "encKeys",
                js_sys::Array::of2(
                    &hex(public.encryption_public_key().to_bytes()),
                    &hex(auditor.public_keys().encryption_public_key().to_bytes()),
                )
                .into(),
            ),
            (
                "mediators",
                js_sys::Array::of1(&hex(public.account_public_key().to_bytes())).into(),
            ),
        ]);
        let asset = AssetState::new(JsValue::from(7), keys, None).unwrap();
        let leg = encrypt_leg(&new_keys(), &new_keys(), &asset, 100);
        let affirm = |keys: &AccountKeys| {
            keys.mediator_affirmation_proof(
                some_leg_ref(),
                &leg,
                JsValue::TRUE,
                leg_check(7, Some(100)),
                None,
            )
        };

        for keys in [&new_keys(), &auditor] {
            assert_eq!(dart_error(affirm(keys).err().unwrap()).0, "NotMediator");
        }
        assert!(affirm(&mediator).is_ok());
    }

    /// A leg whose asset ID is revealed holds no mediator entries: `mediatorAffirmationProof` is
    /// `NotMediator` there, `mediatorIndex` is `undefined`, and the mediator decrypts it as an
    /// `Auditor`, also with its `affirmationKey`.
    #[wasm_bindgen_test]
    fn revealed_asset_leg_has_no_mediator_entries() {
        let mediator = new_keys();
        let leg = encrypt_revealed_leg(&asset_with_mediator(&mediator), 100);
        let affirmation_key: JsValue = mediator.public_keys().account_public_key().into();

        let err = mediator
            .mediator_affirmation_proof(
                some_leg_ref(),
                &leg,
                JsValue::TRUE,
                leg_check(7, None),
                None,
            )
            .err()
            .unwrap();
        assert_eq!(dart_error(err).0, "NotMediator");
        assert_eq!(
            leg.mediator_index(&mediator.encryption_key_pair(), affirmation_key.clone())
                .unwrap(),
            None
        );
        let decrypted = leg
            .try_decrypt_as_mediator_or_auditor(
                &mediator.encryption_key_pair(),
                options(&[("affirmationKey", affirmation_key)]),
            )
            .unwrap()
            .unwrap();
        assert_eq!(decrypted.role(), "Auditor");
    }

    /// `revealedAssetMediatorAffirmationProof` checks the leg's public asset ID, and an amount
    /// only under the account's key, a stranger's largest amount included. A hidden asset ID is
    /// `InvalidInput`, and so is a `mediatorIndex` over 255. The account itself is the chain's to
    /// check.
    #[wasm_bindgen_test]
    fn revealed_asset_mediator_affirmation_checks() {
        let mediator = new_keys();
        let stranger = new_keys();
        let asset = asset_with_mediator(&mediator);
        let leg = encrypt_revealed_leg(&asset, 100);
        let build = |keys: &AccountKeys, leg: &SettlementLegEncrypted, index: JsValue, check| {
            keys.revealed_asset_mediator_affirmation_proof(
                some_leg_ref(),
                leg,
                index,
                JsValue::TRUE,
                check,
                None,
            )
        };
        let code =
            |result: Result<MediatorAffirmationProof, JsValue>| dart_error(result.err().unwrap()).0;

        let check = leg_check;
        let zero = || JsValue::from(0);
        assert_eq!(
            code(build(&mediator, &leg, zero(), check(8, None))),
            "AssetMismatch"
        );
        for amount in [99, 101] {
            assert_eq!(
                code(build(&mediator, &leg, zero(), check(7, Some(amount)))),
                "AmountMismatch",
                "amount {amount}"
            );
        }
        for amount in [100, polymesh_dart::MAX_BALANCE] {
            assert_eq!(
                code(build(&stranger, &leg, zero(), check(7, Some(amount)))),
                "AmountMismatch",
                "amount {amount}"
            );
        }
        let hidden = encrypt_leg(&new_keys(), &new_keys(), &asset, 100);
        assert_eq!(
            code(build(&mediator, &hidden, zero(), check(7, None))),
            "InvalidInput"
        );
        let (code, message) = dart_error(
            build(&mediator, &leg, JsValue::from(256), check(7, None))
                .err()
                .unwrap(),
        );
        assert_eq!(code, "InvalidInput");
        assert!(message.starts_with("Invalid mediatorIndex: "), "{message}");

        // Without an amount the leg isn't decrypted, so a stranger's proof builds, and fails
        // against the mediator's key.
        let proof = build(&stranger, &leg, zero(), check(7, None)).unwrap();
        let mediator_key = *asset.inner.keys.mediators.iter().next().unwrap();
        assert!(proof
            .inner
            .verify_with_context(&[], &leg.inner, |_, _| Ok(mediator_key))
            .is_err());
    }

    /// `AssetState.mediatorIndex` is each mediator's position in the asset's mediator set, and
    /// `undefined` for another account.
    #[wasm_bindgen_test]
    fn asset_state_mediator_index() {
        let first = new_keys();
        let second = new_keys();
        let asset = asset_with_mediators(&[&first, &second]);
        let index = |keys: &AccountKeys| {
            asset
                .mediator_index(keys.public_keys().account_public_key().into())
                .unwrap()
        };
        let mut indexes = [index(&first), index(&second)];
        indexes.sort();
        assert_eq!(indexes, [Some(0), Some(1)]);
        assert_eq!(index(&new_keys()), None);

        let hex = JsValue::from_str(&first.public_keys().account_public_key().to_hex());
        assert_eq!(asset.mediator_index(hex).unwrap(), index(&first));
        let (code, message) = dart_error(
            asset
                .mediator_index(first.public_keys().into())
                .unwrap_err(),
        );
        assert_eq!(code, "InvalidInput");
        assert!(message.starts_with("Invalid affirmationKey: "), "{message}");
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
            leg.try_decrypt(&sender).unwrap().unwrap().role()
        );
        assert_eq!(
            role(&receiver).unwrap(),
            leg.try_decrypt(&receiver).unwrap().unwrap().role()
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
        assert_eq!(dart_error(err).0, "DecodeFailed");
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
        let code = |err: JsValue| dart_error(err).0;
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
        assert_eq!(decrypt_as_mediator(&leg, &mediator).role(), "Mediator");
    }

    /// A revoked `Proxy` (on which `Array.isArray` throws) is `InvalidInput`, and the identity
    /// point `DecodeFailed`, each with the `Invalid affirmationKey:` prefix.
    #[wasm_bindgen_test]
    fn affirmation_key_rejects_revoked_proxy_and_identity() {
        let mediator = new_keys();
        let leg = encrypted_leg(&mediator, 100);
        let enc = mediator.encryption_key_pair();
        let revoked = js_sys::Function::new_no_args(
            "const r = Proxy.revocable({}, {}); r.revoke(); return r.proxy;",
        )
        .call0(&JsValue::NULL)
        .unwrap();
        let (code, message) = dart_error(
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
        assert_eq!(dart_error(err).0, "InvalidInput");

        let zero = JsValue::from(js_sys::Uint8Array::new_with_length(32));
        let (code, message) = dart_error(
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
        assert_eq!(decrypt_as_mediator(&leg, &mediator).role(), "Mediator");
    }

    /// `memo` returns the memo's bytes; `memoText` returns them only if they are UTF-8.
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
        assert_eq!(text.memo(), b"0x12".to_vec());
        assert_eq!(text.memo_text().as_deref(), Some("0x12"));
        let binary = proof(&[0xff, 0x00]);
        assert_eq!(binary.memo(), vec![0xff, 0x00]);
        assert_eq!(binary.memo_text(), None);
        // A memo with trailing bytes after the proof is rejected with `TrailingBytes`.
        let mut padded = text.to_bytes();
        padded.push(0);
        let err = SettlementProof::from_bytes(&padded).err().unwrap();
        assert_eq!(err.code, crate::ErrorCode::TrailingBytes);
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
        Some(object(fields))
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
            leg.role(),
            leg.role_index,
            leg.sender.map(|k| k.to_bytes()),
            leg.receiver.map(|k| k.to_bytes()),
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
            assert_eq!(decrypted.role(), "Auditor");
            assert_eq!((decrypted.asset_id, decrypted.amount), (7, 100));
            let all = legs
                .try_decrypt_as_mediator_or_auditor(&enc, options)
                .unwrap();
            assert_eq!(
                all.get_leg(JsValue::from(0)).unwrap().unwrap().role(),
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
        assert_eq!(decrypted.role(), "Mediator");
        assert_eq!(decrypted.role_index, Some(0));
        assert_eq!(decrypted.amount, 100);
        let all = legs
            .try_decrypt_as_mediator_or_auditor(&enc, all_fields)
            .unwrap();
        assert_eq!(
            all.get_leg(JsValue::from(0)).unwrap().unwrap().role(),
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
            let (code, message) = dart_error(
                leg.try_decrypt_as_mediator_or_auditor(&enc, options.clone())
                    .err()
                    .unwrap(),
            );
            assert_eq!(code, "InvalidInput", "{message}");
            assert!(message.starts_with(prefix), "{message}");
            let (code, message) = dart_error(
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

        // The options must be a plain object: a number or a key, among others, is rejected rather
        // than read as no options.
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
            invalid(Some(bad), "Invalid options: ");
        }

        // A throwing getter, a throwing `Proxy` trap and a revoked `Proxy` are `InvalidInput`,
        // and leave the leg and the legs usable.
        invalid(
            Some(js_eval(
                "return { get maxAmount() { throw new Error('getter'); } };",
            )),
            "Invalid options: ",
        );
        for bad in [
            js_eval("return new Proxy({}, { get() { throw new Error('trap'); } });"),
            js_eval("const r = Proxy.revocable({}, {}); r.revoke(); return r.proxy;"),
        ] {
            invalid(Some(bad), "Invalid options: ");
        }
        assert_eq!(
            leg.try_decrypt_as_mediator_or_auditor(&enc, None)
                .unwrap()
                .unwrap()
                .amount,
            100
        );
        assert!(legs.try_decrypt_as_mediator_or_auditor(&enc, None).is_ok());
        assert_eq!(decrypt_as_mediator(&leg, &mediator).role(), "Mediator");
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
                options(&[
                    ("affirmationKey", account_key.clone()),
                    ("maxAssetId", JsValue::from_f64(6.0)),
                ]),
                "AssetMismatch",
                0,
            ),
        ];
        for (options, expected, index) in errors {
            let (leg_code, leg_message) = dart_error(
                encrypted[index]
                    .try_decrypt_as_mediator_or_auditor(&enc, options.clone())
                    .err()
                    .unwrap(),
            );
            let (code, message) = dart_error(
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
                options(&[
                    ("affirmationKey", account_key.clone()),
                    ("maxAssetId", JsValue::from_f64(6.0)),
                ]),
                "AssetMismatch",
            ),
            (
                options(&[
                    ("affirmationKey", account_key.clone()),
                    ("maxAssetId", JsValue::from_f64(0.0)),
                    ("maxAmount", bigint(1000)),
                ]),
                "AssetMismatch",
            ),
        ];
        // Without its affirmation key the mediator is an auditor, whose search can't tell an asset
        // ID over maxAssetId from another key's leg: `undefined`.
        let as_auditor = options(&[("maxAssetId", JsValue::from_f64(6.0))]);
        assert!(leg
            .try_decrypt_as_mediator_or_auditor(&enc, as_auditor)
            .unwrap()
            .is_none());
        for (options, expected) in cases {
            // A party to the leg whose bound the leg exceeds: an error, not `undefined`.
            let (code, message) = dart_error(
                leg.try_decrypt_as_mediator_or_auditor(&enc, options.clone())
                    .err()
                    .unwrap(),
            );
            assert_eq!(code, expected, "{message}");
            let (code, message) = dart_error(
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
        let root: AssetTreeRoot = wasm_path_and_root.root().unwrap();
        let block_number = wasm_path_and_root.root_block();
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
            let (code, message) = dart_error(builder.build(None).err().unwrap());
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
        assert_eq!(proof.leg_count(), 1);
    }
}
