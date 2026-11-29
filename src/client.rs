use crate::{ErrorCode, WasmError};
use futures_util::StreamExt;
use js_sys::Uint8Array;

use crate::polymesh_api::{Api, ChainApi};
use codec::Encode;
use polymesh_api_client::DefaultSigner;
use std::collections::BTreeMap;

use polymesh_dart::curve_tree::{
    CompressedCurveTreeRoot, CurveTreeConfig, CurveTreeParameters, ValidateCurveTreeRoot,
};
use polymesh_dart::{
    AssetKeysLookup as NativeAssetKeysLookup, AssetState as NativeAssetState, BlockNumber,
    LeafIndex,
};
use wasm_bindgen::prelude::*;

use crate::convert::{
    did_to_js, parse_bool, parse_optional_u32, parse_settlement_ref, parse_string, parse_u32,
    parse_u64, submitter_context,
};
use crate::core::codec::{decode_exact, decode_exact_with};
use crate::curve_tree::{AccountLeafPathAndRoot, AssetLeafPathAndRoot, FeeAccountLeafPathAndRoot};
use crate::keys::check_asset_keys;
use crate::keys::AccountPublicKey;
use crate::{AssetState, BytesLike, InstantSettlementProof, SettlementLegsEncrypted, WasmResult};

mod curve_tree;
mod results;
pub mod signer;
mod submit;

pub use results::*;
pub use signer::*;

/// Re-decodes `value` as a type with the same SCALE encoding. The target must decode all of the
/// value's bytes: a value with bytes left over (such as a chain struct with more fields than the
/// native type) has a different encoding, and fails like one that doesn't decode. The error is
/// `DecodeFailed` (or `TrailingBytes`) with the cause, `The two types don't have compatible SCALE
/// encoding: ...`.
fn reencode<T1: Encode, T2: codec::Decode>(value: &T1) -> WasmResult<T2> {
    decode_exact_with(&value.encode(), |cause| {
        format!(
            "The two types don't have compatible SCALE encoding: {}",
            cause
        )
    })
}

/// The signer of `newSigner`'s `seed`: a seed phrase, a private key or a derivation path. One
/// that doesn't parse is a local failure of the caller's input, `InvalidInput`, not `Chain`.
///
/// The message leaves out the parser's error, which can quote the seed (sp-core's
/// `InvalidCharacterInfo` holds the whole string), as `fromSecretKeyHex` leaves out the hex
/// decoder's.
fn signer_from_seed(seed: &str) -> WasmResult<DefaultSigner> {
    DefaultSigner::from_string(seed, None).map_err(|_| {
        WasmError::invalid_input(
            "Failed to create signer: not a seed phrase, a private key or a derivation path",
        )
    })
}

/// Converts a value read from the chain to its native type, which has the same SCALE encoding.
/// A chain value that doesn't convert is bad data from the node: `DecodeFailed`.
pub(crate) fn from_chain<T1: Encode, T2: codec::Decode>(value: &T1) -> WasmResult<T2> {
    reencode(value).map_err(|e| WasmError::decode_failed(e.message))
}

/// Converts a native value to the chain's type, which has the same SCALE encoding. The crate's own
/// values always convert, so a failure is a bug: `Internal`.
pub(crate) fn to_chain<T1: Encode, T2: codec::Decode>(value: &T1) -> WasmResult<T2> {
    reencode(value).map_err(|e| WasmError::internal(e.message))
}

impl From<polymesh_api_client::IdentityId> for crate::IdentityId {
    fn from(did: polymesh_api_client::IdentityId) -> Self {
        Self(did.0)
    }
}

impl From<crate::IdentityId> for polymesh_api_client::IdentityId {
    fn from(did: crate::IdentityId) -> Self {
        Self(did.0)
    }
}

/// The error of a curve-tree read from the chain, with the call's context before its message.
///
/// The walk runs in DART, which converts its own errors with `From<polymesh_dart::Error>`, the
/// conversion that makes them `ProofFailed` elsewhere. Here no proof is involved: a DART error
/// means the chain's tree lacks a root, node or leaf the walk needs, so it is `Chain`, as a failed
/// query is. A chain value that doesn't convert keeps `DecodeFailed`.
fn tree_read_error(context: &'static str) -> impl Fn(WasmError) -> WasmError {
    move |e| {
        let e = e.with_context(context);
        match e.code {
            ErrorCode::ProofFailed => WasmError::chain(e.message),
            _ => e,
        }
    }
}

/// The block of a tree's last root update, for a read with no block number. A tree with no root
/// yet (nothing inserted) has the default last update, block 0, and a read there would read the
/// genesis state: that is `Chain` `The {tree} curve tree has no root yet`.
fn last_root_update(block_number: u32, tree: &str) -> WasmResult<u32> {
    if block_number == 0 {
        return Err(WasmError::chain(format!(
            "The {} curve tree has no root yet",
            tree
        )));
    }
    Ok(block_number)
}

/// The legs read for a settlement, given its `SettlementLegCount`, both read at one block.
///
/// The legs are returned only when their number is the count, or when there is no count and no
/// legs (an unknown, or finalized, settlement). Otherwise the result is `Chain`:
/// - a count with no legs means the chain has pruned them: `settlement legs pruned`;
/// - fewer legs than the count: `settlement legs incomplete`;
/// - more legs than the count: `settlement legs exceed the leg count`;
/// - legs with no count: `settlement legs without a leg count`.
///
/// Polymesh v8.2.1 never leaves a block in any of these states, so each means a corrupt read.
pub(crate) fn legs_or_pruned<T>(count: Option<u32>, legs: Vec<T>) -> WasmResult<Vec<T>> {
    let Some(count) = count else {
        return if legs.is_empty() {
            Ok(legs)
        } else {
            Err(WasmError::chain("settlement legs without a leg count"))
        };
    };
    // A count that doesn't fit a `usize` is more than any `Vec` holds.
    let count = usize::try_from(count).unwrap_or(usize::MAX);
    if count > 0 && legs.is_empty() {
        Err(WasmError::chain("settlement legs pruned"))
    } else if legs.len() < count {
        Err(WasmError::chain("settlement legs incomplete"))
    } else if legs.len() > count {
        Err(WasmError::chain("settlement legs exceed the leg count"))
    } else {
        Ok(legs)
    }
}

/// The bytes `getAccountTreeRoot` and `getAssetTreeRoot` return for a curve-tree root storage
/// value: the SCALE-encoded root alone. The storage value is a `TimestampedTreeRoot`, the root
/// followed by its `CurveTreeTimestamp`, which `setRoot` doesn't take.
pub(crate) fn tree_root_bytes<R: Encode>(
    value: &crate::polymesh_api::types::pallet_confidential_assets::curve_tree::TimestampedTreeRoot<
        R,
    >,
) -> Vec<u8> {
    value.root.encode()
}

/// A client connection to a Polymesh node.
///
/// This is the main entry point for interacting with the Polymesh blockchain and the DART
/// confidential asset system. It provides methods to:
/// - Connect to a Polymesh node and manage the connection
/// - Create and manage signers for submitting transactions
/// - Query on-chain confidential asset and account data
/// - Access curve trees (account, asset, and fee account trees) for building zero-knowledge proofs
/// - Retrieve account identities and asset states
///
/// # Transaction Finalization
/// By default, all transactions wait for finalization before returning. This can be disabled
/// via the `finalize` setter for faster testing (transactions return after being included in a
/// block). Set it before `newSigner`: each signer takes the client's setting when it is created.
///
/// # Example
/// ```javascript
/// // Connect to a Polymesh node
/// const client = await PolymeshClient.connect("ws://localhost:9944");
///
/// // Disable finalization for faster testing
/// client.finalize = false;
///
/// // Create a signer and get its identity
/// const signer = client.newSigner("//TestAccount");
/// const did = await signer.identity();
/// console.log('Account DID:', did);
///
/// // Query asset state
/// const assetState = await client.getAssetState(1);
/// console.log('Asset ID:', assetState.assetId());
/// ```
#[wasm_bindgen]
pub struct PolymeshClient {
    pub(crate) api: Api,
    /// A `Cell`, so the setter takes `&self` and works while an async call is pending.
    pub(crate) finalize: std::cell::Cell<bool>,
    /// Held while an Alice transaction is submitted and until it is included, so concurrent
    /// calls take sequential nonces.
    #[cfg(feature = "dev-helpers")]
    pub(crate) alice_lock: futures_util::lock::Mutex<()>,
}

#[wasm_bindgen]
impl PolymeshClient {
    /// Connects to a Polymesh node via WebSocket.
    ///
    /// Establishes a connection to the specified Polymesh node and initializes the API client.
    /// This is typically the first method called when working with the library.
    ///
    /// # Arguments
    /// * `url` - The WebSocket URL of the Polymesh node (e.g., `"ws://localhost:9944"` or `"wss://dev.polymesh.tech/dart/dev/"`).
    ///
    /// # Errors
    /// * Rejects with `InvalidInput` if `url` isn't a string.
    /// * Rejects with `Chain` if the node is unreachable, the connection fails, or the node's
    ///   metadata can't be read.
    ///
    /// # Example
    /// ```javascript
    /// // Connect to local node
    /// const client = await PolymeshClient.connect("ws://localhost:9944");
    ///
    /// // Connect to testnet
    /// const client = await PolymeshClient.connect("wss://dev.polymesh.tech/dart/dev/");
    /// ```
    #[wasm_bindgen]
    pub async fn connect(
        #[wasm_bindgen(unchecked_param_type = "string")] url: JsValue,
    ) -> Result<Self, JsValue> {
        let url = parse_string(&url, "url")?;
        let api = Api::new(&url)
            .await
            .map_err(|e| WasmError::chain(format!("Failed to connect to node: {}", e)))?;
        Ok(PolymeshClient {
            api,
            finalize: std::cell::Cell::new(true),
            #[cfg(feature = "dev-helpers")]
            alice_lock: futures_util::lock::Mutex::new(()),
        })
    }

    /// Sets whether to wait for transaction finalization.
    ///
    /// When set to `true` (default), transactions will wait for finalization before returning.
    /// When set to `false`, transactions will return as soon as they are included in a block,
    /// which is faster but provides weaker guarantees.
    ///
    /// The setting applies to the signers `newSigner` creates after it is set, and to the
    /// development helpers' transactions. A signer already created keeps its own `finalize`.
    ///
    /// # Arguments
    /// * `finalize` - Whether to wait for transaction finalization: a `boolean`. Anything else,
    ///   such as `"false"`, `0` or a Polkadot.js `bool` Codec, throws `InvalidInput` naming
    ///   `finalize`, and the setting is unchanged.
    ///
    /// # Example
    /// ```javascript
    /// const client = await PolymeshClient.connect("ws://localhost:9944");
    ///
    /// // Disable finalization for faster testing
    /// client.finalize = false;
    ///
    /// // Re-enable finalization for production
    /// client.finalize = true;
    /// ```
    #[wasm_bindgen(setter)]
    pub fn set_finalize(
        &self,
        #[wasm_bindgen(unchecked_param_type = "boolean")] finalize: JsValue,
    ) -> Result<(), JsValue> {
        self.finalize.set(parse_bool(&finalize, "finalize")?);
        Ok(())
    }

    /// Gets a handle to the asset curve tree for querying asset states.
    ///
    /// The asset curve tree stores commitments to all confidential assets in the system.
    /// Use this to query asset leaf paths, roots, and build proofs for settlements.
    ///
    /// It makes no request to the node: the handle's methods read the tree.
    ///
    /// # Example
    /// ```javascript
    /// const client = await PolymeshClient.connect("ws://localhost:9944");
    /// const assetCurveTree = await client.getAssetCurveTree();
    /// const blockNumber = await assetCurveTree.getLastBlockNumber();
    /// if (blockNumber === 0) throw new Error("the tree has no root yet");
    /// const assetPath = await assetCurveTree.getLeafPathAndRoot(assetLeafIndex, blockNumber);
    /// ```
    #[wasm_bindgen(js_name = getAssetCurveTree)]
    pub async fn get_asset_curve_tree(&self) -> Result<AssetCurveTree, JsValue> {
        let tree = curve_tree::AssetCurveTree::new(&self.api)
            .await
            .map_err(tree_read_error("Failed to get asset curve tree"))?;
        Ok(AssetCurveTree { inner: tree })
    }

    /// Gets a handle to the account curve tree for querying account states.
    ///
    /// The account curve tree stores commitments to all confidential account balances.
    /// Use this to query account leaf paths and build proofs for balance-related operations.
    ///
    /// It makes no request to the node: the handle's methods read the tree.
    ///
    /// # Example
    /// ```javascript
    /// const client = await PolymeshClient.connect("ws://localhost:9944");
    /// const accountCurveTree = await client.getAccountCurveTree();
    /// const blockNumber = await accountCurveTree.getLastBlockNumber();
    /// if (blockNumber === 0) throw new Error("the tree has no root yet");
    /// const accountPath = await accountCurveTree.getLeafPathAndRoot(accountLeafIndex, blockNumber);
    /// ```
    #[wasm_bindgen(js_name = getAccountCurveTree)]
    pub async fn get_account_curve_tree(&self) -> Result<AccountCurveTree, JsValue> {
        let tree = curve_tree::AccountCurveTree::new(&self.api)
            .await
            .map_err(tree_read_error("Failed to get account curve tree"))?;
        Ok(AccountCurveTree { inner: tree })
    }

    /// Gets a handle to the fee account curve tree.
    ///
    /// The fee account curve tree stores commitments related to fee accounts.
    ///
    /// It makes no request to the node: the handle's methods read the tree.
    ///
    /// # Example
    /// ```javascript
    /// const client = await PolymeshClient.connect("ws://localhost:9944");
    /// const feeAccountCurveTree = await client.getFeeAccountCurveTree();
    /// ```
    #[wasm_bindgen(js_name = getFeeAccountCurveTree)]
    pub async fn get_fee_account_curve_tree(&self) -> Result<FeeAccountCurveTree, JsValue> {
        let tree = curve_tree::FeeAccountCurveTree::new(&self.api)
            .await
            .map_err(tree_read_error("Failed to get fee account curve tree"))?;
        Ok(FeeAccountCurveTree { inner: tree })
    }

    /// Creates a new signer from a seed phrase or private key.
    ///
    /// The signer can be used to submit transactions to the blockchain.
    /// The seed string supports various formats including mnemonic phrases,
    /// hex-encoded private keys, and Substrate development accounts (e.g., "//Alice").
    ///
    /// # Arguments
    /// * `seed` - A seed phrase, private key, or development account identifier.
    ///
    /// # Errors
    /// * `InvalidInput` if `seed` isn't a string, or doesn't parse as a seed phrase, a key or a
    ///   derivation path (`Failed to create signer: ...`; the message never quotes the seed).
    ///
    /// # Example
    /// ```javascript
    /// const client = await PolymeshClient.connect("ws://localhost:9944");
    ///
    /// // Create signer from development account
    /// const issuer = client.newSigner("//TestIssuer");
    ///
    /// // Create signer from mnemonic
    /// const investor = client.newSigner("bottom drive obey lake curtain smoke basket hold race lonely fit walk");
    /// ```
    #[wasm_bindgen(js_name = newSigner)]
    pub fn new_signer(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] seed: JsValue,
    ) -> Result<PolymeshSigner, JsValue> {
        let signer = signer_from_seed(&parse_string(&seed, "seed")?)?;
        Ok(PolymeshSigner::new(signer, &self.api, self.finalize.get()))
    }

    /// Get the identity of a given account public key, if any.
    ///
    /// This method queries the blockchain to find the Polymesh identity (DID) associated
    /// with a given account public key. Each account can be linked to at most one identity.
    ///
    /// # Arguments
    /// * `account` - An `AccountPublicKey` to look up the associated identity for.
    ///
    /// # Returns
    /// The DID as `0x` hex, or `null` if the account has no identity.
    ///
    /// # Errors
    /// * Rejects with `Chain` if the query fails.
    ///
    /// # Example
    /// ```javascript
    /// const publicKeys = accountKeys.publicKeys();
    /// const accountKey = publicKeys.accountPublicKey();
    ///
    /// const did = await client.getAccountIdentity(accountKey);
    /// if (did !== null) {
    ///     console.log('Account is linked to DID:', did);
    /// } else {
    ///     console.log('Account has no linked identity');
    /// }
    /// ```
    #[wasm_bindgen(js_name = getAccountIdentity, unchecked_return_type = "string | null")]
    pub async fn get_account_identity(
        &self,
        account: &AccountPublicKey,
    ) -> Result<JsValue, JsValue> {
        let identity = self
            .api
            .query()
            .confidential_assets()
            .account_did(to_chain(&account.inner)?)
            .await
            .map_err(|e| WasmError::chain(format!("Failed to query identity: {}", e)))?;

        match identity {
            Some(did) => Ok(did_to_js(&did.into())),
            None => Ok(JsValue::NULL),
        }
    }

    /// Get an asset's state by its Asset ID.
    ///
    /// The state holds the Asset ID, the encryption keys of the asset's auditors and mediators,
    /// the mediators' account keys, and the frozen flag. Settlement legs and asset proofs take it.
    ///
    /// # Arguments
    /// * `assetId` - The Asset ID, an integer `number` from 0 to 2^32 - 1.
    ///
    /// The asset's keys and frozen flag are read at one block, the best block.
    ///
    /// # Errors
    /// * Rejects with `InvalidInput` if `assetId` isn't an integer from 0 to 2^32 - 1.
    /// * Rejects with `Chain` if the asset doesn't exist on-chain or the query fails.
    /// * Rejects with `DecodeFailed` if a stored mediator or auditor key isn't a valid key (not on
    ///   the curve, or the identity), as `new AssetState(assetId, keys)` does: `Failed to decode
    ///   asset keys of Asset ID {assetId}: enc_keys: ...`.
    ///
    /// # Example
    /// ```javascript
    /// const assetId = 1;
    /// const assetState = await client.getAssetState(assetId);
    ///
    /// console.log('Asset ID:', assetState.assetId());
    /// console.log('Mediators:', assetState.mediatorCount());
    /// console.log('Encryption keys (auditors and mediators):', assetState.encryptionKeyCount());
    ///
    /// // Use in settlement legs
    /// const leg = new LegBuilder(sender, receiver, assetState, amount);
    /// ```
    #[wasm_bindgen(js_name = getAssetState)]
    pub async fn get_asset_state(
        &self,
        #[wasm_bindgen(js_name = assetId, unchecked_param_type = "number")] asset_id: JsValue,
    ) -> Result<AssetState, JsValue> {
        let asset_id = parse_u32(&asset_id, "assetId")?;
        Ok(AssetState {
            inner: self.asset_state(asset_id).await?,
        })
    }

    /// Verifies the settlement proof and every leg affirmation of an instant settlement proof with
    /// the submitter's context. Checks the leg references and mediator affirmations, verifies the
    /// settlement proof against the asset tree and the sender and receiver affirmations against the
    /// account tree. The tree roots of the proofs' root blocks and the keys of revealed assets are
    /// read from the chain. Does not check settlement or nullifier reuse.
    ///
    /// # Arguments
    /// * `proof` - The instant settlement proof.
    /// * `submitter` - The account that will submit the proof, as 32 bytes (hex string or
    ///   `Uint8Array`, e.g. `signer.accountIdBytes()`). `null` or `undefined` verifies with an empty
    ///   context.
    ///
    /// # Errors
    /// * Throws a `Chain` error if a root or an asset cannot be read from the chain.
    /// * Throws a `ProofFailed` error naming the first check the proof fails.
    ///
    /// # Example
    /// ```javascript
    /// const proof = builder.build();
    /// await client.verifyInstantSettlement(proof, issuer.accountIdBytes());
    /// await issuer.executeInstantSettlement(proof);
    /// ```
    #[wasm_bindgen(js_name = verifyInstantSettlement)]
    pub async fn verify_instant_settlement(
        &self,
        proof: &InstantSettlementProof,
        submitter: Option<BytesLike>,
    ) -> Result<(), JsValue> {
        let ctx = submitter_context(submitter.as_deref())?;
        let proof = &proof.inner;
        let query = self.api.query();

        let mut asset_lookup = NativeAssetKeysLookup::new();
        for asset_id in proof.settlement.revealed_asset_ids() {
            asset_lookup.add(self.asset_state(asset_id).await?);
        }

        let mut asset_roots = FetchedRoots::default();
        let block = proof.settlement.root_block;
        let root = query
            .confidential_assets()
            .asset_curve_tree_roots(block)
            .await
            .map_err(|e| WasmError::chain(format!("Failed to query asset tree root: {}", e)))?;
        if let Some(root) = root {
            asset_roots.roots.insert(block, from_chain(&root.root)?);
        }

        let mut account_roots = FetchedRoots::default();
        for leg in &proof.leg_affirmations {
            for block in [leg.sender.root_block, leg.receiver.root_block] {
                if account_roots.roots.contains_key(&block) {
                    continue;
                }
                let root = query
                    .confidential_assets()
                    .account_curve_tree_roots(block)
                    .await
                    .map_err(|e| {
                        WasmError::chain(format!("Failed to query account tree root: {}", e))
                    })?;
                if let Some(root) = root {
                    account_roots.roots.insert(block, from_chain(&root.root)?);
                }
            }
        }

        proof
            .verify_with_context(
                &ctx,
                asset_roots,
                account_roots,
                &asset_lookup,
                &mut rand::rngs::OsRng,
            )
            .map_err(|e| {
                WasmError::proof_failed(format!("Invalid instant settlement proof: {}", e)).into()
            })
    }

    /// Get settlement encrypted legs.
    ///
    /// This method retrieves all the encrypted legs of a settlement from the blockchain.
    /// Legs represent individual asset transfers within the settlement. Each leg is encrypted
    /// so that only parties with the appropriate keys (sender, receiver, mediators, auditors) can decrypt.
    ///
    /// # Arguments
    /// * `settlementRef` - The settlement reference. Accepts:
    ///   - Hex string with or without "0x" prefix (e.g., `"0x1234..."`)
    ///   - 32-byte `Uint8Array`
    ///
    /// # Errors
    /// * Rejects with `InvalidInput` if the settlement reference format is invalid.
    /// * Rejects with `Chain` `settlement legs pruned` if the chain has a leg count for the
    ///   settlement but no legs, `Chain` `settlement legs incomplete` if it has fewer legs than the
    ///   count, `Chain` `settlement legs exceed the leg count` if it has more, and `Chain`
    ///   `settlement legs without a leg count` if it has legs but no count. The count and the legs
    ///   are read at one block (the best block), where Polymesh v8.2.1 is never in any of these
    ///   states, so each means a corrupt read.
    /// * Rejects with `Chain` if the query fails, and `DecodeFailed` if a leg the node returns
    ///   doesn't decode.
    ///
    /// A settlement the chain doesn't know (or has finalized, which removes its legs and leg
    /// count) has no legs: the result is empty.
    ///
    /// # Example
    /// ```javascript
    /// // After creating a settlement
    /// const result = await issuer.createSettlement(settlementProof);
    /// const settlementRef = result.settlementRef();
    ///
    /// // Retrieve the settlement legs
    /// const legs = await client.getSettlementLegs(settlementRef);
    /// console.log('Settlement has', legs.legCount(), 'legs');
    ///
    /// // Retrieve and decrypt individual legs
    /// for (let i = 0; i < legs.legCount(); i++) {
    ///     const encryptedLeg = legs.getLeg(i);
    ///
    ///     // Try to decrypt as sender
    ///     const decryptedLeg = encryptedLeg.tryDecrypt(senderKeys);
    ///     if (decryptedLeg !== undefined) {
    ///         console.log('Leg', i, ':', decryptedLeg);
    ///     }
    /// }
    /// ```
    #[wasm_bindgen(js_name = getSettlementLegs)]
    pub async fn get_settlement_legs(
        &self,
        #[wasm_bindgen(js_name = settlementRef)] settlement_ref: BytesLike,
    ) -> Result<SettlementLegsEncrypted, JsValue> {
        let settlement_ref = parse_settlement_ref(&settlement_ref)?;
        // Read the count and the legs at one block, so a settlement finalized between the two
        // reads can't look pruned.
        let block_hash = self
            .best_block_hash(&format!("settlement ID {:?}", settlement_ref))
            .await?;
        let count_error = |e: &dyn core::fmt::Display| {
            WasmError::chain(format!(
                "Failed to query settlement leg count for settlement ID {:?}: {}",
                settlement_ref, e
            ))
        };
        // The value is a `Compact<u32>` (Polymesh v8.2.1), which the generated query keeps from
        // polymesh-api-codegen 3.9.1 on.
        let count = self
            .api
            .query_at(block_hash)
            .confidential_assets()
            .settlement_leg_count(to_chain(&settlement_ref)?)
            .await
            .map_err(|e| count_error(&e))?
            .map(u32::from);
        let entries = self
            .api
            .paged_query_at(block_hash)
            .confidential_assets()
            .settlement_legs(to_chain(&settlement_ref)?)
            .entries();
        tokio::pin!(entries);

        let mut legs = Vec::new();
        while let Some(entry) = entries.next().await {
            let (_key, leg) = entry.map_err(|e| {
                WasmError::chain(format!(
                    "Failed to query settlement legs for settlement ID {:?}: {}",
                    settlement_ref, e
                ))
            })?;
            if let Some(leg) = leg {
                legs.push(from_chain(&leg)?);
            } else {
                break;
            }
        }

        Ok(SettlementLegsEncrypted {
            inner: legs_or_pruned(count, legs)?,
        })
    }

    /// Get an account leaf at the given index for a specific block number.
    ///
    /// This low-level method retrieves a single leaf from the account curve tree.
    /// Leaves represent commitments to account states. This is typically used internally
    /// by `AccountLeafPathBuilder` when building curve tree paths.
    ///
    /// # Arguments
    /// * `leafIndex` - The index of the leaf to retrieve, a `bigint`.
    /// * `blockNumber` - The block number at which to query the tree state: an integer `number`
    ///   from 0 to 2^32 - 1; anything else rejects with `InvalidInput` naming `blockNumber`.
    ///
    /// # Returns
    /// The SCALE-encoded leaf, or `undefined` if the tree has no leaf at `leafIndex`.
    ///
    /// # Errors
    /// * Rejects with `InvalidInput` if `leafIndex` isn't a `bigint` from 0 to 2^64 - 1 (nothing
    ///   is coerced or wrapped: `-1n`, `0` and `"0"` all reject), before any request to the node.
    /// * Rejects with `Chain` if the node has no block `blockNumber` (`No block hash found for
    ///   block number {n}`), no longer has its state, or the query fails.
    ///
    /// # Example
    /// ```javascript
    /// const blockNumber = 12345;
    /// const leaf = await client.getAccountLeaf(0n, blockNumber);
    /// if (leaf !== undefined) {
    ///     console.log('Leaf found, size:', leaf.length, 'bytes');
    /// }
    /// ```
    #[wasm_bindgen(js_name = getAccountLeaf)]
    pub async fn get_account_leaf(
        &self,
        #[wasm_bindgen(js_name = leafIndex, unchecked_param_type = "bigint")] leaf_index: JsValue,
        #[wasm_bindgen(js_name = blockNumber, unchecked_param_type = "number")]
        block_number: JsValue,
    ) -> Result<Option<Uint8Array>, JsValue> {
        let leaf_index: LeafIndex = parse_u64(&leaf_index, "leafIndex")?;
        let block_number = parse_u32(&block_number, "blockNumber")?;
        let block_hash = self
            .api
            .client()
            .get_block_hash(block_number)
            .await
            .map_err(|e| {
                WasmError::chain(format!(
                    "Failed to get block hash for block number {}: {}",
                    block_number, e
                ))
            })?
            .ok_or_else(|| {
                WasmError::chain(format!(
                    "No block hash found for block number {}",
                    block_number
                ))
            })?;
        let leaf = self
            .api
            .query_at(block_hash)
            .confidential_assets()
            .account_leaves(leaf_index)
            .await
            .map_err(|e| WasmError::chain(format!("Failed to query account leaf: {}", e)))?;
        if let Some(leaf) = leaf {
            return Ok(Some(leaf.encode().as_slice().into()));
        }
        Ok(None)
    }

    /// Get an account inner node at the given location for a specific block number.
    ///
    /// This low-level method retrieves a single inner node from the account curve tree.
    /// Inner nodes are internal nodes in the tree structure connecting leaves to the root.
    /// This is typically used internally by `AccountLeafPathBuilder` when building curve tree paths.
    ///
    /// # Arguments
    /// * `location` - A `Uint8Array` containing the SCALE-encoded location of the node in the tree.
    /// * `blockNumber` - The block number at which to query the tree state: an integer `number`
    ///   from 0 to 2^32 - 1; anything else rejects with `InvalidInput` naming `blockNumber`.
    ///
    /// # Returns
    /// The SCALE-encoded inner node, or `undefined` if the tree has no node at `location`.
    ///
    /// # Errors
    /// * Rejects with `InvalidInput` if `location` isn't a `Uint8Array`.
    /// * Rejects with `DecodeFailed` if `location` doesn't decode as a node location, or
    ///   `TrailingBytes` if data follows it, before any request to the node.
    /// * Rejects with `Chain` if the node has no block `blockNumber` (`No block hash found for
    ///   block number {n}`), no longer has its state, or the query fails.
    #[wasm_bindgen(js_name = getAccountInnerNode)]
    pub async fn get_account_inner_node(
        &self,
        location: Uint8Array,
        #[wasm_bindgen(js_name = blockNumber, unchecked_param_type = "number")]
        block_number: JsValue,
    ) -> Result<Option<Uint8Array>, JsValue> {
        // Read from the typed array's contents: `to_vec()` reads its own `length`, which may lie.
        let location = crate::convert::parse_uint8_array(&location)?;
        let location = decode_exact(&location, "account inner node location")?;
        let block_number = parse_u32(&block_number, "blockNumber")?;
        log::debug!(
            "Getting account inner node at location: {:?} for block number: {:?}",
            location,
            block_number
        );
        let block_hash = self
            .api
            .client()
            .get_block_hash(block_number)
            .await
            .map_err(|e| {
                WasmError::chain(format!(
                    "Failed to get block hash for block number {}: {}",
                    block_number, e
                ))
            })?
            .ok_or_else(|| {
                WasmError::chain(format!(
                    "No block hash found for block number {}",
                    block_number
                ))
            })?;
        let node = self
            .api
            .query_at(block_hash)
            .confidential_assets()
            .account_inner_nodes(location)
            .await
            .map_err(|e| WasmError::chain(format!("Failed to query account inner node: {}", e)))?;
        if let Some(node) = node {
            return Ok(Some(node.encode().as_slice().into()));
        }
        Ok(None)
    }

    /// Get the account curve tree root at a specific block number.
    ///
    /// The root is the top-level commitment to all account states in the account tree.
    /// Roots are computed at each block when account states are modified. This is used when
    /// building and validating zero-knowledge proofs about account states.
    ///
    /// # Arguments
    /// * `blockNumber` - The block number for which to retrieve the tree root: an integer
    ///   `number` from 0 to 2^32 - 1; anything else rejects with `InvalidInput` naming
    ///   `blockNumber`.
    ///
    /// # Returns
    /// A `Uint8Array` containing the SCALE-encoded root (a `CompressedCurveTreeRoot`), the bytes
    /// `AccountLeafPathBuilder.setRoot` takes. The chain stores the root with the time and block
    /// it was computed at (`TimestampedTreeRoot`); those are not included.
    ///
    /// # Errors
    /// * Rejects with `Chain` if the chain has no root stored for `blockNumber`, or the query
    ///   fails.
    ///
    /// # Example
    /// ```javascript
    /// const blockNumber = 12345;
    /// const root = await client.getAccountTreeRoot(blockNumber);
    /// console.log('Account tree root size:', root.length, 'bytes');
    /// ```
    #[wasm_bindgen(js_name = getAccountTreeRoot)]
    pub async fn get_account_tree_root(
        &self,
        #[wasm_bindgen(js_name = blockNumber, unchecked_param_type = "number")]
        block_number: JsValue,
    ) -> Result<Uint8Array, JsValue> {
        let block_number = parse_u32(&block_number, "blockNumber")?;
        let root = self
            .api
            .query()
            .confidential_assets()
            .account_curve_tree_roots(block_number)
            .await
            .map_err(|e| WasmError::chain(format!("Failed to query account tree root: {}", e)))?;
        if let Some(root) = root {
            Ok(tree_root_bytes(&root).as_slice().into())
        } else {
            Err(WasmError::chain(format!(
                "No account tree root found for block number {}",
                block_number
            ))
            .into())
        }
    }

    /// The height of the account curve tree: `confidentialAssets.accountCurveTreeHeight`, at
    /// `blockNumber` or, if it is omitted, `undefined` or `null`, at the node's best block (which
    /// may not be finalized yet).
    ///
    /// Pass it as the `height` of `new AccountLeafPathBuilder(leafIndex, height, blockNumber)`,
    /// read at the same `blockNumber`. The chain grows the tree as it fills, so don't hard-code
    /// it: a Polymesh v8.2.1 chain starts at height 1.
    ///
    /// # Arguments
    /// * `blockNumber` - Optional: an integer `number` from 0 to 2^32 - 1; anything else
    ///   rejects with `InvalidInput` naming `blockNumber`.
    ///
    /// # Errors
    /// * Rejects with `Chain` if the node has no block `blockNumber`, or the query fails.
    ///
    /// # Example
    /// ```javascript
    /// const height = await client.getAccountTreeHeight(blockNumber);
    /// const builder = new AccountLeafPathBuilder(leafIndex, height, blockNumber);
    /// ```
    #[wasm_bindgen(js_name = getAccountTreeHeight)]
    pub async fn get_account_tree_height(
        &self,
        #[wasm_bindgen(js_name = blockNumber, unchecked_optional_param_type = "number | null")]
        block_number: Option<JsValue>,
    ) -> Result<u8, JsValue> {
        let block_number = parse_optional_u32(block_number, "blockNumber")?;
        let block_hash = self.block_hash_or_latest(block_number).await?;
        let query = match block_hash {
            Some(hash) => self.api.query_at(hash),
            None => self.api.query(),
        };
        Ok(query
            .confidential_assets()
            .account_curve_tree_height()
            .await
            .map_err(|e| WasmError::chain(format!("Failed to query account tree height: {}", e)))?)
    }

    /// The height of the asset curve tree: `confidentialAssets.assetCurveTreeHeight`, at
    /// `blockNumber` or, if it is omitted, `undefined` or `null`, at the node's best block (which
    /// may not be finalized yet). Pass it as the `height` of
    /// `new AssetLeafPathBuilder(leafIndex, height, blockNumber)`, as `getAccountTreeHeight` is
    /// passed to `AccountLeafPathBuilder`.
    ///
    /// # Arguments
    /// * `blockNumber` - Optional: an integer `number` from 0 to 2^32 - 1; anything else
    ///   rejects with `InvalidInput` naming `blockNumber`.
    ///
    /// # Errors
    /// * Rejects with `Chain` if the node has no block `blockNumber`, or the query fails.
    ///
    /// # Example
    /// ```javascript
    /// const height = await client.getAssetTreeHeight(blockNumber);
    /// const builder = new AssetLeafPathBuilder(leafIndex, height, blockNumber);
    /// ```
    #[wasm_bindgen(js_name = getAssetTreeHeight)]
    pub async fn get_asset_tree_height(
        &self,
        #[wasm_bindgen(js_name = blockNumber, unchecked_optional_param_type = "number | null")]
        block_number: Option<JsValue>,
    ) -> Result<u8, JsValue> {
        let block_number = parse_optional_u32(block_number, "blockNumber")?;
        let block_hash = self.block_hash_or_latest(block_number).await?;
        let query = match block_hash {
            Some(hash) => self.api.query_at(hash),
            None => self.api.query(),
        };
        Ok(query
            .confidential_assets()
            .asset_curve_tree_height()
            .await
            .map_err(|e| WasmError::chain(format!("Failed to query asset tree height: {}", e)))?)
    }

    /// Get an asset leaf at the given index for a specific block number.
    ///
    /// This low-level method retrieves a single leaf from the asset curve tree.
    /// Leaves represent commitments to asset states (including mediators and auditors).
    /// This is typically used internally by `AssetLeafPathBuilder` when building curve tree paths.
    ///
    /// # Arguments
    /// * `leafIndex` - The index of the leaf to retrieve, a `bigint`.
    /// * `blockNumber` - The block number at which to query the tree state: an integer `number`
    ///   from 0 to 2^32 - 1; anything else rejects with `InvalidInput` naming `blockNumber`.
    ///
    /// # Returns
    /// The SCALE-encoded leaf, or `undefined` if the tree has no leaf at `leafIndex`.
    ///
    /// # Errors
    /// * Rejects with `InvalidInput` if `leafIndex` isn't a `bigint` from 0 to 2^64 - 1 (nothing
    ///   is coerced or wrapped: `-1n`, `0` and `"0"` all reject), before any request to the node.
    /// * Rejects with `Chain` if the node has no block `blockNumber` (`No block hash found for
    ///   block number {n}`), no longer has its state, or the query fails.
    ///
    /// # Example
    /// ```javascript
    /// const blockNumber = 12345;
    /// const leaf = await client.getAssetLeaf(0n, blockNumber);
    /// if (leaf !== undefined) {
    ///     console.log('Asset leaf found, size:', leaf.length, 'bytes');
    /// }
    /// ```
    #[wasm_bindgen(js_name = getAssetLeaf)]
    pub async fn get_asset_leaf(
        &self,
        #[wasm_bindgen(js_name = leafIndex, unchecked_param_type = "bigint")] leaf_index: JsValue,
        #[wasm_bindgen(js_name = blockNumber, unchecked_param_type = "number")]
        block_number: JsValue,
    ) -> Result<Option<Uint8Array>, JsValue> {
        let leaf_index: LeafIndex = parse_u64(&leaf_index, "leafIndex")?;
        let block_number = parse_u32(&block_number, "blockNumber")?;
        let block_hash = self
            .api
            .client()
            .get_block_hash(block_number)
            .await
            .map_err(|e| {
                WasmError::chain(format!(
                    "Failed to get block hash for block number {}: {}",
                    block_number, e
                ))
            })?
            .ok_or_else(|| {
                WasmError::chain(format!(
                    "No block hash found for block number {}",
                    block_number
                ))
            })?;
        let leaf = self
            .api
            .query_at(block_hash)
            .confidential_assets()
            .asset_leaves(leaf_index)
            .await
            .map_err(|e| WasmError::chain(format!("Failed to query asset leaf: {}", e)))?;
        if let Some(leaf) = leaf {
            return Ok(Some(leaf.encode().as_slice().into()));
        }
        Ok(None)
    }

    /// Get an asset inner node at the given location for a specific block number.
    ///
    /// This low-level method retrieves a single inner node from the asset curve tree.
    /// Inner nodes are internal nodes in the tree structure connecting leaves to the root.
    /// This is typically used internally by `AssetLeafPathBuilder` when building curve tree paths.
    ///
    /// # Arguments
    /// * `location` - A `Uint8Array` containing the SCALE-encoded location of the node in the tree.
    /// * `blockNumber` - The block number at which to query the tree state: an integer `number`
    ///   from 0 to 2^32 - 1; anything else rejects with `InvalidInput` naming `blockNumber`.
    ///
    /// # Returns
    /// The SCALE-encoded inner node, or `undefined` if the tree has no node at `location`.
    ///
    /// # Errors
    /// * Rejects with `InvalidInput` if `location` isn't a `Uint8Array`.
    /// * Rejects with `DecodeFailed` if `location` doesn't decode as a node location, or
    ///   `TrailingBytes` if data follows it, before any request to the node.
    /// * Rejects with `Chain` if the node has no block `blockNumber` (`No block hash found for
    ///   block number {n}`), no longer has its state, or the query fails.
    #[wasm_bindgen(js_name = getAssetInnerNode)]
    pub async fn get_asset_inner_node(
        &self,
        location: Uint8Array,
        #[wasm_bindgen(js_name = blockNumber, unchecked_param_type = "number")]
        block_number: JsValue,
    ) -> Result<Option<Uint8Array>, JsValue> {
        // Read from the typed array's contents: `to_vec()` reads its own `length`, which may lie.
        let location = crate::convert::parse_uint8_array(&location)?;
        let location = decode_exact(&location, "asset inner node location")?;
        let block_number = parse_u32(&block_number, "blockNumber")?;
        log::debug!(
            "Getting asset inner node at location: {:?} for block number: {:?}",
            location,
            block_number
        );
        let block_hash = self
            .api
            .client()
            .get_block_hash(block_number)
            .await
            .map_err(|e| {
                WasmError::chain(format!(
                    "Failed to get block hash for block number {}: {}",
                    block_number, e
                ))
            })?
            .ok_or_else(|| {
                WasmError::chain(format!(
                    "No block hash found for block number {}",
                    block_number
                ))
            })?;
        let node = self
            .api
            .query_at(block_hash)
            .confidential_assets()
            .asset_inner_nodes(location)
            .await
            .map_err(|e| WasmError::chain(format!("Failed to query asset inner node: {}", e)))?;
        if let Some(node) = node {
            return Ok(Some(node.encode().as_slice().into()));
        }
        Ok(None)
    }

    /// Get the asset curve tree root at a specific block number.
    ///
    /// The root is the top-level commitment to all asset states in the asset tree.
    /// Roots are computed at each block when asset states are modified. This is used when
    /// building and validating settlement proofs that reference specific asset states.
    ///
    /// # Arguments
    /// * `blockNumber` - The block number for which to retrieve the tree root: an integer
    ///   `number` from 0 to 2^32 - 1; anything else rejects with `InvalidInput` naming
    ///   `blockNumber`.
    ///
    /// # Returns
    /// A `Uint8Array` containing the SCALE-encoded root (a `CompressedCurveTreeRoot`), the bytes
    /// `AssetLeafPathBuilder.setRoot` takes. The chain stores the root with the time and block
    /// it was computed at (`TimestampedTreeRoot`); those are not included.
    ///
    /// # Errors
    /// * Rejects with `Chain` if the chain has no root stored for `blockNumber`, or the query
    ///   fails.
    ///
    /// # Example
    /// ```javascript
    /// const blockNumber = 12345;
    /// const root = await client.getAssetTreeRoot(blockNumber);
    /// console.log('Asset tree root size:', root.length, 'bytes');
    /// ```
    #[wasm_bindgen(js_name = getAssetTreeRoot)]
    pub async fn get_asset_tree_root(
        &self,
        #[wasm_bindgen(js_name = blockNumber, unchecked_param_type = "number")]
        block_number: JsValue,
    ) -> Result<Uint8Array, JsValue> {
        let block_number = parse_u32(&block_number, "blockNumber")?;
        let root = self
            .api
            .query()
            .confidential_assets()
            .asset_curve_tree_roots(block_number)
            .await
            .map_err(|e| WasmError::chain(format!("Failed to query asset tree root: {}", e)))?;
        if let Some(root) = root {
            Ok(tree_root_bytes(&root).as_slice().into())
        } else {
            Err(WasmError::chain(format!(
                "No asset tree root found for block number {}",
                block_number
            ))
            .into())
        }
    }
}

impl PolymeshClient {
    /// The hash of block `block_number`, or `None` (the latest block) without one. A block the
    /// node doesn't have is `Chain` `No block hash found for block number {n}`.
    async fn block_hash_or_latest(
        &self,
        block_number: Option<u32>,
    ) -> WasmResult<Option<polymesh_api_client::BlockHash>> {
        let Some(block_number) = block_number else {
            return Ok(None);
        };
        self.api
            .client()
            .get_block_hash(block_number)
            .await
            .map_err(|e| {
                WasmError::chain(format!(
                    "Failed to get block hash for block number {}: {}",
                    block_number, e
                ))
            })?
            .ok_or_else(|| {
                WasmError::chain(format!(
                    "No block hash found for block number {}",
                    block_number
                ))
            })
            .map(Some)
    }

    /// The hash of the best block, to read several storage values at one block. `what` names the
    /// value read, for the error message: `Failed to get the best block for {what}: ...`, or
    /// `No best block found for {what}`, both `Chain`.
    async fn best_block_hash(&self, what: &str) -> WasmResult<polymesh_api_client::BlockHash> {
        Ok(self
            .api
            .client()
            .get_block_header(None)
            .await
            .map_err(|e| {
                WasmError::chain(format!("Failed to get the best block for {}: {}", what, e))
            })?
            .ok_or_else(|| WasmError::chain(format!("No best block found for {}", what)))?
            .hash())
    }
}

/// Development-chain helpers, built only with the `dev-helpers` feature: Alice, the dev chain's
/// sudo key and trusted claim issuer, signs.
#[cfg(feature = "dev-helpers")]
#[wasm_bindgen]
impl PolymeshClient {
    /// Onboard a new signer (CDD + POLYX funding).
    ///
    /// This is only supported on development/test chains, and only built with the `dev-helpers`
    /// feature. Alice transactions from one client run one at a time. Alice transactions from
    /// other clients can still take the same nonce.
    ///
    /// The CDD registration and the funding (100,000 POLYX, transferred from Alice) go in one
    /// `utility.batchAll`, so they land together or not at all. Call it only for a signer whose
    /// `identity()` is `null`: a signer that already has an identity is refused.
    ///
    /// # Errors
    /// * Rejects with `TransactionRefused` if the chain refuses the batch or one of its calls,
    ///   its `dispatchError` naming the inner call's error (`'Identity.AlreadyLinked'` for a
    ///   signer that already has an identity). Nothing was onboarded or funded.
    /// * Rejects with `Chain` if the outcome is unknown, and `Internal` if a call couldn't be
    ///   built.
    #[wasm_bindgen(js_name = onboardSigner)]
    pub async fn onboard_signer(
        &self,
        #[wasm_bindgen(js_name = newSigner)] new_signer: &PolymeshSigner,
    ) -> Result<(), JsValue> {
        let account_id = new_signer.account;
        // Use `Alice` to onboard the new signer
        let _alice_guard = self.alice_lock.lock().await;
        let alice = PolymeshSigner::alice(&self.api, self.finalize.get());

        alice
            .onboard_signer(account_id)
            .await
            .map_err(|e| e.with_context("Failed to onboard signer"))?;

        Ok(())
    }

    /// Give a signer's identity the default DART role claims (development/test chains only).
    ///
    /// Only built with the `dev-helpers` feature.
    ///
    /// The confidential-assets pallet requires asset creators, auditors and mediators to hold
    /// `KnowYourCustomer(Custom("DART:<Role>"))` from a trusted issuer. `Alice` issues the claims,
    /// which only works where Alice's identity is a trusted issuer, as on the development chain.
    /// Elsewhere the transaction fails or the claims are ignored. On other chains the trusted
    /// issuer calls `PolymeshSigner.addConfidentialRoleClaims`. If `requiredClaims(Mediator)` is
    /// unset on chain, mediators are checked against `requiredClaims(Auditor)`, so they need the
    /// `"Auditor"` claim. Alice transactions from one client run one at a time. Alice
    /// transactions from other clients can still take the same nonce.
    ///
    /// # Arguments
    /// * `signer` - An onboarded signer whose identity receives the claims.
    /// * `roles` - Any of `"AssetCreator"`, `"Auditor"` and `"Mediator"`.
    ///
    /// # Errors
    /// * Rejects with `InvalidInput` if `roles` isn't an array of strings, is empty, or holds an
    ///   unknown role, or if the signer has no identity.
    /// * Rejects with `TransactionRefused` if the chain refused the transaction, or `Chain` if it
    ///   failed otherwise.
    ///
    /// # Example
    /// ```javascript
    /// await client.onboardSigner(issuer);
    /// await client.onboardConfidentialRoles(issuer, ["AssetCreator"]);
    /// ```
    #[wasm_bindgen(js_name = onboardConfidentialRoles)]
    pub async fn onboard_confidential_roles(
        &self,
        signer: &PolymeshSigner,
        #[wasm_bindgen(unchecked_param_type = "string[]")] roles: JsValue,
    ) -> Result<(), JsValue> {
        let scopes = signer::parse_role_claim_scopes(&roles)?;
        let did = signer.get_did().await?.ok_or_else(|| {
            WasmError::invalid_input("Signer has no identity. Call `onboardSigner` first.")
        })?;
        let _alice_guard = self.alice_lock.lock().await;
        let alice = PolymeshSigner::alice(&self.api, self.finalize.get());
        alice
            .add_custom_kyc_claims(did, scopes)
            .await
            .map_err(|e| e.with_context("Failed to add role claims"))?;
        Ok(())
    }
}

/// The Fee Account curve tree.
///
/// Provides access to query fee account states from the on-chain curve tree.
/// Fee accounts track transaction fees in the confidential asset system.
#[wasm_bindgen]
pub struct FeeAccountCurveTree {
    pub(crate) inner: curve_tree::FeeAccountCurveTree,
}

#[wasm_bindgen]
impl FeeAccountCurveTree {
    /// Retrieves the curve tree path and root for a specific fee account leaf.
    ///
    /// This method queries the blockchain and constructs the complete path from the
    /// specified leaf to the tree root.
    ///
    /// If `blockNumber` is omitted or `null`, the path is read at the block of the tree's last
    /// update, the block `getLastBlockNumber()` gives. That block number is read once, at the
    /// node's best block, which may not be finalized yet; the leaf, the path and the root are then
    /// all read at that one block, so they always match, and `rootBlock()` of the result names it.
    /// The chain refreshes the root of every tree that has one about every 10 minutes
    /// (`MinCurveTreeRootUpdateInterval`), even with no activity, so that block stays recent and
    /// inside a pruning node's state window. A tree with no root yet rejects with `Chain`
    /// `... The <tree> curve tree has no root yet`. A block number the node has no block for
    /// rejects with `Chain` `... No block hash found for block number {n}`.
    ///
    /// # Arguments
    /// * `leafIndex` - The index of the target leaf in the fee account tree, a `bigint`
    /// * `blockNumber` - Optional block number at which to query the tree state (the block of the
    ///   tree's last update if omitted or `null`, as above).
    ///   Otherwise an integer `number` from 0 to 2^32 - 1; anything else rejects with
    ///   `InvalidInput` naming `blockNumber`.
    ///
    /// # Errors
    /// * Rejects with `InvalidInput` if `leafIndex` isn't a `bigint` from 0 to 2^64 - 1 (nothing
    ///   is coerced or wrapped: `-1n`, `0` and `"0"` all reject), before any request to the node.
    /// * Rejects with `Chain` if the tree has no root yet, the node has no block `blockNumber` or
    ///   no longer has its state, the tree has no root at that block, the tree lacks a node or
    ///   leaf the path needs, or a query fails.
    /// * Rejects with `DecodeFailed` if a value the node returns doesn't decode.
    ///
    /// # Example
    /// ```javascript
    /// const client = await PolymeshClient.connect("ws://localhost:9944");
    /// const feeAccountCurveTree = await client.getFeeAccountCurveTree();
    ///
    /// // Get latest path
    /// const pathAndRoot = await feeAccountCurveTree.getLeafPathAndRoot(leafIndex);
    ///
    /// // Get path at specific block
    /// const blockNumber = 12345;
    /// const historicalPath = await feeAccountCurveTree.getLeafPathAndRoot(leafIndex, blockNumber);
    /// ```
    #[wasm_bindgen(js_name = getLeafPathAndRoot)]
    pub async fn get_leaf_path_and_root(
        &self,
        #[wasm_bindgen(js_name = leafIndex, unchecked_param_type = "bigint")] leaf_index: JsValue,
        #[wasm_bindgen(js_name = blockNumber, unchecked_optional_param_type = "number | null")]
        block_number: Option<JsValue>,
    ) -> Result<FeeAccountLeafPathAndRoot, JsValue> {
        let leaf_index: LeafIndex = parse_u64(&leaf_index, "leafIndex")?;
        let block_number = parse_optional_u32(block_number, "blockNumber")?;
        log::debug!(
            "get_leaf_path_and_root called with leaf_index: {}, block_number: {:?}",
            leaf_index,
            block_number
        );
        let read_error = tree_read_error("Failed to get fee account leaf path");
        let block_number = match block_number {
            Some(n) => n,
            None => last_root_update(
                self.inner.get_block_number().await.map_err(&read_error)?,
                "fee account",
            )
            .map_err(&read_error)?,
        };
        let path = self
            .inner
            .get_path_and_root(leaf_index, Some(block_number))
            .await
            .map_err(&read_error)?;

        Ok(FeeAccountLeafPathAndRoot { path })
    }

    /// Gets the block number of the tree's last update, as the node's best block records it. The
    /// best block may not be finalized yet.
    ///
    /// This is useful for determining which block to use when querying historical tree states.
    ///
    /// `0` means the tree has no root yet (nothing has been inserted). Don't pass it to
    /// `getLeafPathAndRoot`: an explicit block number skips the no-root check, and block 0 reads
    /// the genesis state.
    ///
    /// # Errors
    /// * Rejects with `Chain` if the query fails.
    ///
    /// # Example
    /// ```javascript
    /// const client = await PolymeshClient.connect("ws://localhost:9944");
    /// const feeAccountCurveTree = await client.getFeeAccountCurveTree();
    /// const lastBlock = await feeAccountCurveTree.getLastBlockNumber();
    /// console.log(`Fee account tree last updated at block ${lastBlock}`); // 0: no root yet
    /// ```
    #[wasm_bindgen(js_name = getLastBlockNumber)]
    pub async fn get_last_block_number(&self) -> Result<u32, JsValue> {
        let block_number = self
            .inner
            .get_block_number()
            .await
            .map_err(tree_read_error(
                "Failed to get last block number of fee account curve tree",
            ))?;

        Ok(block_number)
    }
}

/// The Account curve tree.
///
/// Provides access to query account states from the on-chain curve tree.
/// Account states contain commitments to confidential balances for each account-asset pair.
#[wasm_bindgen]
pub struct AccountCurveTree {
    pub(crate) inner: curve_tree::AccountCurveTree,
}

#[wasm_bindgen]
impl AccountCurveTree {
    /// Retrieves the curve tree path and root for a specific account leaf.
    ///
    /// This method queries the blockchain and constructs the complete path from the
    /// specified leaf to the tree root. Account leaves contain balance commitments
    /// for account-asset pairs.
    ///
    /// If `blockNumber` is omitted or `null`, the path is read at the block of the tree's last
    /// update, the block `getLastBlockNumber()` gives. That block number is read once, at the
    /// node's best block, which may not be finalized yet; the leaf, the path and the root are then
    /// all read at that one block, so they always match, and `rootBlock()` of the result names it.
    /// The chain refreshes the root of every tree that has one about every 10 minutes
    /// (`MinCurveTreeRootUpdateInterval`), even with no activity, so that block stays recent and
    /// inside a pruning node's state window. A tree with no root yet rejects with `Chain`
    /// `... The <tree> curve tree has no root yet`. A block number the node has no block for
    /// rejects with `Chain` `... No block hash found for block number {n}`.
    ///
    /// # Arguments
    /// * `leafIndex` - The index of the target leaf in the account tree, a `bigint` (typically from `accountAssetState.leafIndex()`)
    /// * `blockNumber` - Optional block number at which to query the tree state (the block of the
    ///   tree's last update if omitted or `null`, as above).
    ///   Otherwise an integer `number` from 0 to 2^32 - 1; anything else rejects with
    ///   `InvalidInput` naming `blockNumber`.
    ///
    /// # Errors
    /// * Rejects with `InvalidInput` if `leafIndex` isn't a `bigint` from 0 to 2^64 - 1 (nothing
    ///   is coerced or wrapped: `-1n`, `0` and `"0"` all reject), before any request to the node.
    /// * Rejects with `Chain` if the tree has no root yet, the node has no block `blockNumber` or
    ///   no longer has its state, the tree has no root at that block, the tree lacks a node or
    ///   leaf the path needs, or a query fails.
    /// * Rejects with `DecodeFailed` if a value the node returns doesn't decode.
    ///
    /// # Example
    /// ```javascript
    /// const client = await PolymeshClient.connect("ws://localhost:9944");
    /// const accountCurveTree = await client.getAccountCurveTree();
    ///
    /// // Get latest path for generating proofs
    /// const leafIndex = accountAssetState.leafIndex();
    /// const pathAndRoot = await accountCurveTree.getLeafPathAndRoot(leafIndex);
    ///
    /// // Get path at specific block for historical proofs
    /// const blockNumber = 12345;
    /// const historicalPath = await accountCurveTree.getLeafPathAndRoot(leafIndex, blockNumber);
    /// ```
    #[wasm_bindgen(js_name = getLeafPathAndRoot)]
    pub async fn get_leaf_path_and_root(
        &self,
        #[wasm_bindgen(js_name = leafIndex, unchecked_param_type = "bigint")] leaf_index: JsValue,
        #[wasm_bindgen(js_name = blockNumber, unchecked_optional_param_type = "number | null")]
        block_number: Option<JsValue>,
    ) -> Result<AccountLeafPathAndRoot, JsValue> {
        let leaf_index: LeafIndex = parse_u64(&leaf_index, "leafIndex")?;
        let block_number = parse_optional_u32(block_number, "blockNumber")?;
        log::debug!(
            "get_leaf_path_and_root called with leaf_index: {}, block_number: {:?}",
            leaf_index,
            block_number
        );
        let read_error = tree_read_error("Failed to get account leaf path");
        let block_number = match block_number {
            Some(n) => n,
            None => last_root_update(
                self.inner.get_block_number().await.map_err(&read_error)?,
                "account",
            )
            .map_err(&read_error)?,
        };
        let path = self
            .inner
            .get_path_and_root(leaf_index, Some(block_number))
            .await
            .map_err(&read_error)?;

        Ok(AccountLeafPathAndRoot { path })
    }

    /// Gets the block number of the tree's last update, as the node's best block records it. The
    /// best block may not be finalized yet.
    ///
    /// This is useful for determining which block to use when generating proofs.
    /// Proofs must reference a specific block's root to be valid.
    ///
    /// `0` means the tree has no root yet (nothing has been inserted). Don't pass it to
    /// `getLeafPathAndRoot`: an explicit block number skips the no-root check, and block 0 reads
    /// the genesis state.
    ///
    /// # Errors
    /// * Rejects with `Chain` if the query fails.
    ///
    /// # Example
    /// ```javascript
    /// const client = await PolymeshClient.connect("ws://localhost:9944");
    /// const accountCurveTree = await client.getAccountCurveTree();
    /// const lastBlock = await accountCurveTree.getLastBlockNumber();
    /// console.log(`Account tree last updated at block ${lastBlock}`);
    /// if (lastBlock === 0) throw new Error("the account tree has no root yet");
    ///
    /// // Use this block number for proof generation
    /// const pathAndRoot = await accountCurveTree.getLeafPathAndRoot(leafIndex, lastBlock);
    /// ```
    #[wasm_bindgen(js_name = getLastBlockNumber)]
    pub async fn get_last_block_number(&self) -> Result<u32, JsValue> {
        let block_number = self
            .inner
            .get_block_number()
            .await
            .map_err(tree_read_error(
                "Failed to get last block number of account curve tree",
            ))?;
        Ok(block_number)
    }
}

/// The Asset curve tree.
///
/// Provides access to query asset states from the on-chain curve tree.
/// Asset states contain metadata about confidential assets including mediator and auditor keys.
#[wasm_bindgen]
pub struct AssetCurveTree {
    pub(crate) inner: curve_tree::AssetCurveTree,
}

#[wasm_bindgen]
impl AssetCurveTree {
    /// Retrieves the curve tree path and root for a specific asset leaf.
    ///
    /// This method queries the blockchain and constructs the complete path from the
    /// specified leaf to the tree root. Asset leaves contain metadata about confidential
    /// assets.
    ///
    /// If `blockNumber` is omitted or `null`, the path is read at the block of the tree's last
    /// update, the block `getLastBlockNumber()` gives. That block number is read once, at the
    /// node's best block, which may not be finalized yet; the leaf, the path and the root are then
    /// all read at that one block, so they always match, and `rootBlock()` of the result names it.
    /// The chain refreshes the root of every tree that has one about every 10 minutes
    /// (`MinCurveTreeRootUpdateInterval`), even with no activity, so that block stays recent and
    /// inside a pruning node's state window. A tree with no root yet rejects with `Chain`
    /// `... The <tree> curve tree has no root yet`. A block number the node has no block for
    /// rejects with `Chain` `... No block hash found for block number {n}`.
    ///
    /// This is commonly used when building settlement proofs, as the asset path is required
    /// to prove the asset state at a specific block.
    ///
    /// # Arguments
    /// * `leafIndex` - The index of the target leaf in the asset tree, a `bigint` (typically from `assetState.leafIndex()`)
    /// * `blockNumber` - Optional block number at which to query the tree state (the block of the
    ///   tree's last update if omitted or `null`, as above).
    ///   Otherwise an integer `number` from 0 to 2^32 - 1; anything else rejects with
    ///   `InvalidInput` naming `blockNumber`.
    ///
    /// # Errors
    /// * Rejects with `InvalidInput` if `leafIndex` isn't a `bigint` from 0 to 2^64 - 1 (nothing
    ///   is coerced or wrapped: `-1n`, `0` and `"0"` all reject), before any request to the node.
    /// * Rejects with `Chain` if the tree has no root yet, the node has no block `blockNumber` or
    ///   no longer has its state, the tree has no root at that block, the tree lacks a node or
    ///   leaf the path needs, or a query fails.
    /// * Rejects with `DecodeFailed` if a value the node returns doesn't decode.
    ///
    /// # Example
    /// ```javascript
    /// const client = await PolymeshClient.connect("ws://localhost:9944");
    /// const assetCurveTree = await client.getAssetCurveTree();
    ///
    /// // Get the asset's path and the root, both at the tree's last update
    /// const assetState = await client.getAssetState(assetId);
    /// const assetPath = await assetCurveTree.getLeafPathAndRoot(assetState.leafIndex());
    ///
    /// // Use in settlement builder
    /// const settlementBuilder = new SettlementBuilder("memo", assetPath.rootBlock(), assetPath.root());
    /// settlementBuilder.addAssetPath(assetId, assetPath.path());
    /// ```
    #[wasm_bindgen(js_name = getLeafPathAndRoot)]
    pub async fn get_leaf_path_and_root(
        &self,
        #[wasm_bindgen(js_name = leafIndex, unchecked_param_type = "bigint")] leaf_index: JsValue,
        #[wasm_bindgen(js_name = blockNumber, unchecked_optional_param_type = "number | null")]
        block_number: Option<JsValue>,
    ) -> Result<AssetLeafPathAndRoot, JsValue> {
        let leaf_index: LeafIndex = parse_u64(&leaf_index, "leafIndex")?;
        let block_number = parse_optional_u32(block_number, "blockNumber")?;
        log::debug!(
            "get_leaf_path_and_root called with leaf_index: {}, block_number: {:?}",
            leaf_index,
            block_number
        );
        let read_error = tree_read_error("Failed to get asset leaf path");
        let block_number = match block_number {
            Some(n) => n,
            None => last_root_update(
                self.inner.get_block_number().await.map_err(&read_error)?,
                "asset",
            )
            .map_err(&read_error)?,
        };
        let path = self
            .inner
            .get_path_and_root(leaf_index, Some(block_number))
            .await
            .map_err(&read_error)?;

        Ok(AssetLeafPathAndRoot { path })
    }

    /// Gets the block number of the tree's last update, as the node's best block records it. The
    /// best block may not be finalized yet.
    ///
    /// A settlement with legs in several assets needs every asset path at the same block: read
    /// this once and pass it to each `getLeafPathAndRoot`.
    ///
    /// `0` means the tree has no root yet (nothing has been inserted). Don't pass it to
    /// `getLeafPathAndRoot`: an explicit block number skips the no-root check, and block 0 reads
    /// the genesis state.
    ///
    /// # Errors
    /// * Rejects with `Chain` if the query fails.
    ///
    /// # Example
    /// ```javascript
    /// const client = await PolymeshClient.connect("ws://localhost:9944");
    /// const assetCurveTree = await client.getAssetCurveTree();
    ///
    /// // Read several assets' paths at one block
    /// const blockNumber = await assetCurveTree.getLastBlockNumber();
    /// if (blockNumber === 0) throw new Error("the tree has no root yet");
    /// const pathA = await assetCurveTree.getLeafPathAndRoot(stateA.leafIndex(), blockNumber);
    /// const pathB = await assetCurveTree.getLeafPathAndRoot(stateB.leafIndex(), blockNumber);
    /// const settlementBuilder = new SettlementBuilder("Transfer", blockNumber, pathA.root());
    /// ```
    #[wasm_bindgen(js_name = getLastBlockNumber)]
    pub async fn get_last_block_number(&self) -> Result<u32, JsValue> {
        let block_number = self
            .inner
            .get_block_number()
            .await
            .map_err(tree_read_error(
                "Failed to get last block number of asset curve tree",
            ))?;
        log::debug!(
            "get_last_block_number returning block_number: {}",
            block_number
        );
        Ok(block_number)
    }
}

impl PolymeshClient {
    /// The state of the asset `asset_id`: its keys and frozen flag, read at one block, the best
    /// block, as `getAssetState` gives it.
    async fn asset_state(&self, asset_id: polymesh_dart::AssetId) -> WasmResult<NativeAssetState> {
        // Read the keys and the frozen flag at one block, so the state can't mix two blocks
        // (an `update_asset_keys` or `set_asset_frozen` between the reads).
        let block_hash = self
            .best_block_hash(&format!("Asset ID {}", asset_id))
            .await?;
        // Get DART asset mediator and auditor keys from the blockchain
        let keys = self
            .api
            .query_at(block_hash)
            .confidential_assets()
            .keys(asset_id)
            .await
            .map_err(|e| {
                WasmError::chain(format!(
                    "Failed to query DART asset keys for Asset ID {}: {}",
                    asset_id, e
                ))
            })?
            .ok_or_else(|| {
                WasmError::chain(format!("No DART asset found for Asset ID {}", asset_id))
            })?;
        let frozen = self
            .api
            .query_at(block_hash)
            .confidential_assets()
            .asset_frozen(asset_id)
            .await
            .map_err(|e| {
                WasmError::chain(format!(
                    "Failed to query frozen status for Asset ID {}: {}",
                    asset_id, e
                ))
            })?
            .is_some();
        let keys = from_chain(&keys)?;
        check_asset_keys(&keys, &format!("asset keys of Asset ID {}", asset_id))?;
        Ok(NativeAssetState {
            asset_id,
            frozen,
            keys,
        })
    }
}

/// Curve tree roots read from the chain, by block number.
struct FetchedRoots<const L: usize, const M: usize, C: CurveTreeConfig> {
    roots: BTreeMap<BlockNumber, CompressedCurveTreeRoot<L, M, C>>,
}

impl<const L: usize, const M: usize, C: CurveTreeConfig> Default for FetchedRoots<L, M, C> {
    fn default() -> Self {
        Self {
            roots: BTreeMap::new(),
        }
    }
}

impl<const L: usize, const M: usize, C: CurveTreeConfig> ValidateCurveTreeRoot<L, M, C>
    for FetchedRoots<L, M, C>
{
    fn get_block_root(&self, block: BlockNumber) -> Option<CompressedCurveTreeRoot<L, M, C>> {
        self.roots.get(&block).cloned()
    }

    fn params(&self) -> &CurveTreeParameters<C> {
        C::parameters()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A seed that doesn't parse is `InvalidInput` (the caller's input), and the message doesn't
    /// quote it, though the parser's error does. A development account path and a mnemonic
    /// parse.
    #[test]
    fn a_bad_seed_is_invalid_input() {
        let Err(e) = signer_from_seed("not a valid seed //") else {
            panic!("a bad seed must be rejected")
        };
        assert_eq!(e.code, ErrorCode::InvalidInput);
        assert!(
            e.message.starts_with("Failed to create signer: "),
            "{}",
            e.message
        );
        assert!(!e.message.contains("not a valid seed"), "{}", e.message);
        assert!(signer_from_seed("//TestIssuer").is_ok());
        assert!(signer_from_seed(
            "bottom drive obey lake curtain smoke basket hold race lonely fit walk"
        )
        .is_ok());
    }

    /// A tree with no root (last update at block 0) is `Chain`, never a read of genesis state.
    #[test]
    fn an_empty_tree_has_no_last_root_update() {
        let e = last_root_update(0, "fee account").unwrap_err();
        assert_eq!(e.code, ErrorCode::Chain);
        assert_eq!(e.message, "The fee account curve tree has no root yet");
        let e = tree_read_error("Failed to get fee account leaf path")(e);
        assert_eq!(
            e.message,
            "Failed to get fee account leaf path: The fee account curve tree has no root yet"
        );
        assert_eq!(last_root_update(3085, "asset"), Ok(3085));
    }

    #[test]
    fn settlement_legs_pruned() {
        let e = legs_or_pruned::<u8>(Some(2), vec![]).unwrap_err();
        assert_eq!(e.code, ErrorCode::Chain);
        assert_eq!(e.message, "settlement legs pruned");
    }

    #[test]
    fn settlement_legs_present_or_unknown() {
        assert_eq!(legs_or_pruned(Some(2), vec![1u8, 2]), Ok(vec![1, 2]));
        // No count: an unknown (or finalized) settlement has no legs to read.
        assert_eq!(legs_or_pruned::<u8>(None, vec![]), Ok(vec![]));
    }

    #[test]
    fn settlement_legs_incomplete() {
        // Fewer legs than the count, at one block: the read is corrupt.
        let e = legs_or_pruned(Some(3), vec![1u8, 2]).unwrap_err();
        assert_eq!(e.code, ErrorCode::Chain);
        assert_eq!(e.message, "settlement legs incomplete");
    }

    #[test]
    fn settlement_legs_exceed_count() {
        // More legs than the count, at one block: the read is corrupt.
        let e = legs_or_pruned(Some(1), vec![1u8, 2]).unwrap_err();
        assert_eq!(e.code, ErrorCode::Chain);
        assert_eq!(e.message, "settlement legs exceed the leg count");
        let e = legs_or_pruned(Some(0), vec![1u8]).unwrap_err();
        assert_eq!(e.message, "settlement legs exceed the leg count");
        // A zero count with no legs is consistent.
        assert_eq!(legs_or_pruned::<u8>(Some(0), vec![]), Ok(vec![]));
    }

    #[test]
    fn settlement_legs_without_count() {
        // Legs with no count, at one block: the read is corrupt.
        let e = legs_or_pruned(None, vec![1u8]).unwrap_err();
        assert_eq!(e.code, ErrorCode::Chain);
        assert_eq!(e.message, "settlement legs without a leg count");
    }

    #[test]
    fn chain_value_conversion_failure_is_decode_failed() {
        // A `u8` doesn't encode a `u32`.
        let e = from_chain::<u8, u32>(&1u8).unwrap_err();
        assert_eq!(e.code, ErrorCode::DecodeFailed);
        assert!(e
            .message
            .starts_with("The two types don't have compatible SCALE encoding: "));
        // Bytes left over are a different encoding too: a `u64` isn't a `u32`.
        let e = from_chain::<u64, u32>(&1u64).unwrap_err();
        assert_eq!(e.code, ErrorCode::DecodeFailed);
        assert_eq!(
            e.message,
            "The two types don't have compatible SCALE encoding: Input buffer has still data left \
             after decoding!"
        );
    }

    #[test]
    fn tree_read_errors_keep_decode_failed_and_make_dart_errors_chain() {
        let read = tree_read_error("Failed to get account leaf path");
        // A chain value that doesn't convert: the code and text are kept.
        let e = read(from_chain::<u64, u32>(&1u64).unwrap_err());
        assert_eq!(e.code, ErrorCode::DecodeFailed);
        assert!(e.message.starts_with(
            "Failed to get account leaf path: The two types don't have compatible SCALE encoding: "
        ));
        // A failed query.
        let e = read(WasmError::chain("Root not found for block number Some(5)"));
        assert_eq!(
            e,
            WasmError::chain(
                "Failed to get account leaf path: Root not found for block number Some(5)"
            )
        );
        // A DART error in the walk: the chain's tree lacks what the walk needs.
        let e = read(polymesh_dart::Error::LeafNotFound.into());
        assert_eq!(
            e,
            WasmError::chain(format!(
                "Failed to get account leaf path: {}",
                polymesh_dart::Error::LeafNotFound
            ))
        );
    }

    #[test]
    fn native_value_conversion_failure_is_internal() {
        // The crate's own values always convert to the chain's types: a failure is a bug.
        let e = to_chain::<u64, u32>(&1u64).unwrap_err();
        assert_eq!(e.code, ErrorCode::Internal);
        assert_eq!(
            e.message,
            "The two types don't have compatible SCALE encoding: Input buffer has still data left \
             after decoding!"
        );
        assert_eq!(to_chain::<u32, u32>(&7), Ok(7));
    }

    /// The crate's `IdentityId` is the same type in every build; the client converts it to and
    /// from the chain's, byte for byte.
    #[test]
    fn identity_id_converts_at_the_client_boundary() {
        let did = crate::IdentityId([7; 32]);
        let chain: polymesh_api_client::IdentityId = did.into();
        assert_eq!(chain.0, [7; 32]);
        assert_eq!(crate::IdentityId::from(chain), did);
    }

    /// Storage values captured from a Polymesh v8.2.1 `--dev` node (`state_getStorage`).
    fn chain_fixture(hex_text: &str) -> Vec<u8> {
        hex::decode(hex_text.trim()).expect("fixture hex")
    }

    /// Decodes `bytes` as the value type of a generated storage query, named by a closure
    /// that builds the query and is never called.
    fn decode_as_query_value<T: codec::Decode, Fut>(
        _query: impl FnOnce(&'static Api) -> Fut,
        bytes: &[u8],
    ) -> WasmResult<T>
    where
        Fut: core::future::Future<Output = polymesh_api_client::error::Result<Option<T>>>,
    {
        decode_exact::<T>(bytes, "storage value")
    }

    /// The generated `settlement_leg_count` query decodes the node's value: a `Compact<u32>`,
    /// so a two-leg settlement stores one byte, `0x08`. polymesh-api-codegen before 3.9.1
    /// generated a plain `u32`, which fails on it with `Not enough data to fill buffer`.
    #[test]
    #[allow(unreachable_code)]
    fn settlement_leg_count_query_decodes_the_node_value() {
        let bytes = chain_fixture(include_str!(
            "../tests/fixtures/chain-v8.2.1/SettlementLegCount.hex"
        ));
        assert_eq!(bytes, [0x08]);
        let count = decode_as_query_value(
            |api| async move {
                api.query()
                    .confidential_assets()
                    .settlement_leg_count(unreachable!())
                    .await
            },
            &bytes,
        );
        assert_eq!(count.map(u32::from), Ok(2));
    }

    /// A curve-tree root storage value is the root followed by its `CurveTreeTimestamp` (a `u64`
    /// moment and a `u32` block number). The getters return only the root, which `setRoot`
    /// decodes exactly (`decode_exact::<CompressedCurveTreeRoot>`, "curve tree root").
    #[test]
    fn account_tree_root_drops_the_timestamp() {
        use crate::polymesh_api::types::pallet_confidential_assets::curve_tree::TimestampedTreeRoot;
        use crate::polymesh_api::types::polymesh_dart::curve_tree::CompressedCurveTreeRoot as ChainRoot;
        let value = chain_fixture(include_str!(
            "../tests/fixtures/chain-v8.2.1/AccountCurveTreeRoots.hex"
        ));
        let stored: TimestampedTreeRoot<ChainRoot> =
            decode_exact(&value, "account tree root storage value").expect("storage value");
        let root = tree_root_bytes(&stored);
        decode_exact::<curve_tree::AccountTreeRoot>(&root, "curve tree root")
            .expect("setRoot accepts the root");
        assert_eq!(Some(root.as_slice()), value.get(..value.len() - 12));
    }

    #[test]
    fn asset_tree_root_drops_the_timestamp() {
        use crate::polymesh_api::types::pallet_confidential_assets::curve_tree::TimestampedTreeRoot;
        use crate::polymesh_api::types::polymesh_dart::curve_tree::CompressedCurveTreeRoot as ChainRoot;
        let value = chain_fixture(include_str!(
            "../tests/fixtures/chain-v8.2.1/AssetCurveTreeRoots.hex"
        ));
        let stored: TimestampedTreeRoot<ChainRoot> =
            decode_exact(&value, "asset tree root storage value").expect("storage value");
        let root = tree_root_bytes(&stored);
        decode_exact::<curve_tree::AssetTreeRoot>(&root, "curve tree root")
            .expect("setRoot accepts the root");
        assert_eq!(Some(root.as_slice()), value.get(..value.len() - 12));
    }
}
