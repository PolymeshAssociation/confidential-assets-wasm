//! The results of `PolymeshSigner` transactions, each read from an [`Included`] transaction's
//! events. A missing expected event is `Chain`, naming the block the transaction is in.

use crate::account::{instant_account_update, last_account_update, DecodedAccountStateUpdate};
use crate::polymesh_api::types::runtime::{events::ConfidentialAssetsEvent, RuntimeEvent};
use crate::{asset::AssetState, WasmError, WasmResult};
use codec::Encode;
use polymesh_api_client::BlockHash;
use polymesh_dart::{
    AssetKeys as NativeAssetKeys, AssetState as NativeAssetState, FeeAccountStateCommitment,
    InstantSettlementProof as NativeInstantSettlementProof, LegRef, LegRoleKind, SettlementRef,
};
use wasm_bindgen::prelude::*;

use super::from_chain;
use super::submit::{process_context, Included};
use crate::convert::{block_hash_to_js, parse_u8, settlement_ref_to_js};
use crate::core::codec::hex_encode;

/// Transaction results for creating a settlement on-chain.
///
/// This type contains the settlement reference and block hash resulting from a successful
/// settlement creation transaction. The settlement reference can be used to retrieve the
/// settlement details and legs from the blockchain.
///
/// # Example
/// ```javascript
/// const result = await issuer.createSettlement(proof);
/// const settlementRef = result.settlementRef();
/// const blockHash = result.blockHash();
///
/// // Use the settlement reference to retrieve legs
/// const legs = await client.getSettlementLegs(settlementRef);
/// ```
#[wasm_bindgen]
#[derive(Clone, Debug)]
pub struct CreateSettlementResult {
    pub(crate) block_hash: BlockHash,
    pub(crate) settlement_ref: SettlementRef,
}

impl CreateSettlementResult {
    /// The settlement of the transaction's last `ConfidentialAssets.SettlementCreated` event. No
    /// such event is `Chain`.
    pub(crate) fn from_included(tx: &Included) -> WasmResult<Self> {
        let settlement_ref = tx.last_event("SettlementCreated", |event| match event {
            RuntimeEvent::ConfidentialAssets(ConfidentialAssetsEvent::SettlementCreated {
                settlement_ref,
                ..
            }) => Some(SettlementRef(settlement_ref.0)),
            _ => None,
        })?;
        Ok(CreateSettlementResult {
            block_hash: tx.block_hash,
            settlement_ref,
        })
    }
}

#[wasm_bindgen]
impl CreateSettlementResult {
    /// The hash of the block the settlement was created in, as `0x` hex.
    ///
    /// # Example
    /// ```javascript
    /// const blockHash = result.blockHash();
    /// console.log('Settlement created at block:', blockHash);
    /// ```
    #[wasm_bindgen(js_name = blockHash, unchecked_return_type = "string")]
    pub fn block_hash(&self) -> JsValue {
        block_hash_to_js(&self.block_hash)
    }

    /// Get the settlement reference.
    ///
    /// The settlement reference is a unique identifier for this settlement and is used to
    /// retrieve settlement legs and perform operations on the settlement. It comes from the
    /// transaction's `SettlementCreated` event; `createSettlement` rejects with `Chain` if there
    /// is none, so a result always has one.
    ///
    /// The reference is 32 bytes, as `0x` hex.
    ///
    /// # Example
    /// ```javascript
    /// const settlementRef = result.settlementRef();
    /// const legs = await client.getSettlementLegs(settlementRef);
    /// ```
    #[wasm_bindgen(js_name = settlementRef, unchecked_return_type = "string")]
    pub fn settlement_ref(&self) -> JsValue {
        settlement_ref_to_js(&self.settlement_ref)
    }
}

/// Transaction results for creating a confidential asset on-chain.
///
/// This type contains the created asset's state and the block hash where the asset was created.
/// The asset state includes the asset ID, mediators, and auditors configured for the asset.
///
/// # Example
/// ```javascript
/// const result =
///   await issuer.createAsset("My Asset", "MYA", 6, [], [auditorKey], "My Confidential Asset");
/// const assetId = result.assetId();
/// const assetState = result.assetState();
/// const blockHash = result.blockHash();
///
/// console.log('Asset ID:', assetId);
/// console.log('Created at:', blockHash);
/// ```
#[wasm_bindgen]
#[derive(Clone, Debug)]
pub struct CreateAssetResult {
    pub(crate) asset_state: AssetState,
    pub(crate) block_hash: BlockHash,
}

impl CreateAssetResult {
    /// The asset of the transaction's last `ConfidentialAssets.AssetCreated` event, with the
    /// `keys` it was created with. No such event is `Chain`.
    pub(crate) fn from_included(tx: &Included, keys: NativeAssetKeys) -> WasmResult<Self> {
        let asset_id = tx.last_event("AssetCreated", |event| match event {
            RuntimeEvent::ConfidentialAssets(ConfidentialAssetsEvent::AssetCreated {
                asset_id,
                ..
            }) => Some(*asset_id),
            _ => None,
        })?;
        Ok(CreateAssetResult {
            asset_state: AssetState {
                inner: NativeAssetState {
                    asset_id,
                    frozen: false,
                    keys,
                },
            },
            block_hash: tx.block_hash,
        })
    }
}

#[wasm_bindgen]
impl CreateAssetResult {
    /// The created asset's state: its Asset ID and the keys it was created with (not frozen).
    ///
    /// # Example
    /// ```javascript
    /// const assetState = result.assetState();
    /// console.log('Asset ID:', assetState.assetId());
    /// console.log('Mediators:', assetState.mediatorCount());
    /// console.log('Encryption keys (auditors and mediators):', assetState.encryptionKeyCount());
    /// ```
    #[wasm_bindgen(js_name = assetState)]
    pub fn asset_state(&self) -> AssetState {
        self.asset_state.clone()
    }

    /// The Asset ID of the created asset.
    ///
    /// # Example
    /// ```javascript
    /// const assetId = result.assetId();
    /// console.log('Created asset ID:', assetId);
    /// ```
    #[wasm_bindgen(js_name = assetId)]
    pub fn asset_id(&self) -> u32 {
        self.asset_state.asset_id()
    }

    /// The hash of the block the asset was created in, as `0x` hex.
    ///
    /// # Example
    /// ```javascript
    /// const blockHash = result.blockHash();
    /// console.log('Asset created at block:', blockHash);
    /// ```
    #[wasm_bindgen(js_name = blockHash, unchecked_return_type = "string")]
    pub fn block_hash(&self) -> JsValue {
        block_hash_to_js(&self.block_hash)
    }
}

/// Account state transaction results.
///
/// This type is returned for transactions that create or modify account states (registration,
/// minting, affirmations, claims, etc.). It contains the leaf index where the account's new state
/// was inserted in the account curve tree, that state's commitment, and the block hash where the
/// transaction was confirmed. Both come from the transaction's `AccountStateUpdated` event; a
/// transaction without one rejects with `Chain`.
///
/// # Usage
/// After a successful account state transaction, use `leafIndex()` and `commitment()` to update
/// your local `AccountAssetState`: `setLeafIndex(leafIndex)` after a registration,
/// `commitPendingState(leafIndex, commitment)` after the other transactions. This keeps your
/// local state synchronized with the on-chain state.
///
/// # Example
/// ```javascript
/// const results = await issuer.mintAsset(proof);
/// const blockHash = results.blockHash();
/// const newLeafIndex = results.leafIndex();
///
/// // Update local state
/// accountState.commitPendingState(newLeafIndex, results.commitment());
///
/// console.log('Transaction confirmed at block:', blockHash);
/// console.log('New account leaf index:', newLeafIndex);
/// console.log('Updated balance:', accountState.balance());
/// ```
#[wasm_bindgen]
#[derive(Clone, Debug)]
pub struct AccountStateResult {
    pub(crate) block_hash: BlockHash,
    pub(crate) leaf_index: u64,
    pub(crate) commitment: String,
}

impl AccountStateResult {
    /// The account state of the transaction's last `ConfidentialAssets.AccountStateUpdated`
    /// event: its leaf index, and its commitment as the `0x`-prefixed lowercase hex of its SCALE
    /// encoding (as `AccountAssetState.commitment()`). No such event is `Chain`. The deprecated
    /// `AccountStateLeafInserted` event is not read.
    pub(crate) fn from_included(tx: &Included) -> WasmResult<Self> {
        let updates = decoded_updates(tx)?;
        let (leaf_index, commitment) = last_account_update(&updates, |_| true)
            .ok_or_else(|| missing(tx, "AccountStateUpdated"))?;
        Ok(AccountStateResult {
            block_hash: tx.block_hash,
            leaf_index,
            commitment: hex_encode(&commitment.encode()),
        })
    }
}

#[wasm_bindgen]
impl AccountStateResult {
    /// The hash of the block the transaction is in, as `0x` hex.
    ///
    /// # Example
    /// ```javascript
    /// const blockHash = results.blockHash();
    /// console.log('Transaction included in block:', blockHash);
    /// ```
    #[wasm_bindgen(js_name = blockHash, unchecked_return_type = "string")]
    pub fn block_hash(&self) -> JsValue {
        block_hash_to_js(&self.block_hash)
    }

    /// Get the leaf index of the account state in the account curve tree.
    ///
    /// After a successful transaction, use this value to update your local `AccountAssetState`:
    /// `accountState.setLeafIndex(leafIndex)` after a registration (which leaves no pending
    /// state), `accountState.commitPendingState(leafIndex, results.commitment())` after the other
    /// transactions. This keeps your local state synchronized with the on-chain account tree.
    ///
    /// The leaf index comes from the transaction's `AccountStateUpdated` event.
    ///
    /// # Example
    /// ```javascript
    /// const results = await signer.registerAccountAsset(proof);
    /// const leafIndex = results.leafIndex();
    ///
    /// // A registration leaves no pending state: set the leaf index, don't commit
    /// accountState.setLeafIndex(leafIndex);
    /// console.log('Account is now at leaf index:', leafIndex);
    ///
    /// // After a mint, affirmation, claim, etc.: commit the pending state
    /// const minted = await signer.mintAsset(mintingProof);
    /// accountState.commitPendingState(minted.leafIndex(), minted.commitment());
    /// ```
    #[wasm_bindgen(js_name = leafIndex)]
    pub fn leaf_index(&self) -> u64 {
        self.leaf_index
    }

    /// Get the commitment of the new account state, from the same `AccountStateUpdated` event as
    /// `leafIndex()`.
    ///
    /// The commitment is `0x` + the lowercase hex of the SCALE-encoded `AccountStateCommitment`
    /// (32 bytes), the form `AccountAssetState.commitment()` returns. Pass it to
    /// `commitPendingState(leafIndex, commitment)`, which throws `CommitmentMismatch`, changing
    /// nothing, unless it is the pending state's commitment.
    ///
    /// # Example
    /// ```javascript
    /// const results = await signer.mintAsset(mintingProof);
    /// accountState.commitPendingState(results.leafIndex(), results.commitment());
    /// ```
    #[wasm_bindgen(js_name = commitment)]
    pub fn commitment(&self) -> String {
        self.commitment.clone()
    }
}

/// Every new account state in the transaction, in event order. A transaction whose batch holds
/// no account state update (a mediator affirmation alone) gives an empty list.
impl AccountStateResult {
    pub(crate) fn list_from_included(tx: &Included) -> WasmResult<Vec<Self>> {
        Ok(decoded_updates(tx)?
            .into_iter()
            .map(|update| AccountStateResult {
                block_hash: tx.block_hash,
                leaf_index: update.leaf_index,
                commitment: hex_encode(&update.commitment.encode()),
            })
            .collect())
    }
}

/// Fee account state transaction results: where a fee registration, top-up or payment inserted
/// its new fee state.
///
/// # Example
/// ```javascript
/// const results = await signer.registerFeeAccounts(batch);
/// feeState.setLeafIndex(results[0].leafIndex());
/// const toppedUp = (await signer.topupFeeAccounts(topupBatch))[0];
/// feeState.commitPendingState(toppedUp.leafIndex(), toppedUp.commitment());
/// ```
#[wasm_bindgen]
#[derive(Clone, Debug)]
pub struct FeeAccountStateResult {
    pub(crate) block_hash: BlockHash,
    pub(crate) leaf_index: u64,
    pub(crate) commitment: String,
}

impl FeeAccountStateResult {
    /// The fee state of the transaction's last `ConfidentialAssets.FeeAccountStateUpdated`
    /// event. No such event is `Chain`.
    pub(crate) fn from_included(tx: &Included) -> WasmResult<Self> {
        let (leaf_index, commitment) = decoded_fee_updates(tx)?
            .into_iter()
            .last()
            .ok_or_else(|| missing(tx, "FeeAccountStateUpdated"))?;
        Ok(FeeAccountStateResult {
            block_hash: tx.block_hash,
            leaf_index,
            commitment: hex_encode(&commitment.encode()),
        })
    }

    /// Every `FeeAccountStateUpdated` event of the transaction, in order: one per proof of a
    /// batched top-up. No such event is `Chain`.
    pub(crate) fn list_from_included(tx: &Included) -> WasmResult<Vec<Self>> {
        let updates = decoded_fee_updates(tx)?;
        if updates.is_empty() {
            return Err(missing(tx, "FeeAccountStateUpdated"));
        }
        Ok(updates
            .into_iter()
            .map(|(leaf_index, commitment)| FeeAccountStateResult {
                block_hash: tx.block_hash,
                leaf_index,
                commitment: hex_encode(&commitment.encode()),
            })
            .collect())
    }
}

#[wasm_bindgen]
impl FeeAccountStateResult {
    /// The hash of the block the transaction is in, as `0x` hex.
    #[wasm_bindgen(js_name = blockHash, unchecked_return_type = "string")]
    pub fn block_hash(&self) -> JsValue {
        block_hash_to_js(&self.block_hash)
    }

    /// The leaf index the fee state was inserted at. Pass it to `setLeafIndex` after a
    /// registration, or to `commitPendingState(leafIndex, commitment)` after a top-up or a
    /// payment.
    #[wasm_bindgen(js_name = leafIndex)]
    pub fn leaf_index(&self) -> u64 {
        self.leaf_index
    }

    /// The inserted fee state's commitment, `0x` + the lowercase hex of its SCALE encoding,
    /// as `FeeAccountState.commitment()` returns it.
    #[wasm_bindgen(js_name = commitment)]
    pub fn commitment(&self) -> String {
        self.commitment.clone()
    }
}

/// The result of a relayer submitting a fee-paid batch (`relayerSubmitBatchedProofs`).
///
/// The fee payment holds whether the batch's proofs verify: the relayer is paid either way. On
/// a failed batch, commit the fee state with `feeAccountState()` and discard every account
/// state's pending state.
///
/// # Example
/// ```javascript
/// const result = await relayer.relayerSubmitBatchedProofs(payment);
/// feeState.commitPendingState(
///   result.feeAccountState().leafIndex(), result.feeAccountState().commitment());
/// if (result.batchSucceeded()) {
///   const sent = result.accountStates()[0];
///   senderState.commitPendingState(sent.leafIndex(), sent.commitment());
/// } else {
///   senderState.discardPendingState();
/// }
/// ```
#[wasm_bindgen]
#[derive(Clone, Debug)]
pub struct RelayerSubmitResult {
    pub(crate) block_hash: BlockHash,
    pub(crate) fee_account_state: FeeAccountStateResult,
    pub(crate) batch_succeeded: bool,
    pub(crate) batch_error: Option<String>,
    pub(crate) account_states: Vec<AccountStateResult>,
}

impl RelayerSubmitResult {
    /// The fee state of the transaction's `FeeAccountStateUpdated` event, and its
    /// `RelayerBatchedProofs` event's batch outcome. A missing event is `Chain`.
    pub(crate) fn from_included(tx: &Included) -> WasmResult<Self> {
        use polymesh_api_client::EnumInfo as _;

        let fee_account_state = FeeAccountStateResult::from_included(tx)?;
        let batch_result = tx.last_event("RelayerBatchedProofs", |event| match event {
            RuntimeEvent::ConfidentialAssets(ConfidentialAssetsEvent::RelayerBatchedProofs {
                batch_result,
                ..
            }) => Some(match batch_result {
                Ok(()) => Ok(()),
                Err(error) => Err(error.as_name().to_string()),
            }),
            _ => None,
        })?;
        let (batch_succeeded, batch_error) = match batch_result {
            Ok(()) => (true, None),
            Err(name) => (false, Some(name)),
        };
        let account_states = if batch_succeeded {
            AccountStateResult::list_from_included(tx)?
        } else {
            Vec::new()
        };
        Ok(RelayerSubmitResult {
            block_hash: tx.block_hash,
            fee_account_state,
            batch_succeeded,
            batch_error,
            account_states,
        })
    }
}

#[wasm_bindgen]
impl RelayerSubmitResult {
    /// The hash of the block the transaction is in, as `0x` hex.
    #[wasm_bindgen(js_name = blockHash, unchecked_return_type = "string")]
    pub fn block_hash(&self) -> JsValue {
        block_hash_to_js(&self.block_hash)
    }

    /// The fee state the payment inserted: its leaf, to commit the fee account's pending
    /// state with. The payment holds whether the batch succeeded.
    #[wasm_bindgen(js_name = feeAccountState)]
    pub fn fee_account_state(&self) -> FeeAccountStateResult {
        self.fee_account_state.clone()
    }

    /// Whether every proof of the batch verified and landed. When false, no account state of
    /// the batch changed on chain: discard their pending states.
    #[wasm_bindgen(js_name = batchSucceeded)]
    pub fn batch_succeeded(&self) -> bool {
        self.batch_succeeded
    }

    /// The dispatch error that failed the batch, such as
    /// `'ConfidentialAssets.InvalidProof'`. `undefined` when the batch succeeded.
    #[wasm_bindgen(js_name = batchError, unchecked_return_type = "string | undefined")]
    pub fn batch_error(&self) -> Option<String> {
        self.batch_error.clone()
    }

    /// The new account states the batch inserted, in event order. Empty when the batch failed.
    #[wasm_bindgen(js_name = accountStates)]
    pub fn account_states(&self) -> Vec<AccountStateResult> {
        self.account_states.clone()
    }
}

/// Transaction results for executing an instant settlement: the settlement's reference, and
/// the new account state of every leg's sender and receiver.
///
/// Each party commits the pending state its instant affirmation proof left with its own leg's
/// result.
///
/// # Example
/// ```javascript
/// const result = await signer.executeInstantSettlement(proof);
/// const sent = result.senderResult(0);
/// senderState.commitPendingState(sent.leafIndex(), sent.commitment());
/// const received = result.receiverResult(0);
/// receiverState.commitPendingState(received.leafIndex(), received.commitment());
/// ```
#[wasm_bindgen]
#[derive(Clone, Debug)]
pub struct InstantSettlementResult {
    pub(crate) block_hash: BlockHash,
    pub(crate) settlement_ref: SettlementRef,
    /// Leg `i`'s sender's and receiver's new account states.
    pub(crate) legs: Vec<(AccountStateResult, AccountStateResult)>,
}

impl InstantSettlementResult {
    /// For each leg of `proof`, the last `AccountStateUpdated` event of its sender's and of its
    /// receiver's instant affirmation, matched by the leg reference each affirmation is for. A
    /// missing event is `Chain`.
    pub(crate) fn from_included(
        tx: &Included,
        proof: &NativeInstantSettlementProof,
    ) -> WasmResult<Self> {
        let updates = decoded_updates(tx)?;
        let update = |party: LegRoleKind,
                      action_name: &str,
                      leg_ref: LegRef|
         -> WasmResult<AccountStateResult> {
            let (leaf_index, commitment) = instant_account_update(&updates, party, &leg_ref)
                .ok_or_else(|| {
                    missing(
                        tx,
                        &format!(
                            "AccountStateUpdated ({} of leg {})",
                            action_name, leg_ref.leg_id
                        ),
                    )
                })?;
            Ok(AccountStateResult {
                block_hash: tx.block_hash,
                leaf_index,
                commitment: hex_encode(&commitment.encode()),
            })
        };
        let legs = proof
            .leg_affirmations
            .iter()
            .map(|leg| {
                Ok((
                    update(
                        LegRoleKind::Sender,
                        "InstantSenderAffirmation",
                        leg.sender.leg_ref,
                    )?,
                    update(
                        LegRoleKind::Receiver,
                        "InstantReceiverAffirmation",
                        leg.receiver.leg_ref,
                    )?,
                ))
            })
            .collect::<WasmResult<_>>()?;
        Ok(InstantSettlementResult {
            block_hash: tx.block_hash,
            settlement_ref: proof.settlement_ref(),
            legs,
        })
    }

    /// Leg `legId`'s results: `InvalidInput` for a leg the settlement doesn't have.
    fn leg(&self, leg_id: &JsValue) -> WasmResult<&(AccountStateResult, AccountStateResult)> {
        let leg = parse_u8(leg_id, "legId")?;
        self.legs.get(usize::from(leg)).ok_or_else(|| {
            WasmError::invalid_input(format!(
                "Invalid legId: the settlement has {} legs, not leg {}",
                self.legs.len(),
                leg
            ))
        })
    }
}

#[wasm_bindgen]
impl InstantSettlementResult {
    /// The hash of the block the settlement was created and settled in, as `0x` hex.
    #[wasm_bindgen(js_name = blockHash, unchecked_return_type = "string")]
    pub fn block_hash(&self) -> JsValue {
        block_hash_to_js(&self.block_hash)
    }

    /// The settlement reference, as `0x` hex: the proof's `settlementRef()`.
    #[wasm_bindgen(js_name = settlementRef, unchecked_return_type = "string")]
    pub fn settlement_ref(&self) -> JsValue {
        settlement_ref_to_js(&self.settlement_ref)
    }

    /// The new account state of leg `legId`'s sender: the leaf its instant sender affirmation
    /// inserted, and that leaf's commitment. Commit the sender's pending state with them.
    ///
    /// # Example
    /// ```javascript
    /// const sent = result.senderResult(0);
    /// senderState.commitPendingState(sent.leafIndex(), sent.commitment());
    /// ```
    ///
    /// # Errors
    /// * `InvalidInput` if `legId` isn't an integer from 0 to 255, or the settlement has no leg
    ///   `legId`.
    #[wasm_bindgen(js_name = senderResult)]
    pub fn sender_result(
        &self,
        #[wasm_bindgen(js_name = legId, unchecked_param_type = "number")] leg_id: JsValue,
    ) -> WasmResult<AccountStateResult> {
        Ok(self.leg(&leg_id)?.0.clone())
    }

    /// The new account state of leg `legId`'s receiver, as `senderResult(legId)` gives the
    /// sender's.
    ///
    /// # Example
    /// ```javascript
    /// const received = result.receiverResult(0);
    /// receiverState.commitPendingState(received.leafIndex(), received.commitment());
    /// ```
    ///
    /// # Errors
    /// * `InvalidInput` if `legId` isn't an integer from 0 to 255, or the settlement has no leg
    ///   `legId`.
    #[wasm_bindgen(js_name = receiverResult)]
    pub fn receiver_result(
        &self,
        #[wasm_bindgen(js_name = legId, unchecked_param_type = "number")] leg_id: JsValue,
    ) -> WasmResult<AccountStateResult> {
        Ok(self.leg(&leg_id)?.1.clone())
    }
}

/// The transaction's `AccountStateUpdated` events decoded for the matching helpers in
/// `crate::account`: leaf index, commitment and update action of each, in order.
fn decoded_updates(tx: &Included) -> WasmResult<Vec<DecodedAccountStateUpdate>> {
    tx.events
        .iter()
        .filter_map(|e| match e {
            RuntimeEvent::ConfidentialAssets(ConfidentialAssetsEvent::AccountStateUpdated {
                leaf_index,
                account_commitment,
                update_action,
            }) => Some((leaf_index, account_commitment, update_action)),
            _ => None,
        })
        .map(|(leaf_index, account_commitment, update_action)| {
            Ok(DecodedAccountStateUpdate {
                leaf_index: *leaf_index,
                commitment: from_chain(account_commitment)?,
                action: from_chain(update_action)?,
            })
        })
        .collect()
}

/// The `Chain` error of a transaction with no event answering to `event`, as
/// `Included::last_event` reports a missing one.
fn missing(tx: &Included, event: &str) -> WasmError {
    WasmError::chain(format!(
        "{}: No {} event in the transaction's events (the transaction was included in block {})",
        process_context(tx.what),
        event,
        hex_encode(&tx.block_hash.0)
    ))
}

/// The transaction's `FeeAccountStateUpdated` events decoded: leaf index and commitment each.
fn decoded_fee_updates(tx: &Included) -> WasmResult<Vec<(u64, FeeAccountStateCommitment)>> {
    tx.events
        .iter()
        .filter_map(|e| match e {
            RuntimeEvent::ConfidentialAssets(ConfidentialAssetsEvent::FeeAccountStateUpdated {
                leaf_index,
                fee_account_commitment,
                ..
            }) => Some((leaf_index, fee_account_commitment)),
            _ => None,
        })
        .map(|(leaf_index, commitment)| Ok((*leaf_index, from_chain(commitment)?)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorCode;
    use crate::polymesh_api::types::polymesh_dart::bp::account::{
        AccountStateCommitment, AccountStateUpdateAction,
    };
    use codec::Decode;

    /// A generated chain type decoded from repeated `byte`s.
    fn decoded<T: Decode>(byte: u8) -> T {
        T::decode(&mut &[byte; 64][..]).unwrap()
    }

    fn commitment(byte: u8) -> AccountStateCommitment {
        decoded(byte)
    }

    /// The first `ConfidentialAssets` event variant that `pick` accepts, decoded from zero bytes
    /// (so its collections are empty). For events with too many fields to write out.
    fn zeroed(pick: impl Fn(&ConfidentialAssetsEvent) -> bool) -> ConfidentialAssetsEvent {
        (0..=u8::MAX)
            .filter_map(|variant| {
                let mut bytes = vec![variant];
                bytes.extend([0u8; 1024]);
                ConfidentialAssetsEvent::decode(&mut &bytes[..]).ok()
            })
            .find(pick)
            .expect("the variant decodes from zero bytes")
    }

    fn event(event: ConfidentialAssetsEvent) -> RuntimeEvent {
        RuntimeEvent::ConfidentialAssets(event)
    }

    /// The event v8.2.1 emits for each new account state.
    fn updated(leaf_index: u64, byte: u8) -> RuntimeEvent {
        event(ConfidentialAssetsEvent::AccountStateUpdated {
            leaf_index,
            account_commitment: commitment(byte),
            update_action: AccountStateUpdateAction::SenderAffirmation {
                nullifier: decoded(9),
                leg_ref: decoded(3),
            },
        })
    }

    /// The deprecated event v8.2.1 still emits alongside `AccountStateUpdated`.
    fn leaf_inserted(leaf_index: u64, byte: u8) -> RuntimeEvent {
        event(ConfidentialAssetsEvent::AccountStateLeafInserted {
            leaf_index,
            account_commitment: commitment(byte),
        })
    }

    fn settlement_created(byte: u8) -> RuntimeEvent {
        let mut created =
            zeroed(|e| matches!(e, ConfidentialAssetsEvent::SettlementCreated { .. }));
        if let ConfidentialAssetsEvent::SettlementCreated { settlement_ref, .. } = &mut created {
            *settlement_ref = decoded(byte);
        }
        event(created)
    }

    fn asset_created(id: u32) -> RuntimeEvent {
        let mut created = zeroed(|e| matches!(e, ConfidentialAssetsEvent::AssetCreated { .. }));
        if let ConfidentialAssetsEvent::AssetCreated { asset_id, .. } = &mut created {
            *asset_id = id;
        }
        event(created)
    }

    /// A successful transaction in block `0xabab…` with `events`.
    fn included(what: &'static str, events: Vec<RuntimeEvent>) -> Included {
        Included {
            what,
            block_hash: BlockHash::repeat_byte(0xab),
            events,
        }
    }

    /// Checks that `e` is the error of a successful transaction without its `event`: `Chain`,
    /// naming the event and the block the transaction is in.
    fn assert_missing(e: WasmError, event: &str) {
        assert_eq!(e.code, ErrorCode::Chain, "{}", e);
        assert!(e.message.contains(event), "{}", e);
        assert!(e.message.contains(&"ab".repeat(32)), "{}", e);
    }

    /// The leaf index and the commitment, `0x` hex of the commitment's SCALE encoding.
    fn read(events: &[RuntimeEvent]) -> (u64, String) {
        let result = AccountStateResult::from_included(&included("mint asset", events.to_vec()))
            .expect("an AccountStateUpdated event");
        assert_eq!(result.block_hash, BlockHash::repeat_byte(0xab));
        (result.leaf_index, result.commitment)
    }

    #[test]
    fn leaf_index_from_updated_event() {
        // The chain emits the deprecated event first, then `AccountStateUpdated`.
        let events = [leaf_inserted(7, 1), updated(7, 1)];
        assert_eq!(read(&events), (7, format!("0x{}", "01".repeat(32))));
        // A registration's `AccountAssetRegistration` action reads the same.
        let registration = [event(ConfidentialAssetsEvent::AccountStateUpdated {
            leaf_index: 0,
            account_commitment: commitment(2),
            update_action: AccountStateUpdateAction::AccountAssetRegistration {
                account: decoded(4),
                asset_id: 1,
                counter: 0,
            },
        })];
        assert_eq!(read(&registration), (0, format!("0x{}", "02".repeat(32))));
        // With several, the leaf index and the commitment both come from the last.
        let events = [updated(3, 5), leaf_inserted(9, 6), updated(9, 6)];
        assert_eq!(read(&events), (9, format!("0x{}", "06".repeat(32))));
    }

    #[test]
    fn leaf_index_missing_event_errors() {
        let e = AccountStateResult::from_included(&included("mint asset", vec![])).unwrap_err();
        assert_missing(e, "AccountStateUpdated");
        // The deprecated event alone isn't read.
        let tx = included("sender revert", vec![leaf_inserted(7, 1)]);
        assert_missing(
            AccountStateResult::from_included(&tx).unwrap_err(),
            "AccountStateUpdated",
        );
    }

    /// An instant affirmation executes the settlement in the same transaction, but at v8.2.1 only
    /// the affirming party's state is inserted: `handle_account_state_update_proof` emits one
    /// `AccountStateUpdated`, and executing or finalizing the settlement emits only
    /// `SettlementStatusUpdated`. So the result is this party's leaf.
    #[test]
    fn instant_affirmation_reads_the_affirming_partys_leaf() {
        use crate::polymesh_api::types::pallet_confidential_assets::settlement::SettlementStatus;

        // The events of an instant sender affirmation that executes and finalizes the
        // settlement, in v8.2.1's order: the proof's verification updates the settlement, the
        // account leaf is inserted, and then the affirmation is recorded.
        let events = [
            event(ConfidentialAssetsEvent::SettlementStatusUpdated {
                settlement_ref: decoded(3),
                status: SettlementStatus::Executed,
            }),
            event(ConfidentialAssetsEvent::SettlementStatusUpdated {
                settlement_ref: decoded(3),
                status: SettlementStatus::Finalized,
            }),
            leaf_inserted(12, 4),
            event(ConfidentialAssetsEvent::AccountStateUpdated {
                leaf_index: 12,
                account_commitment: commitment(4),
                update_action: AccountStateUpdateAction::InstantSenderAffirmation {
                    nullifier: decoded(9),
                    leg_ref: decoded(3),
                },
            }),
            event(ConfidentialAssetsEvent::SenderAffirmed {
                leg_ref: decoded(3),
            }),
            event(ConfidentialAssetsEvent::SenderCounterUpdated {
                leg_ref: decoded(3),
            }),
        ];
        assert_eq!(read(&events), (12, format!("0x{}", "04".repeat(32))));
    }

    /// A two-leg `InstantSettlementProof`, for its leg references: leg 0's proofs are a real
    /// sender's and receiver's, and leg 1's are the same proofs relabelled to leg 1.
    fn two_leg_instant_proof() -> NativeInstantSettlementProof {
        use crate::test_support::{mint, settlement_proof, setup};
        use crate::{AccountAssetState, LegCheck};
        use polymesh_dart::{
            InstantSettlementLegAffirmations, SettlementProof as NativeSettlementProof,
        };

        let (mut ledger, asset, mut sender, receiver) = setup("sender", "receiver");
        let minted = mint(&ledger, &mut sender, 100);
        sender.commit(&mut ledger, &minted);
        // Typed, as is the proof in the test below, for the binding coverage check, which would
        // otherwise read their `settlement_ref()` as `CreateSettlementResult.settlementRef`.
        let settlement: NativeSettlementProof =
            settlement_proof(&ledger, &sender, &receiver, &asset, 100);
        let leg_ref = LegRef::new(settlement.settlement_ref(), 0);
        let leg_enc = settlement.legs[0].leg_enc().clone();
        let check = || LegCheck {
            asset_id: asset.asset_id,
            amount: None,
        };
        let send = AccountAssetState::new(sender.state.clone())
            .instant_sender_affirmation(
                &sender.keys,
                &ledger.account_path(sender.leaf_index),
                &leg_ref,
                &leg_enc,
                check(),
                &[],
            )
            .expect("instant sender affirmation proof");
        let receive = AccountAssetState::new(receiver.state.clone())
            .instant_receiver_affirmation(
                &receiver.keys,
                &ledger.account_path(receiver.leaf_index),
                &leg_ref,
                &leg_enc,
                check(),
                &[],
            )
            .expect("instant receiver affirmation proof");
        let leg = |leg_id| {
            let leg_ref = LegRef::new(settlement.settlement_ref(), leg_id);
            let (mut sender, mut receiver) = (send.clone(), receive.clone());
            (sender.leg_ref, receiver.leg_ref) = (leg_ref, leg_ref);
            InstantSettlementLegAffirmations {
                sender,
                receiver,
                mediators: Default::default(),
            }
        };
        let Ok(leg_affirmations) = vec![leg(0), leg(1)].try_into() else {
            panic!("two legs fit in a settlement");
        };
        NativeInstantSettlementProof {
            settlement,
            leg_affirmations,
        }
    }

    /// An instant settlement's result holds each leg's sender's and receiver's new state, matched
    /// by the leg reference and the kind of each `AccountStateUpdated` event, not by the events'
    /// order. A leg without one of them is `Chain`, naming the block.
    #[test]
    fn instant_settlement_reads_each_partys_leaf_by_leg() {
        let proof: NativeInstantSettlementProof = two_leg_instant_proof();
        let settlement = proof.settlement_ref();
        let other = SettlementRef([3; 32]);
        assert_ne!(other, settlement);
        let instant = |sender: bool, settlement, leg, leaf_index, byte| {
            let leg_ref = super::super::to_chain(&LegRef::new(settlement, leg)).unwrap();
            let nullifier = decoded(9);
            event(ConfidentialAssetsEvent::AccountStateUpdated {
                leaf_index,
                account_commitment: commitment(byte),
                update_action: if sender {
                    AccountStateUpdateAction::InstantSenderAffirmation { nullifier, leg_ref }
                } else {
                    AccountStateUpdateAction::InstantReceiverAffirmation { nullifier, leg_ref }
                },
            })
        };
        let events = vec![
            settlement_created(2),
            instant(true, settlement, 1, 10, 1),
            instant(false, settlement, 1, 11, 2),
            // An update of another kind.
            updated(21, 8),
            instant(true, settlement, 0, 12, 3),
            // Another settlement's leg 0, after this one's: the last event of its kind and leg ID.
            instant(true, other, 0, 20, 7),
            instant(false, settlement, 0, 13, 4),
        ];
        let result = InstantSettlementResult::from_included(
            &included("instant settlement", events.clone()),
            &proof,
        )
        .expect("every party's event");
        assert_eq!(result.settlement_ref, settlement);
        assert_eq!(result.block_hash, BlockHash::repeat_byte(0xab));
        let state = |r: &AccountStateResult| (r.leaf_index, r.commitment.clone());
        let hex = |byte: u8| format!("0x{}", hex::encode([byte; 32]));
        let legs: Vec<_> = result
            .legs
            .iter()
            .map(|(sender, receiver)| (state(sender), state(receiver)))
            .collect();
        assert_eq!(
            legs,
            vec![((12, hex(3)), (13, hex(4))), ((10, hex(1)), (11, hex(2))),]
        );

        // Without leg 0's receiver.
        let tx = included("instant settlement", events[..6].to_vec());
        let e = InstantSettlementResult::from_included(&tx, &proof).unwrap_err();
        assert_missing(e, "leg 0");
    }

    /// The JavaScript accessors read a leg by its ID, an integer from 0 to 255, and a leg the
    /// settlement doesn't have is `InvalidInput`.
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn instant_settlement_result_reads_a_leg_by_id() {
        let state = |leaf_index| AccountStateResult {
            block_hash: BlockHash::repeat_byte(0xab),
            leaf_index,
            commitment: format!("0x{}", "01".repeat(32)),
        };
        // The annotation types `result` for the binding coverage check, which matches a call to
        // its class by the variable's declared type: `blockHash` is also another result's.
        let result: InstantSettlementResult = InstantSettlementResult {
            block_hash: BlockHash::repeat_byte(0xab),
            settlement_ref: SettlementRef([2; 32]),
            legs: vec![(state(4), state(5))],
        };
        assert_eq!(
            result.block_hash().as_string(),
            Some(format!("0x{}", "ab".repeat(32)))
        );
        assert_eq!(
            result.settlement_ref().as_string(),
            Some(format!("0x{}", "02".repeat(32)))
        );
        assert_eq!(
            result.sender_result(JsValue::from(0)).unwrap().leaf_index,
            4
        );
        assert_eq!(
            result.receiver_result(JsValue::from(0)).unwrap().leaf_index,
            5
        );
        for bad in [JsValue::from(1), JsValue::from_str("0"), JsValue::from(-1)] {
            assert_eq!(
                result.sender_result(bad.clone()).unwrap_err().code,
                ErrorCode::InvalidInput
            );
            assert_eq!(
                result.receiver_result(bad).unwrap_err().code,
                ErrorCode::InvalidInput
            );
        }
    }

    /// `settlementRef()` is never null: the reference comes from the last `SettlementCreated`
    /// event, and a transaction without one throws `Chain`, naming the block.
    #[test]
    fn settlement_ref_from_the_last_settlement_created_event() {
        let tx = included(
            "create settlement",
            vec![settlement_created(1), updated(3, 5), settlement_created(2)],
        );
        let result = CreateSettlementResult::from_included(&tx).expect("a SettlementCreated");
        assert_eq!(result.settlement_ref, SettlementRef([2; 32]));
        assert_eq!(result.block_hash, BlockHash::repeat_byte(0xab));

        let tx = included("create settlement", vec![updated(3, 5)]);
        let e = CreateSettlementResult::from_included(&tx).unwrap_err();
        assert_missing(e, "SettlementCreated");
    }

    /// `createAsset` reads the last `AssetCreated` event, as the other results read theirs, and
    /// throws `Chain`, naming the block, without one.
    #[test]
    fn asset_id_from_the_last_asset_created_event() {
        let keys = NativeAssetKeys {
            enc_keys: Default::default(),
            mediators: Default::default(),
        };
        let tx = included("create asset", vec![asset_created(4), asset_created(5)]);
        let result = CreateAssetResult::from_included(&tx, keys.clone()).expect("an AssetCreated");
        assert_eq!(result.asset_state.inner.asset_id, 5);
        assert!(!result.asset_state.inner.frozen);
        assert_eq!(result.block_hash, BlockHash::repeat_byte(0xab));

        let tx = included("create asset", vec![settlement_created(1)]);
        let e = CreateAssetResult::from_included(&tx, keys).unwrap_err();
        assert_missing(e, "AssetCreated");
    }

    /// A `FeeAccountStateUpdated` event with the given leaf and commitment.
    fn fee_updated(leaf_index: u64, byte: u8) -> RuntimeEvent {
        let mut updated =
            zeroed(|e| matches!(e, ConfidentialAssetsEvent::FeeAccountStateUpdated { .. }));
        if let ConfidentialAssetsEvent::FeeAccountStateUpdated {
            leaf_index: leaf,
            fee_account_commitment,
            ..
        } = &mut updated
        {
            *leaf = leaf_index;
            *fee_account_commitment = decoded(byte);
        }
        event(updated)
    }

    /// A `RelayerBatchedProofs` event with a successful (`ok`) or failed batch outcome.
    fn relayer_submitted(ok: bool) -> RuntimeEvent {
        use crate::polymesh_api::types::{
            pallet_confidential_assets::pallet::ConfidentialAssetsError,
            sp_runtime::{DispatchError, ModuleError, RuntimeError},
        };
        let mut submitted =
            zeroed(|e| matches!(e, ConfidentialAssetsEvent::RelayerBatchedProofs { .. }));
        if let ConfidentialAssetsEvent::RelayerBatchedProofs { batch_result, .. } = &mut submitted {
            *batch_result = if ok {
                Ok(())
            } else {
                Err(DispatchError::Module(ModuleError(
                    RuntimeError::ConfidentialAssets(ConfidentialAssetsError::InvalidProof),
                )))
            };
        }
        event(submitted)
    }

    #[test]
    fn fee_account_state_result_reads_the_last_fee_update() {
        let tx = included(
            "register fee account",
            vec![fee_updated(2, 6), fee_updated(3, 7)],
        );
        let result = FeeAccountStateResult::from_included(&tx).expect("a fee update");
        assert_eq!(result.leaf_index, 3);
        assert_eq!(result.commitment, format!("0x{}", "07".repeat(32)));
        assert_eq!(result.block_hash, BlockHash::repeat_byte(0xab));

        let listed = FeeAccountStateResult::list_from_included(&tx).expect("fee updates");
        let leaves: Vec<_> = listed
            .iter()
            .map(|r| (r.leaf_index, r.commitment.clone()))
            .collect();
        assert_eq!(
            leaves,
            vec![
                (2, format!("0x{}", "06".repeat(32))),
                (3, format!("0x{}", "07".repeat(32))),
            ]
        );

        let tx = included("fee account top-up", vec![updated(1, 1)]);
        assert_missing(
            FeeAccountStateResult::from_included(&tx).unwrap_err(),
            "FeeAccountStateUpdated",
        );
        assert_missing(
            FeeAccountStateResult::list_from_included(&tx).unwrap_err(),
            "FeeAccountStateUpdated",
        );
    }

    #[test]
    fn relayer_submit_result_reads_the_batch_outcome() {
        let tx = included(
            "relayer submit batched proofs",
            vec![fee_updated(3, 7), relayer_submitted(true), updated(9, 5)],
        );
        let result = RelayerSubmitResult::from_included(&tx).expect("a relayer submission");
        assert!(result.batch_succeeded);
        assert_eq!(result.batch_error, None);
        assert_eq!(result.fee_account_state.leaf_index, 3);
        assert_eq!(result.account_states.len(), 1);
        assert_eq!(result.account_states[0].leaf_index, 9);
        assert_eq!(
            result.account_states[0].commitment,
            format!("0x{}", "05".repeat(32))
        );

        // A failed batch: the fee payment holds, the account updates are reported empty even
        // though the (reverted) events of the batch are in the transaction.
        let tx = included(
            "relayer submit batched proofs",
            vec![fee_updated(3, 7), updated(9, 5), relayer_submitted(false)],
        );
        let result = RelayerSubmitResult::from_included(&tx).expect("a relayer submission");
        assert!(!result.batch_succeeded);
        assert_eq!(
            result.batch_error.as_deref(),
            Some("ConfidentialAssets.InvalidProof")
        );
        assert!(result.account_states.is_empty());

        let tx = included("relayer submit batched proofs", vec![fee_updated(3, 7)]);
        assert_missing(
            RelayerSubmitResult::from_included(&tx).unwrap_err(),
            "RelayerBatchedProofs",
        );
    }

    /// The JavaScript accessors of the fee and relayer results.
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn fee_and_relayer_results_expose_their_fields() {
        let fee: FeeAccountStateResult = FeeAccountStateResult {
            block_hash: BlockHash::repeat_byte(0xab),
            leaf_index: 4,
            commitment: format!("0x{}", "07".repeat(32)),
        };
        assert_eq!(
            fee.block_hash().as_string(),
            Some(format!("0x{}", "ab".repeat(32)))
        );
        assert_eq!(fee.leaf_index(), 4);
        assert_eq!(fee.commitment(), format!("0x{}", "07".repeat(32)));

        let account = AccountStateResult {
            block_hash: BlockHash::repeat_byte(0xab),
            leaf_index: 9,
            commitment: format!("0x{}", "05".repeat(32)),
        };
        let result: RelayerSubmitResult = RelayerSubmitResult {
            block_hash: BlockHash::repeat_byte(0xab),
            fee_account_state: fee,
            batch_succeeded: false,
            batch_error: Some("ConfidentialAssets.InvalidProof".to_string()),
            account_states: vec![account.clone()],
        };
        assert_eq!(
            result.block_hash().as_string(),
            Some(format!("0x{}", "ab".repeat(32)))
        );
        assert_eq!(result.fee_account_state().leaf_index(), 4);
        assert!(!result.batch_succeeded());
        assert_eq!(
            result.batch_error().as_deref(),
            Some("ConfidentialAssets.InvalidProof")
        );
        let states = result.account_states();
        assert_eq!(states.len(), 1);
        assert_eq!(states[0].leaf_index(), account.leaf_index());
        assert_eq!(states[0].commitment(), account.commitment());
    }
}
