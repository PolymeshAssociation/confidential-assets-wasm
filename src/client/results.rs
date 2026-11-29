//! The results of `PolymeshSigner` transactions, each read from an [`Included`] transaction's
//! events. A missing expected event is `Chain`, naming the block the transaction is in.

use crate::polymesh_api::types::{
    polymesh_dart::bp::account::AccountStateCommitment,
    runtime::{events::ConfidentialAssetsEvent, RuntimeEvent},
};
use crate::{asset::AssetState, WasmError, WasmResult};
use codec::Encode;
use polymesh_api_client::BlockHash;
use polymesh_dart::{AssetKeys as NativeAssetKeys, AssetState as NativeAssetState, SettlementRef};
use wasm_bindgen::prelude::*;

use super::from_chain;
use super::submit::{last_event, Included};
use crate::convert::{block_hash_to_js, parse_u32, settlement_ref_to_js};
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
    /// such event is `Chain`, and so is a reference that doesn't convert: either way the
    /// transaction has landed, and the message names its block.
    pub(crate) fn from_included(tx: &Included) -> WasmResult<Self> {
        let settlement_ref = tx
            .last_event(|event| match event {
                RuntimeEvent::ConfidentialAssets(ConfidentialAssetsEvent::SettlementCreated {
                    settlement_ref,
                    ..
                }) => Some(settlement_ref.clone()),
                _ => None,
            })
            .ok_or_else(|| tx.missing_event("SettlementCreated"))?;
        Ok(CreateSettlementResult {
            block_hash: tx.block_hash,
            settlement_ref: from_chain(&settlement_ref)
                .map_err(|e| tx.bad_event("SettlementCreated", &e.message))?,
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
/// const result = await issuer.createAsset("My Asset", "MYA", 6, [], [auditorKey], "My Confidential Asset");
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
        let asset_id = tx
            .last_event(|event| match event {
                RuntimeEvent::ConfidentialAssets(ConfidentialAssetsEvent::AssetCreated {
                    asset_id,
                    ..
                }) => Some(*asset_id),
                _ => None,
            })
            .ok_or_else(|| tx.missing_event("AssetCreated"))?;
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
/// After a successful account state transaction, use the `leafIndex()` to update your local
/// `AccountAssetState`: `setLeafIndex(leafIndex)` after a registration,
/// `commitPendingState(leafIndex)` after the other transactions. This keeps your local state
/// synchronized with the on-chain state.
///
/// # Example
/// ```javascript
/// const results = await issuer.mintAsset(proof);
/// const blockHash = results.blockHash();
/// const newLeafIndex = results.leafIndex();
///
/// // Update local state
/// accountState.commitPendingState(newLeafIndex);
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
    /// event (see [`account_state_from_events`]). No such event is `Chain`.
    pub(crate) fn from_included(tx: &Included) -> WasmResult<Self> {
        let (leaf_index, commitment) =
            account_state_from_events(&tx.events).ok_or_else(|| tx.missing_event(UPDATED))?;
        Ok(AccountStateResult {
            block_hash: tx.block_hash,
            leaf_index,
            commitment,
        })
    }
}

/// The event an account-state transaction's result is read from.
const UPDATED: &str = "AccountStateUpdated";

/// The leaf index and commitment of the account state a transaction inserted, both from its last
/// `ConfidentialAssets.AccountStateUpdated` event, or `None` without one. The commitment is the
/// `0x`-prefixed lowercase hex of its SCALE encoding (as `AccountAssetState.commitment()`). The
/// deprecated `AccountStateLeafInserted` event is not read.
pub(crate) fn account_state_from_events(events: &[RuntimeEvent]) -> Option<(u64, String)> {
    last_event(events, |event| match event {
        RuntimeEvent::ConfidentialAssets(ConfidentialAssetsEvent::AccountStateUpdated {
            leaf_index,
            account_commitment,
            ..
        }) => Some((*leaf_index, commitment_hex(account_commitment))),
        _ => None,
    })
}

fn commitment_hex(commitment: &AccountStateCommitment) -> String {
    hex_encode(&commitment.encode())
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
    /// state), `accountState.commitPendingState(leafIndex)` after the other transactions. This
    /// keeps your local state synchronized with the on-chain account tree.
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
    /// accountState.commitPendingState(minted.leafIndex());
    /// ```
    #[wasm_bindgen(js_name = leafIndex)]
    pub fn leaf_index(&self) -> u64 {
        self.leaf_index
    }

    /// Get the commitment of the new account state, from the same `AccountStateUpdated` event as
    /// `leafIndex()`.
    ///
    /// The commitment is `0x` + the lowercase hex of the SCALE-encoded `AccountStateCommitment`
    /// (32 bytes), the form `AccountAssetState.commitment()` returns. After
    /// `commitPendingState(leafIndex)` (or `setLeafIndex` after a registration), the local state's
    /// `commitment()` equals it.
    ///
    /// # Example
    /// ```javascript
    /// const results = await signer.mintAsset(mintingProof);
    /// accountState.commitPendingState(results.leafIndex());
    /// console.assert(accountState.commitment() === results.commitment());
    /// ```
    #[wasm_bindgen(js_name = commitment)]
    pub fn commitment(&self) -> String {
        self.commitment.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorCode;
    use crate::polymesh_api::types::polymesh_dart::bp::account::AccountStateUpdateAction;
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

    /// The error for a successful transaction without its `event`.
    fn missing(what: &str, event: &str) -> String {
        format!(
            "Failed to process {} transaction: No {} event in the transaction's events (the \
             transaction was included in block 0x{}; is the node Polymesh v8.2.1?)",
            what,
            event,
            "ab".repeat(32)
        )
    }

    #[test]
    fn leaf_index_from_updated_event() {
        // The chain emits the deprecated event first, then `AccountStateUpdated`.
        let events = [leaf_inserted(7, 1), updated(7, 1)];
        assert_eq!(
            account_state_from_events(&events),
            Some((7, format!("0x{}", "01".repeat(32))))
        );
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
        assert_eq!(
            account_state_from_events(&registration),
            Some((0, format!("0x{}", "02".repeat(32))))
        );
        // With several, the leaf index and the commitment both come from the last.
        let events = [updated(3, 5), leaf_inserted(9, 6), updated(9, 6)];
        assert_eq!(
            account_state_from_events(&events),
            Some((9, format!("0x{}", "06".repeat(32))))
        );
        let result = AccountStateResult::from_included(&included("mint asset", events.to_vec()))
            .expect("an AccountStateUpdated event");
        assert_eq!(result.leaf_index, 9);
        assert_eq!(result.commitment, format!("0x{}", "06".repeat(32)));
        assert_eq!(result.block_hash, BlockHash::repeat_byte(0xab));
    }

    #[test]
    fn leaf_index_missing_event_errors() {
        let e = AccountStateResult::from_included(&included("mint asset", vec![])).unwrap_err();
        assert_eq!(e.code, ErrorCode::Chain);
        assert_eq!(e.message, missing("mint asset", "AccountStateUpdated"));
        // The deprecated event alone isn't read.
        let tx = included("sender revert", vec![leaf_inserted(7, 1)]);
        let e = AccountStateResult::from_included(&tx).unwrap_err();
        assert_eq!(e.code, ErrorCode::Chain);
        assert_eq!(e.message, missing("sender revert", "AccountStateUpdated"));
    }

    /// An instant affirmation executes the settlement in the same transaction, but at v8.2.1 only
    /// the affirming party's state is inserted: `handle_account_state_update_proof` emits one
    /// `AccountStateUpdated`, and executing or finalizing the settlement emits only
    /// `SettlementStatusUpdated`. So the result is this party's leaf, whichever events come
    /// before or after it.
    #[test]
    fn instant_affirmation_reads_the_affirming_partys_leaf() {
        use crate::polymesh_api::types::pallet_confidential_assets::settlement::SettlementStatus;

        // The events of an instant sender affirmation that executes and finalizes the
        // settlement. This is not v8.2.1's order: v8.2.1 emits `SettlementStatusUpdated`
        // (`Executed`, then `Finalized`) before `LeafInserted` and `AccountStateUpdated`. The
        // result doesn't depend on the order.
        let events = [
            leaf_inserted(12, 4),
            event(ConfidentialAssetsEvent::AccountStateUpdated {
                leaf_index: 12,
                account_commitment: commitment(4),
                update_action: AccountStateUpdateAction::InstantSenderAffirmation {
                    nullifier: decoded(9),
                    leg_ref: decoded(3),
                },
            }),
            event(ConfidentialAssetsEvent::SettlementStatusUpdated {
                settlement_ref: decoded(3),
                status: SettlementStatus::Executed,
            }),
            event(ConfidentialAssetsEvent::SettlementStatusUpdated {
                settlement_ref: decoded(3),
                status: SettlementStatus::Finalized,
            }),
            event(ConfidentialAssetsEvent::SenderAffirmed {
                leg_ref: decoded(3),
            }),
            event(ConfidentialAssetsEvent::SenderCounterUpdated {
                leg_ref: decoded(3),
            }),
        ];
        assert_eq!(
            account_state_from_events(&events),
            Some((12, format!("0x{}", "04".repeat(32))))
        );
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
        assert_eq!(e.code, ErrorCode::Chain);
        assert_eq!(e.message, missing("create settlement", "SettlementCreated"));
    }

    /// A settlement reference that doesn't convert is `Chain`, not `DecodeFailed`: the
    /// transaction has landed, so a caller mustn't read the error as "nothing was submitted" and
    /// create the settlement again. The message names the block. (A 32-byte reference always
    /// converts, so this is the error `from_included` builds, checked directly.)
    #[test]
    fn a_settlement_ref_that_does_not_convert_is_chain() {
        let tx = included("create settlement", vec![]);
        let e = tx.bad_event("SettlementCreated", "cause");
        assert_eq!(e.code, ErrorCode::Chain);
        assert_eq!(
            e.message,
            format!(
                "Failed to process create settlement transaction: The SettlementCreated event \
                 doesn't convert: cause (the transaction was included in block 0x{})",
                "ab".repeat(32)
            )
        );
        // The conversion itself fails with `DecodeFailed`, which `from_included` doesn't keep.
        let short: WasmResult<SettlementRef> = from_chain(&[0u8; 31]);
        let cause = short.unwrap_err();
        assert_eq!(cause.code, ErrorCode::DecodeFailed);
        assert_eq!(
            tx.bad_event("SettlementCreated", &cause.message).code,
            ErrorCode::Chain
        );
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
        assert_eq!(e.code, ErrorCode::Chain);
        assert_eq!(e.message, missing("create asset", "AssetCreated"));
    }
}

/// Transaction results for executing an instant settlement.
///
/// Every leg inserts the sender's and then the receiver's new account leaf, so the leaf indices
/// are in that order.
#[wasm_bindgen]
#[derive(Clone, Debug)]
pub struct InstantSettlementResult {
    pub(crate) block_hash: BlockHash,
    pub(crate) settlement_ref: SettlementRef,
    pub(crate) leaf_indices: Vec<u64>,
}

impl InstantSettlementResult {
    /// The settlement of the transaction's last `ConfidentialAssets.SettlementCreated` event, and
    /// the leaf index of every `AccountStateLeafInserted` event, in order. No settlement event is
    /// `Chain`; a reference that doesn't convert is `DecodeFailed`.
    pub(crate) fn from_included(tx: &Included) -> WasmResult<Self> {
        let settlement_ref = tx
            .last_event(|event| match event {
                RuntimeEvent::ConfidentialAssets(ConfidentialAssetsEvent::SettlementCreated {
                    settlement_ref,
                    ..
                }) => Some(settlement_ref.clone()),
                _ => None,
            })
            .ok_or_else(|| tx.missing_event("SettlementCreated"))?;
        let leaf_indices = tx
            .events
            .iter()
            .filter_map(|event| match event {
                RuntimeEvent::ConfidentialAssets(
                    ConfidentialAssetsEvent::AccountStateLeafInserted { leaf_index, .. },
                ) => Some(*leaf_index),
                _ => None,
            })
            .collect();
        Ok(InstantSettlementResult {
            block_hash: tx.block_hash,
            settlement_ref: from_chain(&settlement_ref).map_err(|e| tx.fail(e))?,
            leaf_indices,
        })
    }

    fn leaf_index(&self, position: usize) -> WasmResult<u64> {
        self.leaf_indices.get(position).copied().ok_or_else(|| {
            WasmError::invalid_input(format!(
                "Instant settlement inserted only {} account leaves",
                self.leaf_indices.len()
            ))
        })
    }
}

#[wasm_bindgen]
impl InstantSettlementResult {
    /// Gets the block hash where the settlement executed.
    #[wasm_bindgen(js_name = blockHash, unchecked_return_type = "string")]
    pub fn block_hash(&self) -> JsValue {
        block_hash_to_js(&self.block_hash)
    }

    /// Gets the settlement reference.
    #[wasm_bindgen(js_name = settlementRef, unchecked_return_type = "string")]
    pub fn settlement_ref(&self) -> JsValue {
        settlement_ref_to_js(&self.settlement_ref)
    }

    /// Gets every new account leaf index, the sender's then the receiver's for each leg.
    #[wasm_bindgen(js_name = leafIndices)]
    pub fn leaf_indices(&self) -> Vec<u64> {
        self.leaf_indices.clone()
    }

    /// Gets the sender's new account leaf index for leg `leg_id`.
    ///
    /// # Errors
    /// * Throws an `InvalidInput` error if `leg_id` is not an integer from 0 to 2^32 - 1, or the
    ///   transaction has no leaf for that leg.
    #[wasm_bindgen(js_name = senderLeafIndex)]
    pub fn sender_leaf_index(
        &self,
        #[wasm_bindgen(js_name = legId, unchecked_param_type = "number")] leg_id: JsValue,
    ) -> Result<u64, JsValue> {
        let leg_id = parse_u32(&leg_id, "legId")?;
        Ok(self.leaf_index(2 * leg_id as usize)?)
    }

    /// Gets the receiver's new account leaf index for leg `leg_id`.
    ///
    /// # Errors
    /// * Throws an `InvalidInput` error if `leg_id` is not an integer from 0 to 2^32 - 1, or the
    ///   transaction has no leaf for that leg.
    #[wasm_bindgen(js_name = receiverLeafIndex)]
    pub fn receiver_leaf_index(
        &self,
        #[wasm_bindgen(js_name = legId, unchecked_param_type = "number")] leg_id: JsValue,
    ) -> Result<u64, JsValue> {
        let leg_id = parse_u32(&leg_id, "legId")?;
        Ok(self.leaf_index(2 * leg_id as usize + 1)?)
    }
}
