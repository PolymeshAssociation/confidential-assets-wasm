//! Fee accounts: their state, registration and top-up proofs, batched proofs, and relayer
//! payments.

use codec::Encode;
use polymesh_dart::{
    Balance, BatchedFeeAccountRegistrationProof as NativeBatchedFeeAccountRegistrationProof,
    BatchedFeeAccountTopupProof as NativeBatchedFeeAccountTopupProof,
    BatchedProof as NativeBatchedProof, BatchedProofs as NativeBatchedProofs,
    FeeAccountAssetState as NativeFeeAccountAssetState,
    FeeAccountRegistrationProof as NativeFeeAccountRegistrationProof,
    FeeAccountState as NativeFeeAccountState, FeeAccountStateCommitment, FeeAccountStateNullifier,
    FeeAccountTopupProof as NativeFeeAccountTopupProof,
    FeePaymentWithBatchedProofs as NativeFeePaymentWithBatchedProofs,
};
use wasm_bindgen::prelude::*;

use crate::convert::{
    balance_to_js, name_field, optional, parse_account_id, parse_balance, parse_did, parse_string,
    parse_u64, parse_u8, parse_uint8_array, PlainObject,
};
use crate::core::codec::hex_encode;
use crate::core::state_format::{decode_state, encode_state, FEE_ACCOUNT_STATE};
use crate::recovery::bindings::parse_count;
use crate::recovery::fee::{
    apply_observed_fee_transition, derive_initial_fee_state, fee_commitment_from_hex,
    upcoming_fee_nullifiers, FeeTransitionKind,
};
use crate::{
    AccountKeys, DidLike, FeeAccountLeafPathAndRoot, InstantReceiverAffirmationProof,
    InstantSenderAffirmationProof, InstantSettlementProof, MediatorAffirmationProof,
    ReceiverAffirmationProof, ReceiverClaimProof, ReceiverRevertAffirmationProof,
    SenderAffirmationProof, SenderCounterUpdateProof, SenderRevertAffirmationProof,
    SettlementProof, WasmError, WasmResult,
};

/// An account's fee account state: its confidential fee balance for relayer payments, and the
/// proofs that top it up and pay from it.
///
/// Like [`super::account::AccountAssetState`], a proof that changes it leaves
/// the new state pending: commit it with `commitPendingState` once the transaction lands, or
/// discard it with `discardPendingState`.
///
/// # Example
/// ```javascript
/// const registration = keys.feeAccountRegistration(1000n, did);
/// const feeState = registration.feeAccountState();
/// feeState.setLeafIndex(feeLeafIndex);
/// ```
#[wasm_bindgen]
#[derive(Clone)]
pub struct FeeAccountState {
    pub(crate) inner: NativeFeeAccountAssetState,
    /// The account's leaf in the fee account curve tree; `None` until it is set.
    pub(crate) leaf_index: Option<u64>,
}

impl FeeAccountState {
    /// Decodes a state saved by `toBytes`, as `fromBytes` does. For Rust callers.
    pub fn from_bytes(bytes: &[u8]) -> WasmResult<FeeAccountState> {
        decode_state(&FEE_ACCOUNT_STATE, bytes)
            .map(|(inner, leaf_index)| FeeAccountState { inner, leaf_index })
    }

    pub fn new(inner: NativeFeeAccountAssetState) -> Self {
        FeeAccountState {
            inner,
            leaf_index: None,
        }
    }

    /// Sets the leaf index, as `setLeafIndex` does. For Rust callers.
    pub fn set_leaf_index(&mut self, leaf_index: u64) {
        self.leaf_index = Some(leaf_index);
    }

    /// Commits the pending state and sets the leaf index to `leaf_index`, as
    /// `commitPendingState` does, if the pending state's commitment is `commitment`. Fails,
    /// changing nothing, with `NoPendingState` if there is no pending state, and with
    /// `CommitmentMismatch` if its commitment isn't `commitment`. For Rust callers.
    pub fn commit_pending_state(
        &mut self,
        leaf_index: u64,
        commitment: &FeeAccountStateCommitment,
    ) -> WasmResult<()> {
        let pending = self.inner.pending_state.as_ref().ok_or_else(|| {
            WasmError::no_pending_state(
                "There is no pending state to commit; build a proof first, or use \
                 setLeafIndex() after registration",
            )
        })?;
        let pending_commitment = pending
            .commitment()
            .map_err(|e| WasmError::internal(format!("Failed to compute commitment: {}", e)))?;
        if pending_commitment != *commitment {
            return Err(WasmError::commitment_mismatch(format!(
                "The pending state's commitment is {}, not {}",
                hex_encode(&pending_commitment.encode()),
                hex_encode(&commitment.encode())
            )));
        }
        self.inner
            .commit_pending_state()
            .map_err(|e| WasmError::internal(format!("Failed to commit pending state: {}", e)))?;
        self.leaf_index = Some(leaf_index);
        Ok(())
    }

    /// Replays one observed update with [`apply_observed_fee_transition`] and, if it is accepted,
    /// sets the leaf index to `leaf_index`. On any error nothing changes, the leaf index included.
    pub(crate) fn apply_observed(
        &mut self,
        kind: FeeTransitionKind,
        amount: Balance,
        expected: &FeeAccountStateCommitment,
        leaf_index: u64,
    ) -> WasmResult<()> {
        apply_observed_fee_transition(&mut self.inner, kind, amount, expected)?;
        self.leaf_index = Some(leaf_index);
        Ok(())
    }
}

/// Prints the fee balance and leaf only; `rho` and `randomness` are `<redacted>`.
impl std::fmt::Debug for FeeAccountState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FeeAccountState")
            .field("balance", &self.inner.current_state.balance)
            .field("leaf_index", &self.leaf_index)
            .field("has_pending_state", &self.inner.pending_state.is_some())
            .field("secrets", &format_args!("<redacted>"))
            .finish()
    }
}

#[wasm_bindgen]
impl FeeAccountState {
    /// Serializes the fee account state, so it can be stored off-chain and restored later with
    /// `fromBytes()`.
    ///
    /// The bytes are versioned: the 4-byte magic `DWFS`, a 1-byte format version (currently 1),
    /// then the SCALE-encoded state and leaf index.
    #[wasm_bindgen(js_name = toBytes)]
    pub fn to_bytes(&self) -> Vec<u8> {
        encode_state(&FEE_ACCOUNT_STATE, &self.inner, self.leaf_index)
    }

    /// Deserializes a fee account state written by `toBytes()`.
    ///
    /// # Arguments
    /// * `bytes` - A `Uint8Array` from `toBytes()`.
    ///
    /// # Errors
    /// * `UnsupportedStateVersion` if the bytes aren't a fee account state saved by this library
    ///   or carry an unknown format version. Run state recovery instead
    ///   (`AccountKeys.deriveFeeAccountState` and `upcomingNullifiers`, then
    ///   `applyObservedTransition`, as in `docs/RECOVERY.md`).
    /// * `DecodeFailed` if the bytes are corrupted or truncated.
    /// * `TrailingBytes` if data follows the state.
    #[wasm_bindgen(js_name = fromBytes)]
    pub fn from_bytes_js(
        #[wasm_bindgen(unchecked_param_type = "Uint8Array")] bytes: JsValue,
    ) -> Result<FeeAccountState, JsValue> {
        Ok(Self::from_bytes(&parse_uint8_array(&bytes)?)?)
    }

    /// Gets the leaf index of this fee account in the fee account curve tree. It is `undefined`
    /// until `setLeafIndex` or `commitPendingState` sets it.
    #[wasm_bindgen(js_name = leafIndex)]
    pub fn leaf_index(&self) -> Option<u64> {
        self.leaf_index
    }

    /// Sets the leaf index without touching the pending state.
    ///
    /// Use it after registering the fee account: a registration state has no pending state to
    /// commit, so `commitPendingState()` would throw.
    ///
    /// # Arguments
    /// * `leafIndex` - The leaf index from the transaction results, a `bigint` from 0 to
    ///   2^64 - 1.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if `leafIndex` isn't a `bigint` from 0 to 2^64 - 1. The leaf index
    ///   is left unchanged.
    #[wasm_bindgen(js_name = setLeafIndex)]
    pub fn set_leaf_index_js(
        &mut self,
        #[wasm_bindgen(js_name = leafIndex, unchecked_param_type = "bigint")] leaf_index: JsValue,
    ) -> Result<(), JsValue> {
        self.set_leaf_index(parse_u64(&leaf_index, "leafIndex")?);
        Ok(())
    }

    /// The current state's confidential fee balance. A pending state's balance counts only once
    /// it is committed.
    #[wasm_bindgen(js_name = balance, unchecked_return_type = "bigint")]
    pub fn balance(&self) -> JsValue {
        balance_to_js(self.inner.current_state.balance)
    }

    /// Gets the commitment of the current fee state: the leaf the chain stores in the fee
    /// account curve tree for it, as `0x` + the lowercase hex of its 32-byte SCALE encoding.
    ///
    /// # Errors
    /// * Throws `Internal` if the state is corrupted and has no valid commitment.
    #[wasm_bindgen(js_name = commitment)]
    pub fn commitment(&self) -> WasmResult<String> {
        fee_commitment_hex(&self.inner.current_state)
    }

    /// Gets the nullifier of the current fee state: the value the chain records when a proof
    /// spends this state, as `0x` + the lowercase hex of its 32-byte SCALE encoding.
    ///
    /// # Errors
    /// * Throws `Internal` if the state is corrupted and has no valid nullifier.
    #[wasm_bindgen(js_name = nullifier)]
    pub fn nullifier(&self) -> WasmResult<String> {
        let nullifier = self
            .inner
            .current_state
            .nullifier()
            .map_err(|e| WasmError::internal(format!("Failed to compute nullifier: {}", e)))?;
        Ok(hex_encode(&nullifier.encode()))
    }

    /// Gets the commitment of the pending state, encoded as by `commitment()`, or `undefined` if
    /// there is no pending state.
    ///
    /// # Errors
    /// * Throws `Internal` if the pending state is corrupted and has no valid commitment.
    #[wasm_bindgen(js_name = pendingCommitment)]
    pub fn pending_commitment(&self) -> WasmResult<Option<String>> {
        self.inner
            .pending_state
            .as_ref()
            .map(fee_commitment_hex)
            .transpose()
    }

    /// Whether there is a pending state change that hasn't been committed yet.
    #[wasm_bindgen(js_name = hasPendingState)]
    pub fn has_pending_state(&self) -> bool {
        self.inner.pending_state.is_some()
    }

    /// Commits the pending state change to the current state and sets the leaf index.
    ///
    /// Commits only if the pending state's commitment is `commitment`, the leaf the transaction
    /// inserted. On any error the state, the pending state and the leaf index are left unchanged.
    ///
    /// # Arguments
    /// * `leafIndex` - The new leaf index from the transaction results, a `bigint`.
    /// * `commitment` - The leaf the transaction inserted, as a hex string (32 bytes), as
    ///   `pendingCommitment()` returns it.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if `leafIndex` isn't a `bigint` from 0 to 2^64 - 1, or if
    ///   `commitment` isn't a string of hex.
    /// * Throws `DecodeFailed` if `commitment` is hex of a length other than 32 bytes.
    /// * Throws `NoPendingState` if there is no pending state (use `setLeafIndex()` after
    ///   registration).
    /// * Throws `CommitmentMismatch` if the pending state's commitment isn't `commitment`.
    #[wasm_bindgen(js_name = commitPendingState)]
    pub fn commit_pending_state_js(
        &mut self,
        #[wasm_bindgen(js_name = leafIndex, unchecked_param_type = "bigint")] leaf_index: JsValue,
        #[wasm_bindgen(unchecked_param_type = "string")] commitment: JsValue,
    ) -> Result<(), JsValue> {
        let leaf_index = parse_u64(&leaf_index, "leafIndex")?;
        let commitment = parse_string(&commitment, "commitment")
            .and_then(|s| fee_commitment_from_hex(&s))
            .map_err(|e| name_field("commitment", e))?;
        Ok(self.commit_pending_state(leaf_index, &commitment)?)
    }

    /// Drops the pending state change, keeping the current state and the leaf index.
    ///
    /// # Returns
    /// `true` if a pending state was dropped, `false` if there was none.
    #[wasm_bindgen(js_name = discardPendingState)]
    pub fn discard_pending_state(&mut self) -> bool {
        self.inner.pending_state.take().is_some()
    }

    /// Computes the nullifiers of this state and of the states after it: entry `i` is the
    /// nullifier of the state after `i` more state changes. Entry 0 is `nullifier()`.
    ///
    /// # Arguments
    /// * `count` - How many nullifiers to compute: a number that is an integer from 1 to 256.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if `count` isn't a number that is an integer from 1 to 256.
    #[wasm_bindgen(js_name = upcomingNullifiers)]
    pub fn upcoming_nullifiers(
        &self,
        #[wasm_bindgen(unchecked_param_type = "number")] count: JsValue,
    ) -> Result<Vec<String>, JsValue> {
        let count = parse_count(&count)?;
        let nullifiers = upcoming_fee_nullifiers(&self.inner.current_state, count)?;
        Ok(nullifiers.iter().map(|n| hex_encode(&n.encode())).collect())
    }

    /// Replays one fee account state update observed on chain, and accepts it only if it
    /// reproduces the leaf the chain inserted. On any error, nothing changes.
    ///
    /// # Arguments
    /// * `transition` - A `FeeObservedTransition`, a plain object. Other properties are ignored.
    ///   * `kind` - `"FeeAccountTopup"` or `"FeePayment"`.
    ///   * `amount` - A `BalanceLike`: the amount the update moved. Required.
    ///   * `newCommitment` - The leaf the update inserted, as a hex string (32 bytes), as
    ///     `commitment()` returns it.
    ///   * `leafIndex` - That leaf's index, a `bigint`.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if `transition` isn't a plain object, if a field has the wrong
    ///   type, if `newCommitment` isn't hex, or if the amount would take the balance out of
    ///   range.
    /// * Throws `UnknownTransitionKind` for any other `kind`.
    /// * Throws `DecodeFailed` if `newCommitment` is hex of a length other than 32 bytes.
    /// * Throws `CommitmentMismatch` if the new state's commitment isn't `newCommitment`.
    #[wasm_bindgen(js_name = applyObservedTransition)]
    pub fn apply_observed_transition(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "FeeObservedTransition")] transition: JsValue,
    ) -> Result<(), JsValue> {
        let t = parse_fee_observed_transition(&transition)?;
        self.apply_observed(t.kind, t.amount, &t.new_commitment, t.leaf_index)?;
        Ok(())
    }

    /// Builds a top-up proof for this fee account, as a one-proof
    /// `BatchedFeeAccountTopupProof`, or merged with others from the same root block by
    /// `BatchedFeeAccountTopupProof.merge()`.
    ///
    /// The proof is built for the caller's DID as its context, as the chain verifies top-ups.
    ///
    /// # Arguments
    /// * `keys` - The fee account's keys.
    /// * `path` - The curve tree path from the fee account leaf to the tree root.
    /// * `amount` - The amount to add, a `BalanceLike`.
    /// * `did` - The identity ID of the account paying for the top-up transaction.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if `amount` or `did` is malformed.
    /// * Throws `ProofFailed` if proof generation fails.
    #[wasm_bindgen(js_name = topupProof)]
    pub fn topup_proof(
        &mut self,
        keys: &AccountKeys,
        path: &FeeAccountLeafPathAndRoot,
        #[wasm_bindgen(unchecked_param_type = "BalanceLike")] amount: JsValue,
        did: DidLike,
    ) -> Result<BatchedFeeAccountTopupProof, JsValue> {
        let amount = parse_balance(&amount, "amount")?;
        let did = parse_did(&did)?;
        let proof = NativeFeeAccountTopupProof::new(
            &mut rand::rngs::OsRng,
            &keys.inner.acct,
            &mut self.inner,
            amount,
            &did.0[..],
            &path.path,
        )
        .map_err(|e| {
            WasmError::proof_failed(format!(
                "Failed to generate fee account top-up proof: {}",
                e
            ))
        })?;
        let proofs = bounded_collections::BoundedVec::truncate_from(vec![proof]);
        Ok(BatchedFeeAccountTopupProof {
            inner: NativeBatchedFeeAccountTopupProof {
                root_block: path.path.block_number,
                proofs,
            },
        })
    }

    /// The relayer batch context of the current fee state, to build a relayer batch's proofs
    /// with: pass it as each proof's `submitter`, then pay for the batch with `feePaymentProof`.
    ///
    /// # Errors
    /// * Throws `Internal` if the state is corrupted and has no valid nullifier.
    #[wasm_bindgen(js_name = relayerContext)]
    pub fn relayer_context(&self) -> Result<RelayerContext, JsValue> {
        let nullifier = self
            .inner
            .current_state
            .nullifier()
            .map_err(|e| WasmError::internal(format!("Failed to compute nullifier: {}", e)))?;
        Ok(RelayerContext { nullifier })
    }

    /// Builds the fee payment proof that pays a relayer for a batch of proofs with this fee
    /// account.
    ///
    /// The batch's proofs must have been built with `submitter` set to the `context` of the
    /// current fee state (`relayerContext()`); a top-up or payment in between makes this throw.
    ///
    /// # Arguments
    /// * `keys` - The fee account's keys.
    /// * `path` - The curve tree path from the fee account leaf to the tree root.
    /// * `batch` - The batched proofs the payment pays for, built by `BatchedProofsBuilder`.
    /// * `amount` - The fee amount to pay, a `BalanceLike`.
    /// * `relayer` - The relayer account that will submit the batch, an `AccountIdLike`.
    ///   `null` is a broadcast payment anyone can submit.
    /// * `context` - The `RelayerContext` the batch's proofs were built with.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if `amount` or `relayer` is malformed, or if `context` isn't
    ///   this state's current relayer context.
    /// * Throws `ProofFailed` if proof generation fails.
    #[wasm_bindgen(js_name = feePaymentProof)]
    pub fn fee_payment_proof(
        &mut self,
        keys: &AccountKeys,
        path: &FeeAccountLeafPathAndRoot,
        batch: &BatchedProofs,
        #[wasm_bindgen(unchecked_param_type = "BalanceLike")] amount: JsValue,
        #[wasm_bindgen(unchecked_param_type = "AccountIdLike | null")] relayer: JsValue,
        context: &RelayerContext,
    ) -> Result<FeePaymentWithBatchedProofs, JsValue> {
        let amount = parse_balance(&amount, "amount")?;
        let current = self
            .inner
            .current_state
            .nullifier()
            .map_err(|e| WasmError::internal(format!("Failed to compute nullifier: {}", e)))?;
        if context.nullifier != current {
            return Err(WasmError::invalid_input(
                "the fee account state changed since relayerContext(); rebuild the batch's proofs \
                 with a new context",
            )
            .into());
        }
        let relayer =
            optional(Some(relayer), parse_account_id).map_err(|e| name_field("relayer", e))?;
        let inner = NativeFeePaymentWithBatchedProofs::new(
            &mut rand::rngs::OsRng,
            &keys.inner.acct,
            batch.inner.clone(),
            &mut self.inner,
            relayer.as_ref().map(|a| &a[..]),
            amount,
            &path.path,
        )
        .map_err(|e| {
            WasmError::proof_failed(format!("Failed to generate fee payment proof: {}", e))
        })?;
        Ok(FeePaymentWithBatchedProofs { inner })
    }
}

fn fee_commitment_hex(state: &NativeFeeAccountState) -> WasmResult<String> {
    let commitment = state
        .commitment()
        .map_err(|e| WasmError::internal(format!("Failed to compute commitment: {}", e)))?;
    Ok(hex_encode(&commitment.encode()))
}

/// A `FeeObservedTransition` argument, parsed.
struct FeeObservedTransition {
    kind: FeeTransitionKind,
    amount: Balance,
    new_commitment: FeeAccountStateCommitment,
    leaf_index: u64,
}

/// Parses a `FeeObservedTransition`, a [`PlainObject`]: `kind` a string, `amount` a
/// `BalanceLike`, `newCommitment` a hex string and `leafIndex` a `bigint`. Nothing is coerced; a
/// wrong type is `InvalidInput` naming the field.
fn parse_fee_observed_transition(t: &JsValue) -> WasmResult<FeeObservedTransition> {
    let t = PlainObject::parse(
        t,
        "transition",
        "{ kind, amount, newCommitment, leafIndex }",
    )?;
    let kind: FeeTransitionKind = t.required("kind", |v| parse_string(v, "kind"))?.parse()?;
    let amount = t.required("amount", |v| parse_balance(v, "amount"))?;
    let new_commitment = t.required("newCommitment", |v| {
        fee_commitment_from_hex(&parse_string(v, "newCommitment")?)
    })?;
    let leaf_index = t.required("leafIndex", |v| parse_u64(v, "leafIndex"))?;
    Ok(FeeObservedTransition {
        kind,
        amount,
        new_commitment,
        leaf_index,
    })
}

#[wasm_bindgen]
impl AccountKeys {
    /// Registers a fee account for this account, funded with `amount`, and returns the
    /// registration proof and the initial fee state.
    ///
    /// An account has one fee account, so there is no counter argument.
    ///
    /// # Arguments
    /// * `amount` - The initial balance, a `BalanceLike`.
    /// * `did` - The identity ID (DID) the fee account is registered with.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if `amount` is malformed or over the maximum fee balance, or
    ///   `did` isn't 32 bytes.
    /// * Throws `ProofFailed` if proof generation fails.
    ///
    /// # Example
    /// ```javascript
    /// const registration = keys.feeAccountRegistration(1000n, did);
    /// const feeState = registration.feeAccountState();
    /// feeState.setLeafIndex(feeLeafIndex); // from the registration transaction's results
    /// ```
    #[wasm_bindgen(js_name = feeAccountRegistration)]
    pub fn fee_account_registration(
        &self,
        #[wasm_bindgen(unchecked_param_type = "BalanceLike")] amount: JsValue,
        did: DidLike,
    ) -> Result<FeeAccountRegistration, JsValue> {
        let amount = parse_balance(&amount, "amount")?;
        let did = parse_did(&did)?;
        let (state, rho_randomness) = derive_initial_fee_state(&self.inner.acct, &did, amount)?;
        let proof = NativeFeeAccountRegistrationProof::new_given_state(
            &mut rand::rngs::OsRng,
            &self.inner.acct,
            &state,
            rho_randomness,
            0,
            &did.0[..],
        )
        .map_err(|e| {
            WasmError::proof_failed(format!(
                "Failed to generate fee account registration proof: {}",
                e
            ))
        })?;
        Ok(FeeAccountRegistration {
            proof,
            state: FeeAccountState::new(state),
        })
    }
}

/// A fee account registration proof and the fee state it registers.
///
/// This is returned by `AccountKeys.feeAccountRegistration()` and provides everything needed to
/// register the fee account on-chain and track its state locally.
#[wasm_bindgen]
pub struct FeeAccountRegistration {
    proof: NativeFeeAccountRegistrationProof,
    state: FeeAccountState,
}

#[wasm_bindgen]
impl FeeAccountRegistration {
    /// The registration proof. `batchedProof()` gives it as a one-proof batch for
    /// `registerFeeAccounts`.
    #[wasm_bindgen(js_name = proof)]
    pub fn proof(&self) -> FeeAccountRegistrationProof {
        FeeAccountRegistrationProof {
            inner: self.proof.clone(),
        }
    }

    /// The registration proof as a `BatchedFeeAccountRegistrationProof` holding this one proof:
    /// the argument of the chain's `confidentialAssets.registerFeeAccounts` extrinsic, for
    /// submitting with Polkadot.js (`toHex()`).
    ///
    /// # Example
    /// ```javascript
    /// const batchedProof = registration.batchedProof();
    /// ```
    #[wasm_bindgen(js_name = batchedProof)]
    pub fn batched_proof(&self) -> BatchedFeeAccountRegistrationProof {
        let proofs = bounded_collections::BoundedVec::truncate_from(vec![self.proof.clone()]);
        BatchedFeeAccountRegistrationProof {
            inner: NativeBatchedFeeAccountRegistrationProof { proofs },
        }
    }

    /// Gets the resulting fee account state that should be tracked locally.
    ///
    /// After submitting the registration proof on-chain, record the leaf index from the
    /// transaction results with `setLeafIndex()`. A registration has no pending state to commit.
    #[wasm_bindgen(js_name = feeAccountState)]
    pub fn fee_account_state(&self) -> FeeAccountState {
        self.state.clone()
    }
}

/// A zero-knowledge proof that registers a fee account with an initial balance.
#[wasm_bindgen]
pub struct FeeAccountRegistrationProof {
    pub(crate) inner: NativeFeeAccountRegistrationProof,
}

wasm_codec!(FeeAccountRegistrationProof, inner: NativeFeeAccountRegistrationProof, "fee account registration proof");

#[wasm_bindgen]
impl FeeAccountRegistrationProof {
    /// The initial balance the proof registers the fee account with, as a `bigint`.
    #[wasm_bindgen(js_name = amount, unchecked_return_type = "bigint")]
    pub fn amount(&self) -> JsValue {
        balance_to_js(self.inner.amount)
    }

    /// The registered fee state's commitment, as `0x` + the lowercase hex of its 32-byte SCALE
    /// encoding.
    #[wasm_bindgen(js_name = commitment)]
    pub fn commitment(&self) -> String {
        hex_encode(&self.inner.account_state_commitment.encode())
    }
}

/// Fee account registration proofs in the form the chain's
/// `confidentialAssets.registerFeeAccounts` extrinsic takes.
///
/// `FeeAccountRegistration.batchedProof()` gives one holding a single proof, to submit with
/// Polkadot.js; `merge` combines several registrations into one batch.
///
/// # Example
/// ```javascript
/// const batchedProof = registration.batchedProof();
/// await api.tx.confidentialAssets
///   .registerFeeAccounts(batchedProof.toHex())
///   .signAndSend(account);
/// ```
#[wasm_bindgen]
#[derive(Clone)]
pub struct BatchedFeeAccountRegistrationProof {
    pub(crate) inner: NativeBatchedFeeAccountRegistrationProof,
}

wasm_codec!(BatchedFeeAccountRegistrationProof, inner: NativeBatchedFeeAccountRegistrationProof, "batched fee account registration proof");

/// The decoded batch in `e` if it is an instance of the class with `prototype`, read without
/// consuming it, as the key classes are read in `crate::convert`. `what` names the class in
/// the errors, `decode` reads its bytes.
fn batch_from_js<T>(
    e: &JsValue,
    prototype: &JsValue,
    what: &'static str,
    decode: impl FnOnce(&[u8]) -> WasmResult<T>,
) -> WasmResult<T> {
    let invalid = || WasmError::invalid_input(format!("expected {}", what));
    let bytes = crate::convert::class_instance_bytes(e, prototype, invalid)?;
    let bytes = bytes.ok_or_else(invalid)?;
    decode(&bytes)
}

/// The native batch in `e` if it is a `BatchedFeeAccountRegistrationProof` instance.
fn fee_reg_batch_from_js(e: &JsValue) -> WasmResult<NativeBatchedFeeAccountRegistrationProof> {
    thread_local!(static PROTOTYPE: JsValue = crate::convert::prototype_of(
        BatchedFeeAccountRegistrationProof {
            inner: NativeBatchedFeeAccountRegistrationProof {
                proofs: Default::default(),
            },
        }
        .into()
    ));
    PROTOTYPE.with(|prototype| {
        batch_from_js(
            e,
            prototype,
            "batched fee account registration proofs",
            |bytes| Ok(BatchedFeeAccountRegistrationProof::from_bytes(bytes)?.inner),
        )
    })
}

#[wasm_bindgen]
impl BatchedFeeAccountRegistrationProof {
    /// The registration proofs in the batch, in order.
    #[wasm_bindgen(js_name = proofs)]
    pub fn proofs(&self) -> Vec<FeeAccountRegistrationProof> {
        self.inner
            .proofs
            .iter()
            .map(|inner| FeeAccountRegistrationProof {
                inner: inner.clone(),
            })
            .collect()
    }

    /// The number of registration proofs in the batch.
    #[wasm_bindgen(js_name = len)]
    pub fn len(&self) -> u32 {
        u32::try_from(self.inner.len()).unwrap_or(u32::MAX)
    }

    /// Whether the batch holds no registration proofs.
    #[wasm_bindgen(js_name = isEmpty)]
    pub fn is_empty(&self) -> bool {
        self.inner.len() == 0
    }

    /// Merges batched fee account registration proofs into one batch.
    ///
    /// # Arguments
    /// * `batches` - An array of `BatchedFeeAccountRegistrationProof`s.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if `batches` isn't an array of batched fee account registration
    ///   proofs, is empty, or holds more proofs than the chain accepts in one batch.
    #[wasm_bindgen(js_name = merge)]
    pub fn merge(
        #[wasm_bindgen(unchecked_param_type = "BatchedFeeAccountRegistrationProof[]")]
        batches: JsValue,
    ) -> Result<BatchedFeeAccountRegistrationProof, JsValue> {
        let batches = crate::convert::parse_list(
            &batches,
            "batches",
            "batched fee account registration proofs",
            fee_reg_batch_from_js,
        )?;
        if batches.is_empty() {
            return Err(WasmError::invalid_input(
                "Invalid batches: expected at least one batched fee account registration proof",
            )
            .into());
        }
        let proofs: Vec<_> = batches
            .iter()
            .flat_map(|b| b.proofs.iter().cloned())
            .collect();
        let proofs = proofs.try_into().map_err(|_| {
            WasmError::invalid_input("Invalid batches: too many fee account registration proofs")
        })?;
        Ok(BatchedFeeAccountRegistrationProof {
            inner: NativeBatchedFeeAccountRegistrationProof { proofs },
        })
    }
}

/// Batched fee account top-up proofs in the form the chain's
/// `confidentialAssets.topupFeeAccounts` extrinsic takes, all against one fee tree root block.
///
/// `FeeAccountState.topupProof()` gives one holding a single proof; `merge` combines several
/// built from paths at the same block.
#[wasm_bindgen]
#[derive(Clone)]
pub struct BatchedFeeAccountTopupProof {
    pub(crate) inner: NativeBatchedFeeAccountTopupProof,
}

wasm_codec!(BatchedFeeAccountTopupProof, inner: NativeBatchedFeeAccountTopupProof, "batched fee account top-up proof");

/// The native batch in `e` if it is a `BatchedFeeAccountTopupProof` instance.
fn batched_topup_proof_from_js(e: &JsValue) -> WasmResult<NativeBatchedFeeAccountTopupProof> {
    thread_local!(static PROTOTYPE: JsValue = crate::convert::prototype_of(
        BatchedFeeAccountTopupProof {
            inner: NativeBatchedFeeAccountTopupProof {
                root_block: 0,
                proofs: Default::default(),
            },
        }
        .into()
    ));
    PROTOTYPE.with(|prototype| {
        batch_from_js(e, prototype, "batched fee account top-up proofs", |bytes| {
            Ok(BatchedFeeAccountTopupProof::from_bytes(bytes)?.inner)
        })
    })
}

#[wasm_bindgen]
impl BatchedFeeAccountTopupProof {
    /// The fee tree root block every proof in the batch was built against.
    #[wasm_bindgen(js_name = rootBlock)]
    pub fn root_block(&self) -> u32 {
        self.inner.root_block
    }

    /// The number of top-up proofs in the batch.
    #[wasm_bindgen(js_name = len)]
    pub fn len(&self) -> u32 {
        u32::try_from(self.inner.len()).unwrap_or(u32::MAX)
    }

    /// Whether the batch holds no top-up proofs.
    #[wasm_bindgen(js_name = isEmpty)]
    pub fn is_empty(&self) -> bool {
        self.inner.len() == 0
    }

    /// Merges batched top-up proofs built from paths at one root block into one batch.
    ///
    /// # Arguments
    /// * `batches` - An array of `BatchedFeeAccountTopupProof`s, each built from a path at the
    ///   same root block.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if `batches` isn't an array of batched top-up proofs, is empty,
    ///   mixes root blocks, or holds more proofs than the chain accepts in one batch.
    #[wasm_bindgen(js_name = merge)]
    pub fn merge(
        #[wasm_bindgen(unchecked_param_type = "BatchedFeeAccountTopupProof[]")] batches: JsValue,
    ) -> Result<BatchedFeeAccountTopupProof, JsValue> {
        let batches = crate::convert::parse_list(
            &batches,
            "batches",
            "batched fee account top-up proofs",
            batched_topup_proof_from_js,
        )?;
        let first = batches.first().ok_or_else(|| {
            WasmError::invalid_input("Invalid batches: expected at least one batched top-up proof")
        })?;
        let root_block = first.root_block;
        if batches.iter().any(|b| b.root_block != root_block) {
            return Err(WasmError::invalid_input(
                "Invalid batches: top-ups from different root blocks; build them from paths at one block",
            )
            .into());
        }
        let proofs: Vec<_> = batches
            .iter()
            .flat_map(|b| b.proofs.iter().cloned())
            .collect();
        let proofs = proofs.try_into().map_err(|_| {
            WasmError::invalid_input("Invalid batches: too many fee account top-up proofs")
        })?;
        Ok(BatchedFeeAccountTopupProof {
            inner: NativeBatchedFeeAccountTopupProof { root_block, proofs },
        })
    }
}

/// The relayer batch context of one fee account state: the `submitter` argument of a leg proof
/// that a relayer submits in a batch paid from that state.
#[wasm_bindgen]
pub struct RelayerContext {
    pub(crate) nullifier: FeeAccountStateNullifier,
}

wasm_codec!(RelayerContext, nullifier: FeeAccountStateNullifier, "relayer context");

/// A batch of proofs, submitted as one transaction and paid for by a fee payment.
///
/// Build one with `BatchedProofsBuilder`, adding each proof with an `add*` method.
#[wasm_bindgen]
pub struct BatchedProofs {
    pub(crate) inner: NativeBatchedProofs,
}

wasm_codec!(BatchedProofs, inner: NativeBatchedProofs, "batched proofs");

#[wasm_bindgen]
impl BatchedProofs {
    /// The number of proofs in the batch.
    #[wasm_bindgen(js_name = len)]
    pub fn len(&self) -> u32 {
        u32::try_from(self.inner.len()).unwrap_or(u32::MAX)
    }

    /// Whether the batch holds no proofs.
    #[wasm_bindgen(js_name = isEmpty)]
    pub fn is_empty(&self) -> bool {
        self.inner.len() == 0
    }
}

/// Builds a `BatchedProofs`: add each proof to submit with an `add*` method, then `build()`.
///
/// Every proof must have been built for the transaction's context: with no `submitter`, with an
/// `AccountIdLike` submitter for a batch the signer submits (`submitBatchedProofs`), or with the
/// fee state's `RelayerContext` as submitter for a relayer batch.
#[wasm_bindgen]
pub struct BatchedProofsBuilder {
    inner: NativeBatchedProofs,
}

impl Default for BatchedProofsBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl BatchedProofsBuilder {
    fn push(&mut self, proof: NativeBatchedProof) -> Result<(), JsValue> {
        self.inner
            .push(proof)
            .map_err(|e| WasmError::invalid_input(e.to_string()).into())
    }
}

/// A `legCount` argument, parsed: a `number` from 0 to 255.
fn parse_leg_count(v: Option<JsValue>) -> WasmResult<Option<u8>> {
    optional(v, |v| parse_u8(v, "legCount"))
}

#[wasm_bindgen]
impl BatchedProofsBuilder {
    /// An empty builder.
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        BatchedProofsBuilder {
            inner: NativeBatchedProofs::new(),
        }
    }

    /// Adds a settlement proof. Build its proofs with the batch's context as their `submitter`.
    #[wasm_bindgen(js_name = addSettlement)]
    pub fn add_settlement(&mut self, proof: &SettlementProof) -> Result<(), JsValue> {
        self.push(NativeBatchedProof::CreateSettlement(proof.inner.clone()))
    }

    /// Adds a sender affirmation proof. Build it with the batch's context as its `submitter`.
    #[wasm_bindgen(js_name = addSenderAffirmation)]
    pub fn add_sender_affirmation(
        &mut self,
        proof: &SenderAffirmationProof,
    ) -> Result<(), JsValue> {
        self.push(NativeBatchedProof::SenderAffirmation(proof.inner.clone()))
    }

    /// Adds a receiver affirmation proof. Build it with the batch's context as its `submitter`.
    #[wasm_bindgen(js_name = addReceiverAffirmation)]
    pub fn add_receiver_affirmation(
        &mut self,
        proof: &ReceiverAffirmationProof,
    ) -> Result<(), JsValue> {
        self.push(NativeBatchedProof::ReceiverAffirmation(proof.inner.clone()))
    }

    /// Adds an instant settlement proof built for its submitter.
    #[wasm_bindgen(js_name = addInstantSettlement)]
    pub fn add_instant_settlement(
        &mut self,
        proof: &InstantSettlementProof,
    ) -> Result<(), JsValue> {
        self.push(NativeBatchedProof::ExecuteInstantSettlement(
            proof.inner.clone(),
        ))
    }

    /// Adds a mediator affirmation proof.
    ///
    /// # Arguments
    /// * `legCount` - The settlement's leg count, which the chain checks; omitted means the
    ///   worst case for the fee.
    #[wasm_bindgen(js_name = addMediatorAffirmation)]
    pub fn add_mediator_affirmation(
        &mut self,
        proof: &MediatorAffirmationProof,
        #[wasm_bindgen(js_name = legCount, unchecked_optional_param_type = "number | null")]
        leg_count: Option<JsValue>,
    ) -> Result<(), JsValue> {
        let leg_count = parse_leg_count(leg_count)?;
        self.push(NativeBatchedProof::MediatorAffirmation(
            proof.inner.clone(),
            leg_count,
        ))
    }

    /// Adds a sender counter update proof.
    ///
    /// # Arguments
    /// * `legCount` - The settlement's leg count, which the chain checks; omitted means the
    ///   worst case for the fee.
    #[wasm_bindgen(js_name = addSenderCounterUpdate)]
    pub fn add_sender_counter_update(
        &mut self,
        proof: &SenderCounterUpdateProof,
        #[wasm_bindgen(js_name = legCount, unchecked_optional_param_type = "number | null")]
        leg_count: Option<JsValue>,
    ) -> Result<(), JsValue> {
        let leg_count = parse_leg_count(leg_count)?;
        self.push(NativeBatchedProof::SenderCounterUpdate(
            proof.inner.clone(),
            leg_count,
        ))
    }

    /// Adds a sender revert affirmation proof.
    ///
    /// # Arguments
    /// * `legCount` - The settlement's leg count, which the chain checks; omitted means the
    ///   worst case for the fee.
    #[wasm_bindgen(js_name = addSenderRevertAffirmation)]
    pub fn add_sender_revert_affirmation(
        &mut self,
        proof: &SenderRevertAffirmationProof,
        #[wasm_bindgen(js_name = legCount, unchecked_optional_param_type = "number | null")]
        leg_count: Option<JsValue>,
    ) -> Result<(), JsValue> {
        let leg_count = parse_leg_count(leg_count)?;
        self.push(NativeBatchedProof::SenderRevertAffirmation(
            proof.inner.clone(),
            leg_count,
        ))
    }

    /// Adds a receiver revert affirmation proof.
    ///
    /// # Arguments
    /// * `legCount` - The settlement's leg count, which the chain checks; omitted means the
    ///   worst case for the fee.
    #[wasm_bindgen(js_name = addReceiverRevertAffirmation)]
    pub fn add_receiver_revert_affirmation(
        &mut self,
        proof: &ReceiverRevertAffirmationProof,
        #[wasm_bindgen(js_name = legCount, unchecked_optional_param_type = "number | null")]
        leg_count: Option<JsValue>,
    ) -> Result<(), JsValue> {
        let leg_count = parse_leg_count(leg_count)?;
        self.push(NativeBatchedProof::ReceiverRevertAffirmation(
            proof.inner.clone(),
            leg_count,
        ))
    }

    /// Adds a receiver claim proof.
    ///
    /// # Arguments
    /// * `legCount` - The settlement's leg count, which the chain checks; omitted means the
    ///   worst case for the fee.
    #[wasm_bindgen(js_name = addReceiverClaim)]
    pub fn add_receiver_claim(
        &mut self,
        proof: &ReceiverClaimProof,
        #[wasm_bindgen(js_name = legCount, unchecked_optional_param_type = "number | null")]
        leg_count: Option<JsValue>,
    ) -> Result<(), JsValue> {
        let leg_count = parse_leg_count(leg_count)?;
        self.push(NativeBatchedProof::ReceiverClaim(
            proof.inner.clone(),
            leg_count,
        ))
    }

    /// Adds an instant sender affirmation proof.
    ///
    /// # Arguments
    /// * `legCount` - The settlement's leg count, which the chain checks; omitted means the
    ///   worst case for the fee.
    #[wasm_bindgen(js_name = addInstantSenderAffirmation)]
    pub fn add_instant_sender_affirmation(
        &mut self,
        proof: &InstantSenderAffirmationProof,
        #[wasm_bindgen(js_name = legCount, unchecked_optional_param_type = "number | null")]
        leg_count: Option<JsValue>,
    ) -> Result<(), JsValue> {
        let leg_count = parse_leg_count(leg_count)?;
        self.push(NativeBatchedProof::InstantSenderAffirmation(
            proof.inner.clone(),
            leg_count,
        ))
    }

    /// Adds an instant receiver affirmation proof.
    ///
    /// # Arguments
    /// * `legCount` - The settlement's leg count, which the chain checks; omitted means the
    ///   worst case for the fee.
    #[wasm_bindgen(js_name = addInstantReceiverAffirmation)]
    pub fn add_instant_receiver_affirmation(
        &mut self,
        proof: &InstantReceiverAffirmationProof,
        #[wasm_bindgen(js_name = legCount, unchecked_optional_param_type = "number | null")]
        leg_count: Option<JsValue>,
    ) -> Result<(), JsValue> {
        let leg_count = parse_leg_count(leg_count)?;
        self.push(NativeBatchedProof::InstantReceiverAffirmation(
            proof.inner.clone(),
            leg_count,
        ))
    }

    /// The batched proofs collected so far. Building empties the builder.
    #[wasm_bindgen(js_name = build)]
    pub fn build(&mut self) -> BatchedProofs {
        BatchedProofs {
            inner: std::mem::replace(&mut self.inner, NativeBatchedProofs::new()),
        }
    }
}

/// A fee payment proof and the batch it pays for.
#[wasm_bindgen]
pub struct FeePaymentWithBatchedProofs {
    pub(crate) inner: NativeFeePaymentWithBatchedProofs,
}

wasm_codec!(FeePaymentWithBatchedProofs, inner: NativeFeePaymentWithBatchedProofs, "fee payment with batched proofs");

#[wasm_bindgen]
impl FeePaymentWithBatchedProofs {
    /// The fee amount the payment pays the relayer, as a `bigint`.
    #[wasm_bindgen(js_name = amount, unchecked_return_type = "bigint")]
    pub fn amount(&self) -> JsValue {
        balance_to_js(self.inner.fee_payment.amount)
    }

    /// The fee tree root block the payment was built against.
    #[wasm_bindgen(js_name = rootBlock)]
    pub fn root_block(&self) -> u32 {
        self.inner.fee_payment.root_block
    }

    /// Whether anyone can submit this payment (a broadcast payment, built with no `relayer`).
    #[wasm_bindgen(js_name = isBroadcast)]
    pub fn is_broadcast(&self) -> bool {
        self.inner.is_broadcast
    }

    /// The nullifier of the fee state the payment spends, as `0x` + the lowercase hex of its
    /// 32-byte SCALE encoding.
    #[wasm_bindgen(js_name = nullifier)]
    pub fn nullifier(&self) -> String {
        hex_encode(&self.inner.fee_payment.nullifier.encode())
    }

    /// The commitment of the fee state after the payment, as `0x` + the lowercase hex of its
    /// 32-byte SCALE encoding.
    #[wasm_bindgen(js_name = updatedCommitment)]
    pub fn updated_commitment(&self) -> String {
        hex_encode(
            &self
                .inner
                .fee_payment
                .updated_account_state_commitment
                .encode(),
        )
    }

    /// The batched proofs the payment pays for.
    #[wasm_bindgen(js_name = batchedProofs)]
    pub fn batched_proofs(&self) -> BatchedProofs {
        BatchedProofs {
            inner: self.inner.batched_proofs.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use polymesh_dart::{
        relayer_batch_proof_context, SenderAffirmationProof as NativeSenderAffirmationProof,
    };

    use crate::convert::parse_proof_context;
    use crate::test_support::{fixed_keys, mint, settle, setup, TestLedger, DID};
    use crate::{AccountAssetState, IdentityId, LegCheck};
    use wasm_bindgen_test::wasm_bindgen_test;

    fn fee_state(
        keys: &polymesh_dart::AccountKeys,
        amount: u64,
    ) -> (NativeFeeAccountAssetState, polymesh_dart::PallasScalar) {
        derive_initial_fee_state(&keys.acct, &IdentityId(DID), amount).unwrap()
    }

    #[test]
    fn fee_registration_verifies_with_its_did_only() {
        let keys = fixed_keys("issuer");
        let (state, rho_randomness) = fee_state(&keys, 1000);
        let proof = NativeFeeAccountRegistrationProof::<()>::new_given_state(
            &mut rand::rngs::OsRng,
            &keys.acct,
            &state,
            rho_randomness,
            0,
            &DID,
        )
        .unwrap();
        proof.verify(&DID, &mut rand::rngs::OsRng).unwrap();
        assert!(proof.verify(&[9u8; 32], &mut rand::rngs::OsRng).is_err());
        assert_eq!(proof.amount, 1000);
        assert_eq!(
            proof.account_state_commitment,
            state.current_commitment().unwrap()
        );
    }

    #[test]
    fn fee_topup_verifies_at_its_root_block() {
        let mut ledger = TestLedger::new();
        let keys = fixed_keys("issuer");
        let (mut state, _rho_randomness) = fee_state(&keys, 1000);
        let leaf = ledger.insert_fee_leaf(&state.current_commitment().unwrap());
        let path = ledger.fee_path(leaf);
        let proof = NativeFeeAccountTopupProof::new(
            &mut rand::rngs::OsRng,
            &keys.acct,
            &mut state,
            250,
            &DID,
            &path,
        )
        .unwrap();
        let batch = NativeBatchedFeeAccountTopupProof {
            root_block: path.block_number,
            proofs: vec![proof].try_into().unwrap(),
        };
        ledger.verify_fee_topup(&batch, &DID).unwrap();
        assert!(ledger.verify_fee_topup(&batch, &[9u8; 32]).is_err());

        // A later top-up is against a later root block.
        state.commit_pending_state().unwrap();
        let leaf = ledger.insert_fee_leaf(&state.current_commitment().unwrap());
        let later_path = ledger.fee_path(leaf);
        assert_ne!(later_path.block_number, path.block_number);
    }

    #[test]
    fn fee_payment_verifies_for_its_relayer_and_broadcast() {
        let mut rng = rand::rngs::OsRng;
        let (mut ledger, asset, mut issuer, investor) = setup("issuer", "investor");
        let (mut fee_state, _rho_randomness) = fee_state(&issuer.keys, 1000);
        let fee_leaf = ledger.insert_fee_leaf(&fee_state.current_commitment().unwrap());
        let fee_path = ledger.fee_path(fee_leaf);
        let relayer = [5u8; 32];

        let mint_proof = mint(&ledger, &mut issuer, 1000);
        issuer.commit(&mut ledger, &mint_proof);

        // A sender affirmation built with the fee state's relayer context.
        let nullifier = fee_state.current_state.nullifier().unwrap();
        let ctx_relay = relayer_batch_proof_context(&nullifier);
        let (leg_ref, leg) = settle(&ledger, &issuer, &investor, &asset, 400);
        let path = ledger.account_path(issuer.leaf_index);
        let affirmation = NativeSenderAffirmationProof::new_with_context(
            &mut rng,
            &issuer.keys,
            &leg_ref,
            &ctx_relay,
            400,
            &leg,
            &mut issuer.state,
            &path,
        )
        .unwrap();
        ledger
            .verify_sender_affirmation_with_context(&affirmation, &leg, &ctx_relay)
            .unwrap();
        assert!(ledger
            .verify_sender_affirmation_with_context(
                &affirmation,
                &leg,
                &polymesh_dart::non_relayer_batch_proof_context(&relayer)
            )
            .is_err());
        assert!(ledger
            .verify_sender_affirmation(&affirmation, &leg)
            .is_err());

        let mut batch = NativeBatchedProofs::new();
        batch
            .push(NativeBatchedProof::SenderAffirmation(affirmation))
            .unwrap();
        let payment = NativeFeePaymentWithBatchedProofs::new(
            &mut rng,
            &issuer.keys.acct,
            batch.clone(),
            &mut fee_state,
            Some(&relayer),
            10,
            &fee_path,
        )
        .unwrap();
        ledger.verify_fee_payment(&payment, Some(&relayer)).unwrap();
        assert!(ledger
            .verify_fee_payment(&payment, Some(&[6u8; 32]))
            .is_err());
        assert!(ledger.verify_fee_payment(&payment, None).is_err());

        fee_state.commit_pending_state().unwrap();
        let fee_leaf = ledger.insert_fee_leaf(&fee_state.current_commitment().unwrap());
        let fee_path = ledger.fee_path(fee_leaf);
        let broadcast = NativeFeePaymentWithBatchedProofs::new(
            &mut rng,
            &issuer.keys.acct,
            batch,
            &mut fee_state,
            None,
            10,
            &fee_path,
        )
        .unwrap();
        ledger.verify_fee_payment(&broadcast, None).unwrap();
    }

    #[test]
    fn sender_affirmation_with_a_submitter_verifies_only_with_its_context() {
        let (mut ledger, asset, mut issuer, investor) = setup("issuer", "investor");
        let mint_proof = mint(&ledger, &mut issuer, 1000);
        issuer.commit(&mut ledger, &mint_proof);
        let (leg_ref, leg) = settle(&ledger, &issuer, &investor, &asset, 400);
        let path = ledger.account_path(issuer.leaf_index);
        let ctx = polymesh_dart::non_relayer_batch_proof_context(&[5u8; 32]);
        let mut state = AccountAssetState::new(issuer.state.clone());
        let affirmation = state
            .sender_affirmation(
                &issuer.keys,
                &path,
                &leg_ref,
                &leg,
                LegCheck {
                    asset_id: asset.asset_id,
                    amount: Some(400),
                },
                &ctx,
            )
            .unwrap();
        ledger
            .verify_sender_affirmation_with_context(&affirmation, &leg, &ctx)
            .unwrap();
        assert!(ledger
            .verify_sender_affirmation(&affirmation, &leg)
            .is_err());
    }

    /// A `RelayerContext` passed as `submitter` parses to that nullifier's relayer batch
    /// context, and a proof built with it verifies under that context only.
    #[wasm_bindgen_test]
    fn relayer_context_submitter_builds_the_relayer_context() {
        let (mut ledger, asset, mut issuer, investor) = setup("issuer", "investor");
        let mint_proof = mint(&ledger, &mut issuer, 1000);
        issuer.commit(&mut ledger, &mint_proof);

        let (fee_state, _rho_randomness) =
            derive_initial_fee_state(&issuer.keys.acct, &IdentityId(DID), 1000).unwrap();
        let nullifier = fee_state.current_state.nullifier().unwrap();
        let context_js: JsValue = RelayerContext { nullifier }.into();
        let ctx = parse_proof_context(Some(context_js)).unwrap().bytes();
        assert_eq!(ctx, polymesh_dart::relayer_batch_proof_context(&nullifier));

        let (leg_ref, leg) = settle(&ledger, &issuer, &investor, &asset, 400);
        let path = ledger.account_path(issuer.leaf_index);
        let mut state = AccountAssetState::new(issuer.state.clone());
        let affirmation = state
            .sender_affirmation(
                &issuer.keys,
                &path,
                &leg_ref,
                &leg,
                LegCheck {
                    asset_id: asset.asset_id,
                    amount: Some(400),
                },
                &ctx,
            )
            .unwrap();
        ledger
            .verify_sender_affirmation_with_context(&affirmation, &leg, &ctx)
            .unwrap();
        assert!(ledger
            .verify_sender_affirmation(&affirmation, &leg)
            .is_err());
    }
}
