use crate::{WasmError, WasmResult};
use codec::Encode;
use polymesh_dart::{
    AccountAssetRegistrationProof as NativeAccountAssetRegistrationProof,
    AccountAssetState as NativeAccountAssetState, AccountKeys as NativeAccountKeys,
    AccountState as NativeAccountState, AccountStateCommitment, AccountStateNullifier,
    AssetMintingProof as NativeAssetMintingProof, Balance, DecryptedLeg as NativeDecryptedLeg,
    InstantReceiverAffirmationProof as NativeInstantReceiverAffirmationProof,
    InstantSenderAffirmationProof as NativeInstantSenderAffirmationProof, Leg as NativeLeg,
    LegEncrypted as NativeLegEncrypted, LegRef,
    ReceiverAffirmationProof as NativeReceiverAffirmationProof,
    ReceiverClaimProof as NativeReceiverClaimProof,
    ReceiverRevertAffirmationProof as NativeReceiverRevertAffirmationProof,
    SenderAffirmationProof as NativeSenderAffirmationProof,
    SenderCounterUpdateProof as NativeSenderCounterUpdateProof,
    SenderRevertAffirmationProof as NativeSenderRevertAffirmationProof,
};
use polymesh_dart::{AssetId, LegRole};
use rand::rngs::OsRng;
use serde::Serialize;
use wasm_bindgen::prelude::*;

use crate::convert::{
    balance_to_js, parse_balance, parse_did, parse_leg_check, parse_leg_ref, parse_u64,
    submitter_context,
};
use crate::core::codec::hex_encode;
use crate::core::state_format::{decode_state, encode_state};
use crate::{
    AccountKeys, AccountLeafPathAndRoot, BalanceLike, BytesLike, DidLike,
    InstantReceiverAffirmationProof, InstantSenderAffirmationProof, NativeAccountLeafPathAndRoot,
    ReceiverAffirmationProof, ReceiverClaimProof, ReceiverRevertAffirmationProof,
    SenderAffirmationProof, SenderCounterUpdateProof, SenderRevertAffirmationProof,
    SettlementLegEncrypted,
};

/// Manages the confidential account state for a specific asset.
///
/// This type tracks an account's confidential balance for a particular asset, including
/// pending transaction states. It's used to generate proofs for minting, settlements,
/// and other confidential asset operations. The state must be kept in sync with the
/// on-chain account tree by committing pending states after successful transactions.
///
/// # Example
/// ```javascript
/// // Get account asset state from registration
/// const registration = issuerKeys.accountAssetRegistration(assetId, issuerDid);
/// const accountState = registration.accountAssetState();
///
/// // After registering, record the account's leaf index
/// const results = await issuer.registerAccountAsset(registration.proof());
/// accountState.setLeafIndex(results.leafIndex());
///
/// // After each later transaction, commit the proof's pending state
/// const minted = await issuer.mintAsset(
///   accountState.assetMintingProof(issuerKeys, path, issuerDid, 1000n),
/// );
/// accountState.commitPendingState(minted.leafIndex());
///
/// // Check the balance
/// console.log('Balance:', accountState.balance());
/// ```
#[wasm_bindgen]
#[derive(Clone)]
pub struct AccountAssetState {
    pub(crate) inner: NativeAccountAssetState,
    /// The account's leaf in the account curve tree; `None` until it is set.
    pub(crate) leaf_index: Option<u64>,
}

impl AccountAssetState {
    /// Decodes a state saved by `toBytes`, as `fromBytes` does. For Rust callers.
    pub fn from_bytes(bytes: &[u8]) -> WasmResult<AccountAssetState> {
        decode_state(bytes).map(|(inner, leaf_index)| AccountAssetState { inner, leaf_index })
    }

    pub fn new(inner: NativeAccountAssetState) -> Self {
        AccountAssetState {
            inner,
            leaf_index: None,
        }
    }

    /// Sets the leaf index, as `setLeafIndex` does. For Rust callers.
    pub fn set_leaf_index(&mut self, leaf_index: u64) {
        self.leaf_index = Some(leaf_index);
    }

    /// Commits the pending state and sets the leaf index to `leaf_index`, as
    /// `commitPendingState` does. Fails with `NoPendingState`, changing nothing, if there is no
    /// pending state. For Rust callers.
    pub fn commit_pending_state(&mut self, leaf_index: u64) -> WasmResult<()> {
        let committed = self
            .inner
            .commit_pending_state()
            .map_err(|e| WasmError::internal(format!("Failed to commit pending state: {}", e)))?;
        if !committed {
            return Err(WasmError::no_pending_state(
                "There is no pending state to commit; build a proof first, or use setLeafIndex() after registration",
            ));
        }
        self.leaf_index = Some(leaf_index);
        Ok(())
    }

    /// Drops the pending state. Returns whether there was one.
    pub(crate) fn discard(&mut self) -> bool {
        self.inner.pending_state.take().is_some()
    }

    /// The canonical hex of the current state's commitment, as JavaScript's `commitment()`.
    pub(crate) fn commitment_hex(&self) -> WasmResult<String> {
        state_commitment_hex(&self.inner.current_state)
    }

    /// The canonical hex of the pending state's commitment, if there is a pending state.
    pub(crate) fn pending_commitment_hex(&self) -> WasmResult<Option<String>> {
        self.inner
            .pending_state
            .as_ref()
            .map(state_commitment_hex)
            .transpose()
    }

    /// The canonical hex of the current state's nullifier, as JavaScript's `nullifier()`.
    pub(crate) fn nullifier_hex(&self) -> WasmResult<String> {
        let nullifier = self
            .inner
            .current_state
            .nullifier()
            .map_err(|e| WasmError::internal(format!("Failed to compute nullifier: {}", e)))?;
        Ok(nullifier_hex_of(&nullifier))
    }

    /// The current state's pending-transaction counter, as JavaScript's `counter()`.
    pub(crate) fn counter_value(&self) -> WasmResult<u32> {
        let counter = self.inner.current_state.counter;
        u32::try_from(counter).map_err(|_| {
            WasmError::internal(format!(
                "Pending transaction counter {} does not fit in a u32",
                counter
            ))
        })
    }

    /// The public-only JSON of JavaScript's `toJson()`.
    pub(crate) fn json(&self) -> WasmResult<String> {
        let json = StateJson {
            asset_id: self.inner.asset_id(),
            balance: self.inner.current_state.balance.to_string(),
            counter: self.counter_value()?,
            leaf_index: self.leaf_index.map(|i| i.to_string()),
            commitment: self.commitment_hex()?,
            nullifier: self.nullifier_hex()?,
            has_pending_state: self.inner.pending_state.is_some(),
        };
        serde_json::to_string(&json)
            .map_err(|e| WasmError::internal(format!("Failed to serialize to JSON: {}", e)))
    }

    /// The shared core of the leg proof builders: decrypts `leg_enc` with `keys` in `kind`'s role,
    /// checks it against `check` (see [`prepare_leg`]), then calls `build` with this state and the
    /// leg's amount, mapping its failure to `ProofFailed` `Failed to generate {proof}: …`.
    ///
    /// `build` calls the DART constructor, whose argument order differs between proof kinds.
    fn leg_proof<P>(
        &mut self,
        keys: &NativeAccountKeys,
        leg_enc: &NativeLegEncrypted,
        check: LegCheck,
        kind: &LegProofKind,
        build: impl FnOnce(&mut NativeAccountAssetState, Balance) -> Result<P, polymesh_dart::Error>,
    ) -> WasmResult<P> {
        let leg = prepare_leg(keys, leg_enc, check, kind)?;
        build(&mut self.inner, leg.amount).map_err(|e| {
            WasmError::proof_failed(format!("Failed to generate {}: {}", kind.proof, e))
        })
    }

    /// Builds a sender affirmation proof for the leg `leg_ref`, encrypted as `leg_enc`, as
    /// JavaScript's `senderAffirmationProof` does once its arguments are parsed.
    pub(crate) fn sender_affirmation(
        &mut self,
        keys: &NativeAccountKeys,
        path: &NativeAccountLeafPathAndRoot,
        leg_ref: &LegRef,
        leg_enc: &NativeLegEncrypted,
        check: LegCheck,
    ) -> WasmResult<NativeSenderAffirmationProof> {
        self.leg_proof(
            keys,
            leg_enc,
            check,
            &SENDER_AFFIRMATION,
            |state, amount| {
                NativeSenderAffirmationProof::new(
                    &mut OsRng, keys, leg_ref, amount, leg_enc, state, path,
                )
            },
        )
    }

    /// Builds a sender counter update proof, as JavaScript's `senderCounterUpdateProof` does once
    /// its arguments are parsed.
    pub(crate) fn sender_counter_update(
        &mut self,
        keys: &NativeAccountKeys,
        path: &NativeAccountLeafPathAndRoot,
        leg_ref: &LegRef,
        leg_enc: &NativeLegEncrypted,
        check: LegCheck,
    ) -> WasmResult<NativeSenderCounterUpdateProof> {
        self.leg_proof(
            keys,
            leg_enc,
            check,
            &SENDER_COUNTER_UPDATE,
            |state, amount| {
                NativeSenderCounterUpdateProof::new(
                    &mut OsRng, keys, leg_ref, leg_enc, amount, state, path,
                )
            },
        )
    }

    /// Builds a sender revert proof, as JavaScript's `senderRevertAffirmationProof` does once its
    /// arguments are parsed.
    pub(crate) fn sender_revert_affirmation(
        &mut self,
        keys: &NativeAccountKeys,
        path: &NativeAccountLeafPathAndRoot,
        leg_ref: &LegRef,
        leg_enc: &NativeLegEncrypted,
        check: LegCheck,
    ) -> WasmResult<NativeSenderRevertAffirmationProof> {
        self.leg_proof(keys, leg_enc, check, &SENDER_REVERT, |state, amount| {
            NativeSenderRevertAffirmationProof::new(
                &mut OsRng, keys, leg_ref, amount, leg_enc, state, path,
            )
        })
    }

    /// Builds a receiver affirmation proof, as JavaScript's `receiverAffirmationProof` does once
    /// its arguments are parsed.
    pub(crate) fn receiver_affirmation(
        &mut self,
        keys: &NativeAccountKeys,
        path: &NativeAccountLeafPathAndRoot,
        leg_ref: &LegRef,
        leg_enc: &NativeLegEncrypted,
        check: LegCheck,
    ) -> WasmResult<NativeReceiverAffirmationProof> {
        self.leg_proof(
            keys,
            leg_enc,
            check,
            &RECEIVER_AFFIRMATION,
            |state, amount| {
                NativeReceiverAffirmationProof::new(
                    &mut OsRng, keys, leg_ref, leg_enc, amount, state, path,
                )
            },
        )
    }

    /// Builds a receiver claim proof, as JavaScript's `receiverClaimProof` does once its
    /// arguments are parsed.
    pub(crate) fn receiver_claim(
        &mut self,
        keys: &NativeAccountKeys,
        path: &NativeAccountLeafPathAndRoot,
        leg_ref: &LegRef,
        leg_enc: &NativeLegEncrypted,
        check: LegCheck,
    ) -> WasmResult<NativeReceiverClaimProof> {
        self.leg_proof(keys, leg_enc, check, &RECEIVER_CLAIM, |state, amount| {
            NativeReceiverClaimProof::new(&mut OsRng, keys, leg_ref, amount, leg_enc, state, path)
        })
    }

    /// Builds a receiver revert proof, as JavaScript's `receiverRevertAffirmationProof` does once
    /// its arguments are parsed.
    pub(crate) fn receiver_revert_affirmation(
        &mut self,
        keys: &NativeAccountKeys,
        path: &NativeAccountLeafPathAndRoot,
        leg_ref: &LegRef,
        leg_enc: &NativeLegEncrypted,
        check: LegCheck,
    ) -> WasmResult<NativeReceiverRevertAffirmationProof> {
        self.leg_proof(keys, leg_enc, check, &RECEIVER_REVERT, |state, amount| {
            NativeReceiverRevertAffirmationProof::new(
                &mut OsRng, keys, leg_ref, leg_enc, amount, state, path,
            )
        })
    }

    /// Builds an instant sender affirmation proof, as JavaScript's `instantSenderAffirmationProof`
    /// does once its arguments are parsed. It checks the leg as [`Self::sender_affirmation`] does.
    pub(crate) fn instant_sender_affirmation(
        &mut self,
        keys: &NativeAccountKeys,
        path: &NativeAccountLeafPathAndRoot,
        leg_ref: &LegRef,
        leg_enc: &NativeLegEncrypted,
        check: LegCheck,
        ctx: &[u8],
    ) -> WasmResult<NativeInstantSenderAffirmationProof> {
        self.leg_proof(
            keys,
            leg_enc,
            check,
            &INSTANT_SENDER_AFFIRMATION,
            |state, amount| {
                NativeInstantSenderAffirmationProof::new_with_context(
                    &mut OsRng, keys, leg_ref, ctx, amount, leg_enc, state, path,
                )
            },
        )
    }

    /// Builds an instant receiver affirmation proof, as JavaScript's
    /// `instantReceiverAffirmationProof` does once its arguments are parsed. It checks the leg as
    /// [`Self::receiver_affirmation`] does.
    pub(crate) fn instant_receiver_affirmation(
        &mut self,
        keys: &NativeAccountKeys,
        path: &NativeAccountLeafPathAndRoot,
        leg_ref: &LegRef,
        leg_enc: &NativeLegEncrypted,
        check: LegCheck,
        ctx: &[u8],
    ) -> WasmResult<NativeInstantReceiverAffirmationProof> {
        self.leg_proof(
            keys,
            leg_enc,
            check,
            &INSTANT_RECEIVER_AFFIRMATION,
            |state, amount| {
                NativeInstantReceiverAffirmationProof::new_with_context(
                    &mut OsRng, keys, leg_ref, ctx, amount, leg_enc, state, path,
                )
            },
        )
    }
}

/// `0x` + the lowercase hex of the SCALE-encoded `AccountStateCommitment` of `state`: the leaf
/// value the chain stores in the account curve tree.
fn state_commitment_hex(state: &NativeAccountState) -> WasmResult<String> {
    let commitment = state
        .commitment()
        .map_err(|e| WasmError::internal(format!("Failed to compute commitment: {}", e)))?;
    Ok(commitment_hex_of(&commitment))
}

/// The canonical hex of a nullifier: `0x` + the lowercase hex of its SCALE encoding. It is the
/// one encoder of `AccountAssetState.nullifier()` and of the proofs' `nullifier()`, so the two
/// strings compare equal.
pub(crate) fn nullifier_hex_of(nullifier: &AccountStateNullifier) -> String {
    hex_encode(&nullifier.encode())
}

/// The canonical hex of an account state commitment: `0x` + the lowercase hex of its SCALE
/// encoding. It is the one encoder of `AccountAssetState.commitment()` and `pendingCommitment()`,
/// and of the proofs' `updatedCommitment()`.
pub(crate) fn commitment_hex_of(commitment: &AccountStateCommitment) -> String {
    hex_encode(&commitment.encode())
}

/// What a leg proof builder checks the decrypted leg against: its asset, and its amount if one is
/// given. JavaScript passes it as a `LegCheck`, `{ assetId, amount? }`, which
/// [`crate::convert::parse_leg_check`] reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LegCheck {
    /// The leg's asset: any other is `AssetMismatch`.
    pub asset_id: AssetId,
    /// The leg's amount, if the caller gives one: any other is `AmountMismatch`. With `None` the
    /// leg's amount is taken as it is.
    pub amount: Option<Balance>,
}

/// The messages of a leg check's `AssetMismatch` and `AmountMismatch` errors. The messages are
/// part of the error contract, and `senderAffirmationProof` has always worded them differently.
struct MismatchMessages {
    asset: &'static str,
    amount: &'static str,
}

/// The mismatch messages of every leg proof builder but the sender affirmations.
const LEG_MISMATCH: MismatchMessages = MismatchMessages {
    asset: "Settlement leg asset id does not match",
    amount: "Settlement leg amount does not match",
};

/// The mismatch messages of `senderAffirmationProof` and `instantSenderAffirmationProof`.
const SENDER_AFFIRM_MISMATCH: MismatchMessages = MismatchMessages {
    asset: "Settlement leg asset ID does not match",
    amount: "Settlement leg amount does not match provided amount",
};

/// A kind of account leg proof, as [`AccountAssetState::leg_proof`] builds it: the role its
/// keys decrypt the leg in, its mismatch messages, and its name in the `ProofFailed` message.
struct LegProofKind {
    role: fn() -> LegRole,
    mismatch: &'static MismatchMessages,
    proof: &'static str,
}

const SENDER_AFFIRMATION: LegProofKind = LegProofKind {
    role: LegRole::sender,
    mismatch: &SENDER_AFFIRM_MISMATCH,
    proof: "sender affirmation proof",
};
const SENDER_COUNTER_UPDATE: LegProofKind = LegProofKind {
    role: LegRole::sender,
    mismatch: &LEG_MISMATCH,
    proof: "sender counter update proof",
};
const SENDER_REVERT: LegProofKind = LegProofKind {
    role: LegRole::sender,
    mismatch: &LEG_MISMATCH,
    proof: "sender revert proof",
};
const RECEIVER_AFFIRMATION: LegProofKind = LegProofKind {
    role: LegRole::receiver,
    mismatch: &LEG_MISMATCH,
    proof: "receiver affirmation proof",
};
const RECEIVER_CLAIM: LegProofKind = LegProofKind {
    role: LegRole::receiver,
    mismatch: &LEG_MISMATCH,
    proof: "receiver claim proof",
};
const RECEIVER_REVERT: LegProofKind = LegProofKind {
    role: LegRole::receiver,
    mismatch: &LEG_MISMATCH,
    proof: "receiver revert proof",
};
const INSTANT_SENDER_AFFIRMATION: LegProofKind = LegProofKind {
    role: LegRole::sender,
    mismatch: &SENDER_AFFIRM_MISMATCH,
    proof: "instant sender affirmation proof",
};
const INSTANT_RECEIVER_AFFIRMATION: LegProofKind = LegProofKind {
    role: LegRole::receiver,
    mismatch: &LEG_MISMATCH,
    proof: "instant receiver affirmation proof",
};

/// Decrypts `leg_enc` with `keys` in `kind`'s role, then checks it against `check` with `kind`'s
/// messages: `DecryptFailed` if `keys` can't decrypt the leg in that role, then as [`check_leg`]
/// fails. A leg that hides the counterparty from this role decrypts.
fn prepare_leg(
    keys: &NativeAccountKeys,
    leg_enc: &NativeLegEncrypted,
    check: LegCheck,
    kind: &LegProofKind,
) -> WasmResult<NativeDecryptedLeg> {
    let leg = leg_enc.decrypt_partial((kind.role)(), keys).map_err(|e| {
        WasmError::decrypt_failed(format!("Failed to decrypt settlement leg: {}", e))
    })?;
    check_leg_with(leg.asset_id, leg.amount, check, kind.mismatch)?;
    Ok(leg)
}

/// Checks a decrypted leg against `check`: `AssetMismatch` if its asset is not `check.asset_id`,
/// then, if `check.amount` is given, `AmountMismatch` if the leg's amount differs.
pub(crate) fn check_leg(leg: &NativeLeg, check: LegCheck) -> WasmResult<()> {
    check_leg_with(leg.asset_id, leg.amount, check, &LEG_MISMATCH)
}

fn check_leg_with(
    asset_id: AssetId,
    amount: Balance,
    check: LegCheck,
    messages: &MismatchMessages,
) -> WasmResult<()> {
    if asset_id != check.asset_id {
        return Err(WasmError::asset_mismatch(messages.asset));
    }
    if check.amount.is_some_and(|expected| amount != expected) {
        return Err(WasmError::amount_mismatch(messages.amount));
    }
    Ok(())
}

/// The fields of `AccountAssetState.toJson()`, in order. Only public values: no `rho`, randomness
/// or identity.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StateJson {
    asset_id: AssetId,
    balance: String,
    counter: u32,
    leaf_index: Option<String>,
    commitment: String,
    nullifier: String,
    has_pending_state: bool,
}

/// Prints the public values only: the account state's `rho`, randomness and identity are
/// `<redacted>`.
impl std::fmt::Debug for AccountAssetState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AccountAssetState")
            .field("asset_id", &self.inner.asset_id())
            .field("balance", &self.inner.current_state.balance)
            .field("counter", &self.inner.current_state.counter)
            .field("leaf_index", &self.leaf_index)
            .field("has_pending_state", &self.inner.pending_state.is_some())
            .field("secrets", &format_args!("<redacted>"))
            .finish()
    }
}

#[wasm_bindgen]
impl AccountAssetState {
    /// Serializes the account asset state, so it can be stored off-chain and restored later with
    /// `fromBytes()`.
    ///
    /// The bytes are versioned: the 4-byte magic `DWAS`, a 1-byte format version (currently 1),
    /// then the SCALE-encoded state and leaf index.
    ///
    /// # Returns
    /// A `Uint8Array` containing the versioned state.
    ///
    /// # Example
    /// ```javascript
    /// const bytes = accountState.toBytes();
    /// // Store bytes in local storage or a database
    /// localStorage.setItem('accountState', JSON.stringify(Array.from(bytes)));
    /// ```
    #[wasm_bindgen(js_name = toBytes)]
    pub fn to_bytes(&self) -> Vec<u8> {
        encode_state(&self.inner, self.leaf_index)
    }

    /// Deserializes account asset state written by `toBytes()`.
    ///
    /// # Arguments
    /// * `bytes` - A `Uint8Array` from `toBytes()`.
    ///
    /// # Returns
    /// The deserialized `AccountAssetState` object.
    ///
    /// # Errors
    /// * `UnsupportedStateVersion` if the bytes were saved by a pre-v1 build (message "state saved
    ///   by a pre-v1 build; run recovery") or carry an unknown format version. Run state recovery
    ///   (with an indexer: `AccountKeys.deriveAccountAssetState` and `upcomingNullifiers`, then
    ///   `applyObservedTransition` to replay the account's updates) or use a new account;
    ///   re-registering the same account for the asset is rejected by the chain
    ///   (`AccountAssetAlreadyRegistered`). Check
    ///   `err.code === 'UnsupportedStateVersion'` to offer recovery instead of hiding the balance.
    /// * `DecodeFailed` if the bytes are corrupted or truncated.
    /// * `TrailingBytes` if data follows the state.
    ///
    /// # Example
    /// ```javascript
    /// const storedBytes = JSON.parse(localStorage.getItem('accountState'));
    /// const accountState = AccountAssetState.fromBytes(new Uint8Array(storedBytes));
    /// ```
    #[wasm_bindgen(js_name = fromBytes)]
    pub fn from_bytes_js(
        #[wasm_bindgen(unchecked_param_type = "Uint8Array")] bytes: JsValue,
    ) -> Result<AccountAssetState, JsValue> {
        // Read from the typed array's contents, never through wasm-bindgen's `&[u8]` glue (see
        // `parse_uint8_array`).
        Ok(Self::from_bytes(&crate::convert::parse_uint8_array(
            &bytes,
        )?)?)
    }

    /// Gets the asset ID associated with this account state.
    ///
    /// # Returns
    /// The numeric asset ID (as a number).
    ///
    /// # Example
    /// ```javascript
    /// const assetId = accountState.assetId();
    /// console.log('Asset ID:', assetId);
    /// ```
    #[wasm_bindgen(js_name = assetId)]
    pub fn asset_id(&self) -> AssetId {
        self.inner.asset_id()
    }

    /// Gets the leaf index of this account in the account curve tree.
    ///
    /// The leaf index is the position of the account's current state commitment in the account
    /// curve tree, needed to fetch the tree path for the next proof. It is set by
    /// `setLeafIndex()` after registration and by `commitPendingState()` after each later
    /// transaction.
    ///
    /// # Returns
    /// The leaf index as a `bigint`, or `undefined` if it has not been set yet.
    ///
    /// # Example
    /// ```javascript
    /// const leafIndex = accountState.leafIndex();
    /// if (leafIndex === undefined) throw new Error('account not registered yet');
    /// const path = await accountCurveTree.getLeafPathAndRoot(leafIndex);
    /// ```
    #[wasm_bindgen(js_name = leafIndex)]
    pub fn leaf_index(&self) -> Option<u64> {
        self.leaf_index
    }

    /// Sets the leaf index without touching the pending state.
    ///
    /// Use it after registering the account for the asset: a registration state has no pending
    /// state to commit, so `commitPendingState()` would throw.
    ///
    /// # Arguments
    /// * `leafIndex` - The leaf index from the transaction results, a `bigint` from 0 to
    ///   2^64 - 1.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if `leafIndex` isn't a `bigint` from 0 to 2^64 - 1 (nothing is
    ///   coerced or wrapped: `-1n`, `2n ** 64n`, `7` and `"7"` all throw). The leaf index is
    ///   left unchanged.
    ///
    /// # Example
    /// ```javascript
    /// const registration = accountKeys.accountAssetRegistration(assetId, myDid);
    /// const results = await signer.registerAccountAsset(registration.proof());
    /// const accountState = registration.accountAssetState();
    /// accountState.setLeafIndex(results.leafIndex());
    /// ```
    #[wasm_bindgen(js_name = setLeafIndex)]
    pub fn set_leaf_index_js(
        &mut self,
        #[wasm_bindgen(js_name = leafIndex, unchecked_param_type = "bigint")] leaf_index: JsValue,
    ) -> Result<(), JsValue> {
        self.set_leaf_index(parse_u64(&leaf_index, "leafIndex")?);
        Ok(())
    }

    /// Commits the pending state change to the current state and sets the leaf index.
    ///
    /// After a successful transaction that modifies the account state (e.g., minting,
    /// affirming a settlement), call this method with the new leaf index from the
    /// transaction results. This updates the local state to match the on-chain state.
    ///
    /// # Arguments
    /// * `leafIndex` - The new leaf index from the transaction results. Every value,
    ///   including `2n ** 64n - 1n`, is an ordinary leaf index.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if `leafIndex` isn't a `bigint` from 0 to 2^64 - 1 (nothing is
    ///   coerced or wrapped: `-1n`, `2n ** 64n`, `7` and `"7"` all throw).
    /// * Throws `NoPendingState` if there is no pending state (no proof was built since the
    ///   last commit or discard, or the state was just registered: use `setLeafIndex()` for
    ///   that).
    ///
    /// On either error the state, the pending state and the leaf index are left unchanged.
    ///
    /// # Example
    /// ```javascript
    /// // Generate and submit a minting proof
    /// const mintingProof = accountState.assetMintingProof(keys, path, did, 1000n);
    /// const results = await signer.mintAsset(mintingProof);
    ///
    /// // Commit the pending state with the new leaf index
    /// accountState.commitPendingState(results.leafIndex());
    /// ```
    #[wasm_bindgen(js_name = commitPendingState)]
    pub fn commit_pending_state_js(
        &mut self,
        #[wasm_bindgen(js_name = leafIndex, unchecked_param_type = "bigint")] leaf_index: JsValue,
    ) -> Result<(), JsValue> {
        let leaf_index = parse_u64(&leaf_index, "leafIndex")?;
        Ok(self.commit_pending_state(leaf_index)?)
    }

    /// Drops the pending state change, keeping the current state and the leaf index.
    ///
    /// Use it when the transaction a proof was built for failed or was never submitted, and after
    /// a proof builder throws: DART sets the pending state before generating the proof, so a
    /// build that fails partway may still leave one.
    ///
    /// # Returns
    /// `true` if a pending state was dropped, `false` if there was none.
    ///
    /// # Example
    /// ```javascript
    /// try {
    ///   const results = await signer.mintAsset(mintingProof);
    ///   accountState.commitPendingState(results.leafIndex());
    /// } catch (e) {
    ///   // The chain refused the transaction, so nothing changed on chain. If the outcome is
    ///   // unknown instead (a client-side failure after the transaction may have landed), keep
    ///   // the pending state: look up `mintingProof.nullifier()` on chain, and resync with
    ///   // `applyObservedTransition` if it landed, or discard once you know it didn't.
    ///   accountState.discardPendingState();
    ///   throw e;
    /// }
    /// ```
    #[wasm_bindgen(js_name = discardPendingState)]
    pub fn discard_pending_state(&mut self) -> bool {
        self.discard()
    }

    /// Checks if there is a pending state change that hasn't been committed yet.
    ///
    /// A pending state exists after generating a proof but before committing the
    /// transaction results. This is useful to prevent generating multiple proofs
    /// before committing the first one.
    ///
    /// # Returns
    /// `true` if there's a pending state change, `false` otherwise.
    ///
    /// # Example
    /// ```javascript
    /// if (accountState.hasPendingState()) {
    ///   console.log('Warning: Pending state exists. Commit or discard before generating new proofs.');
    /// }
    /// ```
    #[wasm_bindgen(js_name = hasPendingState)]
    pub fn has_pending_state(&self) -> bool {
        self.inner.pending_state.is_some()
    }

    /// Gets the current confidential balance for this account asset.
    ///
    /// # Returns
    /// The balance, as a `bigint`.
    ///
    /// # Example
    /// ```javascript
    /// const balance = accountState.balance();
    /// console.log('Current balance:', balance);
    /// ```
    #[wasm_bindgen(js_name = balance, unchecked_return_type = "bigint")]
    pub fn balance(&self) -> JsValue {
        balance_to_js(self.inner.current_state.balance)
    }

    /// Gets the commitment of the current state: the leaf the chain stores in the account curve
    /// tree for it.
    ///
    /// Compare it with the chain's account tree leaf to detect stale local state.
    ///
    /// # Returns
    /// `0x` + the lowercase hex of the SCALE-encoded `AccountStateCommitment` (32 bytes, a
    /// compressed curve point), the encoding the chain stores.
    ///
    /// # Errors
    /// * Throws `Internal` if the state is corrupted and has no valid commitment.
    ///
    /// # Example
    /// ```javascript
    /// const commitment = accountState.commitment(); // '0x…' (64 hex digits)
    /// ```
    #[wasm_bindgen(js_name = commitment)]
    pub fn commitment(&self) -> Result<String, JsValue> {
        Ok(self.commitment_hex()?)
    }

    /// Gets the nullifier of the current state: the value the chain records when a proof spends
    /// this state.
    ///
    /// If the chain has recorded it, this state was already spent, and the local state is stale.
    ///
    /// # Returns
    /// `0x` + the lowercase hex of the SCALE-encoded `AccountStateNullifier` (32 bytes, a
    /// compressed curve point).
    ///
    /// # Errors
    /// * Throws `Internal` if the state is corrupted and has no valid nullifier.
    ///
    /// # Example
    /// ```javascript
    /// const nullifier = accountState.nullifier();
    /// ```
    #[wasm_bindgen(js_name = nullifier)]
    pub fn nullifier(&self) -> Result<String, JsValue> {
        Ok(self.nullifier_hex()?)
    }

    /// Gets the commitment of the pending state: the leaf the chain will insert if the last
    /// proof's transaction succeeds.
    ///
    /// A proof builder that throws partway may still leave a pending state (DART sets it before
    /// generating the proof), so call `discardPendingState()` after a failed build.
    ///
    /// # Returns
    /// The commitment, encoded as by `commitment()`, or `undefined` if there is no pending state.
    ///
    /// # Errors
    /// * Throws `Internal` if the pending state is corrupted and has no valid commitment.
    ///
    /// # Example
    /// ```javascript
    /// const proof = accountState.assetMintingProof(keys, path, did, 1000n);
    /// const next = accountState.pendingCommitment(); // the leaf the mint will insert
    /// ```
    #[wasm_bindgen(js_name = pendingCommitment)]
    pub fn pending_commitment(&self) -> Result<Option<String>, JsValue> {
        Ok(self.pending_commitment_hex()?)
    }

    /// Gets the pending-transaction counter of the current state: the number of settlement legs
    /// this account has affirmed, as sender or receiver, that are not finished for it yet. A
    /// sender or receiver affirmation adds one; a claim, a sender counter update, a sender revert
    /// or a receiver revert takes one away. Instant affirmations leave it unchanged.
    ///
    /// # Returns
    /// The counter, as a `number`.
    ///
    /// # Errors
    /// * Throws `Internal` if the counter does not fit in 32 bits (only a corrupted state can
    ///   have such a counter).
    ///
    /// # Example
    /// ```javascript
    /// const counter = accountState.counter();
    /// ```
    #[wasm_bindgen(js_name = counter)]
    pub fn counter(&self) -> Result<u32, JsValue> {
        Ok(self.counter_value()?)
    }

    /// Exports the public values of the account asset state as a JSON string, for logging and
    /// debugging.
    ///
    /// The JSON holds no secrets: the state's `rho`, randomness and identity are left out. It
    /// contains no key material, but links the account to its on-chain leaf and its next
    /// transaction's nullifier, and shows the confidential balance; don't send it to telemetry or
    /// logs. Its fields, in this order:
    /// * `assetId` - the asset ID, a number.
    /// * `balance` - the current balance, a decimal string (a balance can exceed
    ///   `Number.MAX_SAFE_INTEGER`).
    /// * `counter` - the pending-transaction counter, a number (as `counter()`).
    /// * `leafIndex` - the leaf index, a decimal string, or `null` if it is not set.
    /// * `commitment` - the current state's commitment (as `commitment()`).
    /// * `nullifier` - the current state's nullifier (as `nullifier()`).
    /// * `hasPendingState` - whether there is a pending state, a boolean.
    ///
    /// # Returns
    /// A JSON string, such as
    /// `{"assetId":1,"balance":"1000","counter":0,"leafIndex":"7","commitment":"0x…","nullifier":"0x…","hasPendingState":false}`.
    ///
    /// # Errors
    /// * Throws `Internal` if the state is corrupted (no valid commitment or nullifier, or a
    ///   counter wider than 32 bits).
    ///
    /// # Example
    /// ```javascript
    /// console.log('Account State:', accountState.toJson());
    /// ```
    #[wasm_bindgen(js_name = toJson)]
    pub fn to_json(&self) -> Result<String, JsValue> {
        Ok(self.json()?)
    }

    /// Generates a zero-knowledge proof for minting new assets to this account.
    ///
    /// This proof demonstrates that the account holder has the authority to mint
    /// assets without revealing the amount or account details. The proof must be
    /// submitted via `PolymeshSigner.mintAsset()`.
    ///
    /// # Arguments
    /// * `keys` - The account keys proving ownership of this account.
    /// * `path` - The curve tree path from the account leaf to the tree root, obtained
    ///   from `AccountCurveTree.getLeafPathAndRoot()`.
    /// * `did` - The identity ID (DID) of the account holder. Accepts:
    ///   - Hex string with or without "0x" prefix (e.g., "0x1234...")
    ///   - 32-byte `Uint8Array`
    /// * `amount` - The amount to mint. Accepts:
    ///   - JavaScript number (e.g., `1000`)
    ///   - JavaScript BigInt (e.g., `1000n`)
    ///   - Decimal string (e.g., `"1000"`)
    ///   - Hex string with 0x prefix (e.g., `"0x3e8"`)
    ///
    /// # Returns
    /// An `AssetMintingProof` that can be submitted to the blockchain.
    ///
    /// # Errors
    /// * Throws `ProofFailed` if the proof generation fails.
    /// * Throws `InvalidInput` if the amount isn't a valid `BalanceLike`, or the DID isn't 32 bytes.
    ///
    /// # Example
    /// ```javascript
    /// const leafIndex = issuerAccountState.leafIndex();
    /// const path = await accountCurveTree.getLeafPathAndRoot(leafIndex);
    /// const mintAmount = 1000000n;
    ///
    /// const mintingProof = issuerAccountState.assetMintingProof(
    ///   issuerKeys,
    ///   path,
    ///   issuerDid,
    ///   mintAmount
    /// );
    ///
    /// const results = await issuer.mintAsset(mintingProof);
    /// issuerAccountState.commitPendingState(results.leafIndex());
    /// ```
    #[wasm_bindgen(js_name = assetMintingProof)]
    pub fn asset_minting_proof(
        &mut self,
        keys: &AccountKeys,
        path: &AccountLeafPathAndRoot,
        did: DidLike,
        amount: BalanceLike,
    ) -> Result<AssetMintingProof, JsValue> {
        let did = parse_did(&did)?;
        let amount = parse_balance(&amount, "amount")?;
        let mut rng = rand::rngs::OsRng;

        let proof = NativeAssetMintingProof::new(
            &mut rng,
            &keys.inner,
            &did.0,
            &mut self.inner,
            &path.path,
            amount,
        )
        .map_err(|e| {
            WasmError::proof_failed(format!("Failed to generate asset minting proof: {}", e))
        })?;

        Ok(AssetMintingProof { inner: proof })
    }

    /// Generates a zero-knowledge proof for the sender to affirm their participation in a settlement leg.
    ///
    /// As the sender in a confidential asset transfer, you must affirm the settlement leg
    /// by proving you have sufficient balance without revealing the amount. This proof
    /// decrements your balance by the transfer amount and locks it for the settlement.
    ///
    /// # Arguments
    /// * `keys` - The account keys proving ownership of this account.
    /// * `path` - The curve tree path from the account leaf to the tree root.
    /// * `legRef` - The leg, `{ settlementRef, legId }`: a `LegRef` as a proof's `legRef()` returns
    ///   it. `settlementRef` is the 32-byte settlement reference, as a `Uint8Array` or a hex string
    ///   with an optional `0x`/`0X` prefix, and `legId` the leg's index in the settlement, an
    ///   integer from 0 to 255.
    /// * `legEnc` - The encrypted settlement leg.
    /// * `check` - What the decrypted leg must hold, `{ assetId, amount? }`: `assetId`, an integer
    ///   from 0 to 2^32 - 1, must be the leg's asset, and `amount`, a `BalanceLike`, if given (not
    ///   `null` or `undefined`), the leg's amount.
    ///
    /// # Returns
    /// A `SenderAffirmationProof` that can be submitted via `PolymeshSigner.senderAffirmation()`.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if `legRef` or `check` isn't a plain object, or one of their fields
    ///   is invalid. The arguments are checked before the leg is decrypted.
    /// * Throws `DecryptFailed` if the keys can't decrypt the leg as its sender.
    /// * Throws `AssetMismatch` if the leg's asset isn't `check.assetId`.
    /// * Throws `AmountMismatch` if `check.amount` is given and isn't the leg's amount.
    /// * Throws `ProofFailed` if proof generation fails.
    ///
    /// # Example
    /// ```javascript
    /// const settlementLegs = await client.getSettlementLegs(settlementRef);
    /// const encryptedLeg = settlementLegs.getLeg(0);
    /// const leafIndex = senderAccountState.leafIndex();
    /// const path = await accountCurveTree.getLeafPathAndRoot(leafIndex);
    ///
    /// const senderProof = senderAccountState.senderAffirmationProof(
    ///   senderKeys,
    ///   path,
    ///   { settlementRef, legId: 0 },
    ///   encryptedLeg,
    ///   { assetId }, // no amount: take the leg's
    /// );
    ///
    /// const results = await sender.senderAffirmation(senderProof);
    /// senderAccountState.commitPendingState(results.leafIndex());
    /// ```
    #[wasm_bindgen(js_name = senderAffirmationProof)]
    pub fn sender_affirmation_proof(
        &mut self,
        keys: &AccountKeys,
        path: &AccountLeafPathAndRoot,
        #[wasm_bindgen(js_name = legRef, unchecked_param_type = "LegRefLike")] leg_ref: JsValue,
        #[wasm_bindgen(js_name = legEnc)] leg_enc: &SettlementLegEncrypted,
        #[wasm_bindgen(unchecked_param_type = "LegCheck")] check: JsValue,
    ) -> Result<SenderAffirmationProof, JsValue> {
        let leg_ref = parse_leg_ref(&leg_ref)?;
        let check = parse_leg_check(&check)?;
        let inner =
            self.sender_affirmation(&keys.inner, &path.path, &leg_ref, &leg_enc.inner, check)?;
        Ok(SenderAffirmationProof { inner })
    }

    /// Generates a zero-knowledge proof for the sender to update their transaction counter
    /// without transferring assets.
    ///
    /// This is used to increment the sender's transaction counter for a settlement leg
    /// without actually transferring the locked assets. This can be useful in certain
    /// settlement workflows where the counter needs to be updated separately.
    ///
    /// # Arguments
    /// * `keys` - The account keys proving ownership of this account.
    /// * `path` - The curve tree path from the account leaf to the tree root.
    /// * `legRef` - The leg, `{ settlementRef, legId }`: a `LegRef` as a proof's `legRef()` returns
    ///   it. `settlementRef` is the 32-byte settlement reference, as a `Uint8Array` or a hex string
    ///   with an optional `0x`/`0X` prefix, and `legId` the leg's index in the settlement, an
    ///   integer from 0 to 255.
    /// * `legEnc` - The encrypted settlement leg.
    /// * `check` - What the decrypted leg must hold, `{ assetId, amount? }`: `assetId`, an integer
    ///   from 0 to 2^32 - 1, must be the leg's asset, and `amount`, a `BalanceLike`, if given (not
    ///   `null` or `undefined`), the leg's amount.
    ///
    /// # Returns
    /// A `SenderCounterUpdateProof` that can be submitted to the blockchain.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if `legRef` or `check` isn't a plain object, or one of their fields
    ///   is invalid. The arguments are checked before the leg is decrypted.
    /// * Throws `DecryptFailed` if the keys can't decrypt the leg as its sender.
    /// * Throws `AssetMismatch` if the leg's asset isn't `check.assetId`.
    /// * Throws `AmountMismatch` if `check.amount` is given and isn't the leg's amount.
    /// * Throws `ProofFailed` if proof generation fails.
    ///
    /// # Example
    /// ```javascript
    /// const proof = accountState.senderCounterUpdateProof(
    ///   keys,
    ///   path,
    ///   { settlementRef, legId: 0 },
    ///   encryptedLeg,
    ///   { assetId }, // no amount: take the leg's
    /// );
    /// ```
    #[wasm_bindgen(js_name = senderCounterUpdateProof)]
    pub fn sender_counter_update_proof(
        &mut self,
        keys: &AccountKeys,
        path: &AccountLeafPathAndRoot,
        #[wasm_bindgen(js_name = legRef, unchecked_param_type = "LegRefLike")] leg_ref: JsValue,
        #[wasm_bindgen(js_name = legEnc)] leg_enc: &SettlementLegEncrypted,
        #[wasm_bindgen(unchecked_param_type = "LegCheck")] check: JsValue,
    ) -> Result<SenderCounterUpdateProof, JsValue> {
        let leg_ref = parse_leg_ref(&leg_ref)?;
        let check = parse_leg_check(&check)?;
        let inner =
            self.sender_counter_update(&keys.inner, &path.path, &leg_ref, &leg_enc.inner, check)?;
        Ok(SenderCounterUpdateProof { inner })
    }

    /// Generates a zero-knowledge proof for the sender to revert their affirmation of a
    /// settlement leg.
    ///
    /// The proof takes back the leg amount that the sender's affirmation took from the balance,
    /// and takes away the pending transaction counter that the affirmation added (see
    /// `counter()`).
    ///
    /// The chain accepts the revert only if this account has affirmed this leg as sender, and
    /// only while the settlement is pending or after it was rejected:
    /// * On a pending settlement, the revert **rejects the whole settlement**, and this leg's
    ///   sender status becomes final, so it can't be affirmed again. It is not a harmless undo.
    /// * On a rejected settlement, it takes the amount back (and finalizes the settlement once
    ///   every party has finished).
    /// * Once the settlement has executed, the chain refuses the revert
    ///   (`SettlementAlreadyExecuted`): update the counter with `senderCounterUpdateProof()`
    ///   instead. If this account hasn't affirmed the leg, it fails with
    ///   `InvalidAffirmationStatusTransition`.
    ///
    /// This method can't see the settlement's or the leg's status on chain. A revert the chain
    /// refuses still builds a proof and leaves a pending state: if the transaction fails, call
    /// `discardPendingState()`.
    ///
    /// The chain's refusals (dispatch errors, Polymesh v8.2.1), for the sender:
    /// * `SettlementAlreadyExecuted` - the settlement is neither pending nor rejected: it has
    ///   executed, or it was rejected and has since been finalized.
    /// * `AlreadyFinalized` - this account already reverted the leg, or affirmed it with an
    ///   instant affirmation.
    /// * `InvalidAffirmationStatusTransition` - this account never affirmed the leg.
    /// * `LegNotFound` - the settlement has no leg `legId`.
    /// * `SettlementNotFound`, `NullifierAlreadyUsed` (the state was already spent: resync it),
    ///   `CurveTreeRootNotFound` (the path's root expired: rebuild with a fresh path) and
    ///   `InvalidProof`.
    ///
    /// `AlreadyRejected` doesn't occur, although the pallet's documentation lists it: the chain
    /// sets a rejected status only on a mediator that rejects the leg, never on the sender.
    ///
    /// # Arguments
    /// * `keys` - The account keys proving ownership of this account.
    /// * `path` - The curve tree path from the account leaf to the tree root.
    /// * `legRef` - The leg, `{ settlementRef, legId }`: a `LegRef` as a proof's `legRef()` returns
    ///   it. `settlementRef` is the 32-byte settlement reference, as a `Uint8Array` or a hex string
    ///   with an optional `0x`/`0X` prefix, and `legId` the leg's index in the settlement, an
    ///   integer from 0 to 255.
    /// * `legEnc` - The encrypted settlement leg.
    /// * `check` - What the decrypted leg must hold, `{ assetId, amount? }`: `assetId`, an integer
    ///   from 0 to 2^32 - 1, must be the leg's asset, and `amount`, a `BalanceLike`, if given (not
    ///   `null` or `undefined`), the leg's amount.
    ///
    /// # Returns
    /// A `SenderRevertAffirmationProof` that can be submitted to the blockchain.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if `legRef` or `check` isn't a plain object, or one of their fields
    ///   is invalid. The arguments are checked before the leg is decrypted.
    /// * Throws `DecryptFailed` if the keys can't decrypt the leg as its sender.
    /// * Throws `AssetMismatch` if the leg's asset isn't `check.assetId`.
    /// * Throws `AmountMismatch` if `check.amount` is given and isn't the leg's amount.
    /// * Throws `ProofFailed` if proof generation fails.
    ///
    /// # Example
    /// ```javascript
    /// const revertProof = senderAccountState.senderRevertAffirmationProof(
    ///   senderKeys,
    ///   path,
    ///   { settlementRef, legId: 0 },
    ///   encryptedLeg,
    ///   { assetId }, // no amount: take the leg's
    /// );
    ///
    /// try {
    ///   const results = await sender.senderRevert(revertProof);
    ///   senderAccountState.commitPendingState(results.leafIndex());
    /// } catch (err) {
    ///   // Refused by the chain (`TransactionRefused`, `err.dispatchError` such as
    ///   // `'ConfidentialAssets.SettlementAlreadyExecuted'`): nothing changed on chain, so
    ///   // drop the pending state. A `Chain` error is an unknown outcome (the transaction may
    ///   // have landed): keep it, look up `revertProof.nullifier()` and resync with
    ///   // `applyObservedTransition` if it landed, or call `discardPendingState()` once you
    ///   // know it didn't.
    ///   if (err.code === 'TransactionRefused') {
    ///     senderAccountState.discardPendingState();
    ///   }
    ///   throw err;
    /// }
    /// ```
    #[wasm_bindgen(js_name = senderRevertAffirmationProof)]
    pub fn sender_revert_affirmation_proof(
        &mut self,
        keys: &AccountKeys,
        path: &AccountLeafPathAndRoot,
        #[wasm_bindgen(js_name = legRef, unchecked_param_type = "LegRefLike")] leg_ref: JsValue,
        #[wasm_bindgen(js_name = legEnc)] leg_enc: &SettlementLegEncrypted,
        #[wasm_bindgen(unchecked_param_type = "LegCheck")] check: JsValue,
    ) -> Result<SenderRevertAffirmationProof, JsValue> {
        let leg_ref = parse_leg_ref(&leg_ref)?;
        let check = parse_leg_check(&check)?;
        let inner = self.sender_revert_affirmation(
            &keys.inner,
            &path.path,
            &leg_ref,
            &leg_enc.inner,
            check,
        )?;
        Ok(SenderRevertAffirmationProof { inner })
    }

    /// Generates a zero-knowledge proof for the receiver to affirm their participation
    /// in a settlement leg.
    ///
    /// As the receiver in a confidential asset transfer, you must affirm the settlement leg
    /// by proving you can receive the assets. This doesn't immediately credit your balance;
    /// you must call `receiverClaimProof()` after both parties have affirmed to actually
    /// claim the transferred assets.
    ///
    /// # Arguments
    /// * `keys` - The account keys proving ownership of this account.
    /// * `path` - The curve tree path from the account leaf to the tree root.
    /// * `legRef` - The leg, `{ settlementRef, legId }`: a `LegRef` as a proof's `legRef()` returns
    ///   it. `settlementRef` is the 32-byte settlement reference, as a `Uint8Array` or a hex string
    ///   with an optional `0x`/`0X` prefix, and `legId` the leg's index in the settlement, an
    ///   integer from 0 to 255.
    /// * `legEnc` - The encrypted settlement leg.
    /// * `check` - What the decrypted leg must hold, `{ assetId, amount? }`: `assetId`, an integer
    ///   from 0 to 2^32 - 1, must be the leg's asset, and `amount`, a `BalanceLike`, if given (not
    ///   `null` or `undefined`), the leg's amount.
    ///
    /// # Returns
    /// A `ReceiverAffirmationProof` that can be submitted via `PolymeshSigner.receiverAffirmation()`.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if `legRef` or `check` isn't a plain object, or one of their fields
    ///   is invalid. The arguments are checked before the leg is decrypted.
    /// * Throws `DecryptFailed` if the keys can't decrypt the leg as its receiver.
    /// * Throws `AssetMismatch` if the leg's asset isn't `check.assetId`.
    /// * Throws `AmountMismatch` if `check.amount` is given and isn't the leg's amount.
    /// * Throws `ProofFailed` if proof generation fails.
    ///
    /// # Example
    /// ```javascript
    /// const settlementLegs = await client.getSettlementLegs(settlementRef);
    /// const encryptedLeg = settlementLegs.getLeg(0);
    /// const leafIndex = receiverAccountState.leafIndex();
    /// const path = await accountCurveTree.getLeafPathAndRoot(leafIndex);
    ///
    /// const receiverProof = receiverAccountState.receiverAffirmationProof(
    ///   receiverKeys,
    ///   path,
    ///   { settlementRef, legId: 0 },
    ///   encryptedLeg,
    ///   { assetId }, // no amount: take the leg's
    /// );
    ///
    /// const results = await receiver.receiverAffirmation(receiverProof);
    /// receiverAccountState.commitPendingState(results.leafIndex());
    /// ```
    #[wasm_bindgen(js_name = receiverAffirmationProof)]
    pub fn receiver_affirmation_proof(
        &mut self,
        keys: &AccountKeys,
        path: &AccountLeafPathAndRoot,
        #[wasm_bindgen(js_name = legRef, unchecked_param_type = "LegRefLike")] leg_ref: JsValue,
        #[wasm_bindgen(js_name = legEnc)] leg_enc: &SettlementLegEncrypted,
        #[wasm_bindgen(unchecked_param_type = "LegCheck")] check: JsValue,
    ) -> Result<ReceiverAffirmationProof, JsValue> {
        let leg_ref = parse_leg_ref(&leg_ref)?;
        let check = parse_leg_check(&check)?;
        let inner =
            self.receiver_affirmation(&keys.inner, &path.path, &leg_ref, &leg_enc.inner, check)?;
        Ok(ReceiverAffirmationProof { inner })
    }

    /// Generates a zero-knowledge proof for the receiver to claim assets from an affirmed
    /// settlement leg.
    ///
    /// After both the sender and receiver have affirmed a settlement leg, the receiver must
    /// generate and submit a claim proof to actually receive the transferred assets into their
    /// confidential balance. This is the final step in a confidential asset transfer.
    ///
    /// # Arguments
    /// * `keys` - The account keys proving ownership of this account.
    /// * `path` - The curve tree path from the account leaf to the tree root.
    /// * `legRef` - The leg, `{ settlementRef, legId }`: a `LegRef` as a proof's `legRef()` returns
    ///   it. `settlementRef` is the 32-byte settlement reference, as a `Uint8Array` or a hex string
    ///   with an optional `0x`/`0X` prefix, and `legId` the leg's index in the settlement, an
    ///   integer from 0 to 255.
    /// * `legEnc` - The encrypted settlement leg.
    /// * `check` - What the decrypted leg must hold, `{ assetId, amount? }`: `assetId`, an integer
    ///   from 0 to 2^32 - 1, must be the leg's asset, and `amount`, a `BalanceLike`, if given (not
    ///   `null` or `undefined`), the leg's amount.
    ///
    /// # Returns
    /// A `ReceiverClaimProof` that can be submitted via `PolymeshSigner.receiverClaim()`.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if `legRef` or `check` isn't a plain object, or one of their fields
    ///   is invalid. The arguments are checked before the leg is decrypted.
    /// * Throws `DecryptFailed` if the keys can't decrypt the leg as its receiver.
    /// * Throws `AssetMismatch` if the leg's asset isn't `check.assetId`.
    /// * Throws `AmountMismatch` if `check.amount` is given and isn't the leg's amount.
    /// * Throws `ProofFailed` if proof generation fails.
    ///
    /// # Example
    /// ```javascript
    /// // After both parties have affirmed, the receiver can claim
    /// const settlementLegs = await client.getSettlementLegs(settlementRef);
    /// const encryptedLeg = settlementLegs.getLeg(0);
    /// const leafIndex = receiverAccountState.leafIndex();
    /// const path = await accountCurveTree.getLeafPathAndRoot(leafIndex);
    ///
    /// const claimProof = receiverAccountState.receiverClaimProof(
    ///   receiverKeys,
    ///   path,
    ///   { settlementRef, legId: 0 },
    ///   encryptedLeg,
    ///   { assetId }, // no amount: take the leg's
    /// );
    ///
    /// const results = await receiver.receiverClaim(claimProof);
    /// receiverAccountState.commitPendingState(results.leafIndex());
    ///
    /// // The receiver's balance is now updated with the transferred amount
    /// console.log('New balance:', receiverAccountState.balance());
    /// ```
    #[wasm_bindgen(js_name = receiverClaimProof)]
    pub fn receiver_claim_proof(
        &mut self,
        keys: &AccountKeys,
        path: &AccountLeafPathAndRoot,
        #[wasm_bindgen(js_name = legRef, unchecked_param_type = "LegRefLike")] leg_ref: JsValue,
        #[wasm_bindgen(js_name = legEnc)] leg_enc: &SettlementLegEncrypted,
        #[wasm_bindgen(unchecked_param_type = "LegCheck")] check: JsValue,
    ) -> Result<ReceiverClaimProof, JsValue> {
        let leg_ref = parse_leg_ref(&leg_ref)?;
        let check = parse_leg_check(&check)?;
        let inner =
            self.receiver_claim(&keys.inner, &path.path, &leg_ref, &leg_enc.inner, check)?;
        Ok(ReceiverClaimProof { inner })
    }

    /// Generates a zero-knowledge proof for the receiver to revert their affirmation of a
    /// settlement leg.
    ///
    /// The balance is unchanged: the proof takes away the pending transaction counter that the
    /// affirmation added (see `counter()`).
    ///
    /// The chain accepts the revert only if this account has affirmed this leg as receiver, and
    /// only while the settlement is pending or after it was rejected:
    /// * On a pending settlement, the revert **rejects the whole settlement**, and this leg's
    ///   receiver status becomes final, so it can't be affirmed again. It is not a harmless undo.
    /// * On a rejected settlement, it releases the receiver's affirmation (and finalizes the
    ///   settlement once every party has).
    /// * Once the settlement has executed, the chain refuses the revert
    ///   (`SettlementAlreadyExecuted`): claim the leg with `receiverClaimProof()` instead. If this
    ///   account hasn't affirmed the leg, it fails with `InvalidAffirmationStatusTransition`.
    ///
    /// This method checks only that `counter()` is above 0; it can't see the settlement's or the
    /// leg's status on chain. A revert the chain refuses still builds a proof and leaves a pending
    /// state: if the transaction fails, call `discardPendingState()`.
    ///
    /// Submit the proof with `PolymeshSigner.receiverRevert()`, or as the
    /// `confidentialAssets.receiverRevertAffirmation` extrinsic with Polkadot.js
    /// (`proof.toHex()`).
    ///
    /// It takes the same arguments as `receiverAffirmationProof()`, and checks them in the same order.
    ///
    /// The chain's refusals (dispatch errors, Polymesh v8.2.1), for the receiver:
    /// * `SettlementAlreadyExecuted` - the settlement is neither pending nor rejected: it has
    ///   executed, or it was rejected and has since been finalized.
    /// * `AlreadyFinalized` - this account already reverted the leg, or affirmed it with an
    ///   instant affirmation.
    /// * `InvalidAffirmationStatusTransition` - this account never affirmed the leg.
    /// * `LegNotFound` - the settlement has no leg `legId`.
    /// * `SettlementNotFound`, `NullifierAlreadyUsed` (the state was already spent: resync it),
    ///   `CurveTreeRootNotFound` (the path's root expired: rebuild with a fresh path) and
    ///   `InvalidProof`.
    ///
    /// `AlreadyRejected` doesn't occur, although the pallet's documentation lists it: the chain
    /// sets a rejected status only on a mediator that rejects the leg, never on the receiver.
    ///
    /// # Arguments
    /// * `keys` - The account keys proving ownership of this account.
    /// * `path` - The curve tree path from the account leaf to the tree root.
    /// * `legRef` - The leg, `{ settlementRef, legId }`: a `LegRef` as a proof's `legRef()` returns
    ///   it. `settlementRef` is the 32-byte settlement reference, as a `Uint8Array` or a hex string
    ///   with an optional `0x`/`0X` prefix, and `legId` the leg's index in the settlement, an
    ///   integer from 0 to 255.
    /// * `legEnc` - The encrypted settlement leg.
    /// * `check` - What the decrypted leg must hold, `{ assetId, amount? }`: `assetId`, an integer
    ///   from 0 to 2^32 - 1, must be the leg's asset, and `amount`, a `BalanceLike`, if given (not
    ///   `null` or `undefined`), the leg's amount.
    ///
    /// # Returns
    /// A `ReceiverRevertAffirmationProof` that can be submitted via
    /// `PolymeshSigner.receiverRevert()`.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if `legRef` or `check` isn't a plain object, or one of their fields
    ///   is invalid. The arguments are checked before the leg is decrypted.
    /// * Throws `DecryptFailed` if the keys can't decrypt the leg as its receiver.
    /// * Throws `AssetMismatch` if the leg's asset isn't `check.assetId`.
    /// * Throws `AmountMismatch` if `check.amount` is given and isn't the leg's amount.
    /// * Throws `ProofFailed` if proof generation fails, for example when `counter()` is 0, so
    ///   there is no affirmation to revert.
    ///
    /// # Example
    /// ```javascript
    /// const revertProof = receiverAccountState.receiverRevertAffirmationProof(
    ///   receiverKeys,
    ///   path,
    ///   { settlementRef, legId: 0 },
    ///   encryptedLeg,
    ///   { assetId }, // no amount: take the leg's
    /// );
    ///
    /// try {
    ///   const results = await receiver.receiverRevert(revertProof);
    ///   receiverAccountState.commitPendingState(results.leafIndex());
    /// } catch (err) {
    ///   // Refused by the chain (`TransactionRefused`, `err.dispatchError` such as
    ///   // `'ConfidentialAssets.SettlementAlreadyExecuted'`): nothing changed on chain, so
    ///   // drop the pending state. A `Chain` error is an unknown outcome (the transaction may
    ///   // have landed): keep it, look up `revertProof.nullifier()` and resync with
    ///   // `applyObservedTransition` if it landed, or call `discardPendingState()` once you
    ///   // know it didn't.
    ///   if (err.code === 'TransactionRefused') {
    ///     receiverAccountState.discardPendingState();
    ///   }
    ///   throw err;
    /// }
    /// ```
    #[wasm_bindgen(js_name = receiverRevertAffirmationProof)]
    pub fn receiver_revert_affirmation_proof(
        &mut self,
        keys: &AccountKeys,
        path: &AccountLeafPathAndRoot,
        #[wasm_bindgen(js_name = legRef, unchecked_param_type = "LegRefLike")] leg_ref: JsValue,
        #[wasm_bindgen(js_name = legEnc)] leg_enc: &SettlementLegEncrypted,
        #[wasm_bindgen(unchecked_param_type = "LegCheck")] check: JsValue,
    ) -> Result<ReceiverRevertAffirmationProof, JsValue> {
        let leg_ref = parse_leg_ref(&leg_ref)?;
        let check = parse_leg_check(&check)?;
        let inner = self.receiver_revert_affirmation(
            &keys.inner,
            &path.path,
            &leg_ref,
            &leg_enc.inner,
            check,
        )?;
        Ok(ReceiverRevertAffirmationProof { inner })
    }

    /// Generates a zero-knowledge proof for the sender to affirm a settlement leg and send its
    /// amount at once.
    ///
    /// The balance goes down by the leg amount when the proof's pending state is committed, and
    /// `counter()` is unchanged: unlike `senderAffirmationProof()`, no `senderCounterUpdateProof()`
    /// follows.
    ///
    /// The chain (`confidentialAssets.instantSenderAffirmation`) accepts it only as the
    /// settlement's **last pending affirmation**, and executes the settlement in the same
    /// transaction:
    /// * Every other party of every leg of the settlement, mediators included, must have
    ///   affirmed already, with an ordinary affirmation. So only one party of a settlement can
    ///   affirm instantly with this call. To settle a whole settlement in one transaction
    ///   instead, build every party's affirmation with the submitting signer's account as
    ///   `submitter`, bundle them with `InstantSettlementProofBuilder`, and submit the bundle
    ///   with `executeInstantSettlement`.
    /// * The chain first checks that the settlement has exactly one pending affirmation left,
    ///   and otherwise refuses with `NotLastPendingAffirmation`. That is the usual refusal, also
    ///   for a settlement that is unknown, executed or rejected: the chain drops the count when
    ///   the settlement executes or is rejected. So `SettlementNotPending`, `AlreadyRejected`
    ///   and `AlreadyFinalized`, which the pallet also has, don't occur here in practice.
    /// * With one affirmation left, `InvalidAffirmationStatusTransition` means this account has
    ///   already affirmed this leg (the one left is someone else's), and `LegNotFound` means the
    ///   settlement has no leg `legId`.
    /// * Then this leg is finished for this account at once, and the settlement executes. The
    ///   parties that affirmed the ordinary way still finish their own legs (receivers claim
    ///   with `receiverClaimProof()`, senders update their counter with
    ///   `senderCounterUpdateProof()`); the settlement is finalized once they all have.
    ///
    /// A refused instant affirmation still pays the transaction fee: the chain refuses it once
    /// the transaction is included. So check before building, as the example does:
    /// `api.query.confidentialAssets.settlementPendingAffirmations(settlementRef)` must be `1`,
    /// and `api.query.confidentialAssets.legAffirmationStatus(settlementRef, legId, 'Sender')`
    /// must be `Pending`. The check is a snapshot: another party can still reject the settlement
    /// (by reverting its affirmation) before the transaction is included, and then the chain
    /// refuses this one with `NotLastPendingAffirmation`.
    ///
    /// This method can't see the settlement on chain. A refused affirmation still builds a proof
    /// and leaves a pending state, and the refused transaction changes nothing on chain: if the
    /// chain refuses it, call `discardPendingState()`.
    ///
    /// Submit the proof with `PolymeshSigner.instantSenderAffirmation()`, or as the
    /// `confidentialAssets.instantSenderAffirmation` extrinsic with Polkadot.js (`proof.toHex()`).
    ///
    /// It takes the same arguments as `senderAffirmationProof()`, and checks them in the same order,
    /// with the same errors.
    ///
    /// # Arguments
    /// * `keys` - The account keys proving ownership of this account.
    /// * `path` - The curve tree path from the account leaf to the tree root.
    /// * `legRef` - The leg, `{ settlementRef, legId }`: a `LegRef` as a proof's `legRef()` returns
    ///   it. `settlementRef` is the 32-byte settlement reference, as a `Uint8Array` or a hex string
    ///   with an optional `0x`/`0X` prefix, and `legId` the leg's index in the settlement, an
    ///   integer from 0 to 255.
    /// * `legEnc` - The encrypted settlement leg.
    /// * `check` - What the decrypted leg must hold, `{ assetId, amount? }`: `assetId`, an integer
    ///   from 0 to 2^32 - 1, must be the leg's asset, and `amount`, a `BalanceLike`, if given (not
    ///   `null` or `undefined`), the leg's amount.
    ///
    /// # Returns
    /// An `InstantSenderAffirmationProof` that can be submitted via
    /// `PolymeshSigner.instantSenderAffirmation()`.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if `legRef` or `check` isn't a plain object, or one of their fields
    ///   is invalid. The arguments are checked before the leg is decrypted.
    /// * Throws `DecryptFailed` if the keys can't decrypt the leg as its sender.
    /// * Throws `AssetMismatch` if the leg's asset isn't `check.assetId`.
    /// * Throws `AmountMismatch` if `check.amount` is given and isn't the leg's amount.
    /// * Throws `ProofFailed` if proof generation fails, for example when the balance is below
    ///   the leg amount.
    ///
    /// # Example
    /// ```javascript
    /// // Before building: is this the settlement's last pending affirmation? (A snapshot.)
    /// const pending = await api.query.confidentialAssets.settlementPendingAffirmations(
    ///   settlementRef
    /// );
    /// const status = await api.query.confidentialAssets.legAffirmationStatus(
    ///   settlementRef, 0, 'Sender'
    /// );
    /// if (pending.toNumber() !== 1 || status.isNone || !status.unwrap().isPending) {
    ///   // The settlement isn't pending, other parties have yet to affirm (affirm with
    ///   // `senderAffirmationProof()` instead), or this account has already affirmed the leg.
    ///   throw new Error(
    ///     "An instant affirmation would be refused: not the settlement's last pending " +
    ///     'affirmation for this sender'
    ///   );
    /// }
    ///
    /// const proof = senderAccountState.instantSenderAffirmationProof(
    ///   senderKeys,
    ///   path,
    ///   { settlementRef, legId: 0 },
    ///   encryptedLeg,
    ///   { assetId }, // no amount: take the leg's
    /// );
    ///
    /// try {
    ///   const results = await sender.instantSenderAffirmation(proof);
    ///   senderAccountState.commitPendingState(results.leafIndex());
    /// } catch (err) {
    ///   // Refused by the chain (`TransactionRefused`, `err.dispatchError` such as
    ///   // `'ConfidentialAssets.NotLastPendingAffirmation'`): nothing changed on chain, so
    ///   // drop the pending state. A `Chain` error is an unknown outcome (the transaction may
    ///   // have landed): keep it, look up `proof.nullifier()` and resync with
    ///   // `applyObservedTransition` if it landed, or call `discardPendingState()` once you
    ///   // know it didn't.
    ///   if (err.code === 'TransactionRefused') {
    ///     senderAccountState.discardPendingState();
    ///   }
    ///   throw err;
    /// }
    /// ```
    #[wasm_bindgen(js_name = instantSenderAffirmationProof)]
    pub fn instant_sender_affirmation_proof(
        &mut self,
        keys: &AccountKeys,
        path: &AccountLeafPathAndRoot,
        #[wasm_bindgen(js_name = legRef, unchecked_param_type = "LegRefLike")] leg_ref: JsValue,
        #[wasm_bindgen(js_name = legEnc)] leg_enc: &SettlementLegEncrypted,
        #[wasm_bindgen(unchecked_param_type = "LegCheck")] check: JsValue,
        submitter: Option<BytesLike>,
    ) -> Result<InstantSenderAffirmationProof, JsValue> {
        let leg_ref = parse_leg_ref(&leg_ref)?;
        let check = parse_leg_check(&check)?;
        let ctx = submitter_context(submitter.as_deref())?;
        let inner = self.instant_sender_affirmation(
            &keys.inner,
            &path.path,
            &leg_ref,
            &leg_enc.inner,
            check,
            &ctx,
        )?;
        Ok(InstantSenderAffirmationProof { inner })
    }

    /// Generates a zero-knowledge proof for the receiver to affirm a settlement leg and receive
    /// its amount at once.
    ///
    /// The balance goes up by the leg amount when the proof's pending state is committed, and
    /// `counter()` is unchanged: unlike `receiverAffirmationProof()`, no `receiverClaimProof()`
    /// follows.
    ///
    /// The chain (`confidentialAssets.instantReceiverAffirmation`) accepts it only as the
    /// settlement's **last pending affirmation**, and executes the settlement in the same
    /// transaction:
    /// * Every other party of every leg of the settlement, mediators included, must have
    ///   affirmed already, with an ordinary affirmation. So only one party of a settlement can
    ///   affirm instantly with this call. To settle a whole settlement in one transaction
    ///   instead, build every party's affirmation with the submitting signer's account as
    ///   `submitter`, bundle them with `InstantSettlementProofBuilder`, and submit the bundle
    ///   with `executeInstantSettlement`.
    /// * The chain first checks that the settlement has exactly one pending affirmation left,
    ///   and otherwise refuses with `NotLastPendingAffirmation`. That is the usual refusal, also
    ///   for a settlement that is unknown, executed or rejected: the chain drops the count when
    ///   the settlement executes or is rejected. So `SettlementNotPending`, `AlreadyRejected`
    ///   and `AlreadyFinalized`, which the pallet also has, don't occur here in practice.
    /// * With one affirmation left, `InvalidAffirmationStatusTransition` means this account has
    ///   already affirmed this leg (the one left is someone else's), and `LegNotFound` means the
    ///   settlement has no leg `legId`.
    /// * Then this leg is finished for this account at once, and the settlement executes. The
    ///   parties that affirmed the ordinary way still finish their own legs (receivers claim
    ///   with `receiverClaimProof()`, senders update their counter with
    ///   `senderCounterUpdateProof()`); the settlement is finalized once they all have.
    ///
    /// A refused instant affirmation still pays the transaction fee: the chain refuses it once
    /// the transaction is included. So check before building, as the example does:
    /// `api.query.confidentialAssets.settlementPendingAffirmations(settlementRef)` must be `1`,
    /// and `api.query.confidentialAssets.legAffirmationStatus(settlementRef, legId, 'Receiver')`
    /// must be `Pending`. The check is a snapshot: another party can still reject the settlement
    /// (by reverting its affirmation) before the transaction is included, and then the chain
    /// refuses this one with `NotLastPendingAffirmation`.
    ///
    /// This method can't see the settlement on chain. A refused affirmation still builds a proof
    /// and leaves a pending state, and the refused transaction changes nothing on chain: if the
    /// chain refuses it, call `discardPendingState()`.
    ///
    /// Submit the proof with `PolymeshSigner.instantReceiverAffirmation()`, or as the
    /// `confidentialAssets.instantReceiverAffirmation` extrinsic with Polkadot.js
    /// (`proof.toHex()`).
    ///
    /// It takes the same arguments as `receiverAffirmationProof()`, and checks them in the same order,
    /// with the same errors.
    ///
    /// # Arguments
    /// * `keys` - The account keys proving ownership of this account.
    /// * `path` - The curve tree path from the account leaf to the tree root.
    /// * `legRef` - The leg, `{ settlementRef, legId }`: a `LegRef` as a proof's `legRef()` returns
    ///   it. `settlementRef` is the 32-byte settlement reference, as a `Uint8Array` or a hex string
    ///   with an optional `0x`/`0X` prefix, and `legId` the leg's index in the settlement, an
    ///   integer from 0 to 255.
    /// * `legEnc` - The encrypted settlement leg.
    /// * `check` - What the decrypted leg must hold, `{ assetId, amount? }`: `assetId`, an integer
    ///   from 0 to 2^32 - 1, must be the leg's asset, and `amount`, a `BalanceLike`, if given (not
    ///   `null` or `undefined`), the leg's amount.
    ///
    /// # Returns
    /// An `InstantReceiverAffirmationProof` that can be submitted via
    /// `PolymeshSigner.instantReceiverAffirmation()`.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if `legRef` or `check` isn't a plain object, or one of their fields
    ///   is invalid. The arguments are checked before the leg is decrypted.
    /// * Throws `DecryptFailed` if the keys can't decrypt the leg as its receiver.
    /// * Throws `AssetMismatch` if the leg's asset isn't `check.assetId`.
    /// * Throws `AmountMismatch` if `check.amount` is given and isn't the leg's amount.
    /// * Throws `ProofFailed` if proof generation fails.
    ///
    /// # Example
    /// ```javascript
    /// // Before building: is this the settlement's last pending affirmation? (A snapshot.)
    /// const pending = await api.query.confidentialAssets.settlementPendingAffirmations(
    ///   settlementRef
    /// );
    /// const status = await api.query.confidentialAssets.legAffirmationStatus(
    ///   settlementRef, 0, 'Receiver'
    /// );
    /// if (pending.toNumber() !== 1 || status.isNone || !status.unwrap().isPending) {
    ///   // The settlement isn't pending, other parties have yet to affirm (affirm with
    ///   // `receiverAffirmationProof()` instead), or this account has already affirmed the leg.
    ///   throw new Error(
    ///     "An instant affirmation would be refused: not the settlement's last pending " +
    ///     'affirmation for this receiver'
    ///   );
    /// }
    ///
    /// const proof = receiverAccountState.instantReceiverAffirmationProof(
    ///   receiverKeys,
    ///   path,
    ///   { settlementRef, legId: 0 },
    ///   encryptedLeg,
    ///   { assetId }, // no amount: take the leg's
    /// );
    ///
    /// try {
    ///   const results = await receiver.instantReceiverAffirmation(proof);
    ///   receiverAccountState.commitPendingState(results.leafIndex());
    /// } catch (err) {
    ///   // Refused by the chain (`TransactionRefused`, `err.dispatchError` such as
    ///   // `'ConfidentialAssets.NotLastPendingAffirmation'`): nothing changed on chain, so
    ///   // drop the pending state. A `Chain` error is an unknown outcome (the transaction may
    ///   // have landed): keep it, look up `proof.nullifier()` and resync with
    ///   // `applyObservedTransition` if it landed, or call `discardPendingState()` once you
    ///   // know it didn't.
    ///   if (err.code === 'TransactionRefused') {
    ///     receiverAccountState.discardPendingState();
    ///   }
    ///   throw err;
    /// }
    /// ```
    #[wasm_bindgen(js_name = instantReceiverAffirmationProof)]
    pub fn instant_receiver_affirmation_proof(
        &mut self,
        keys: &AccountKeys,
        path: &AccountLeafPathAndRoot,
        #[wasm_bindgen(js_name = legRef, unchecked_param_type = "LegRefLike")] leg_ref: JsValue,
        #[wasm_bindgen(js_name = legEnc)] leg_enc: &SettlementLegEncrypted,
        #[wasm_bindgen(unchecked_param_type = "LegCheck")] check: JsValue,
        submitter: Option<BytesLike>,
    ) -> Result<InstantReceiverAffirmationProof, JsValue> {
        let leg_ref = parse_leg_ref(&leg_ref)?;
        let check = parse_leg_check(&check)?;
        let ctx = submitter_context(submitter.as_deref())?;
        let inner = self.instant_receiver_affirmation(
            &keys.inner,
            &path.path,
            &leg_ref,
            &leg_enc.inner,
            check,
            &ctx,
        )?;
        Ok(InstantReceiverAffirmationProof { inner })
    }
}

/// A batched collection of account asset registration proofs for multiple accounts.
///
/// This allows registering multiple accounts for an asset in a single transaction,
/// which is more efficient than registering each account individually.
///
/// # Example
/// ```javascript
/// // Typically created from individual registration proofs
/// const batchedProof = registration.batchedProof();
/// const bytes = batchedProof.toBytes();
/// ```
#[wasm_bindgen]
pub struct BatchedAccountAssetRegistrationProof {
    pub(crate) proofs: Vec<NativeAccountAssetRegistrationProof>,
}

wasm_codec!(BatchedAccountAssetRegistrationProof, proofs: Vec<NativeAccountAssetRegistrationProof>, "batched registration proof");

/// A zero-knowledge proof that registers an account for a specific confidential asset.
///
/// This proof demonstrates that the account holder has the authority to participate
/// in transactions for the specified asset without revealing their identity or other
/// sensitive information. The proof must be submitted via `PolymeshSigner.registerAccountAsset()`.
///
/// # Example
/// ```javascript
/// // Generated from AccountKeys
/// const registration = accountKeys.accountAssetRegistration(assetId, did);
/// const proof = registration.proof();
///
/// // Submit to blockchain
/// const results = await signer.registerAccountAsset(proof);
/// ```
#[wasm_bindgen]
pub struct AccountAssetRegistrationProof {
    pub(crate) inner: NativeAccountAssetRegistrationProof,
}

wasm_codec!(AccountAssetRegistrationProof, inner: NativeAccountAssetRegistrationProof, "registration proof");

/// Contains both the registration proof and the resulting account asset state when
/// registering an account for a specific confidential asset.
///
/// This is returned by `AccountKeys.accountAssetRegistration()` and provides everything
/// needed to register the account on-chain and track the resulting state locally.
///
/// # Example
/// ```javascript
/// const registration = accountKeys.accountAssetRegistration(assetId, did);
///
/// // Get the proof to submit on-chain
/// const proof = registration.proof();
/// const results = await signer.registerAccountAsset(proof);
///
/// // Get the state to track locally
/// const accountState = registration.accountAssetState();
/// accountState.setLeafIndex(results.leafIndex());
/// ```
#[wasm_bindgen]
pub struct AccountAssetRegistration {
    pub(crate) proof: NativeAccountAssetRegistrationProof,
    pub(crate) state: AccountAssetState,
}

#[wasm_bindgen]
impl AccountAssetRegistration {
    /// Gets the registration proof that can be submitted to the blockchain.
    ///
    /// # Returns
    /// An `AccountAssetRegistrationProof` object.
    ///
    /// # Example
    /// ```javascript
    /// const proof = registration.proof();
    /// const results = await signer.registerAccountAsset(proof);
    /// ```
    #[wasm_bindgen(js_name = proof)]
    pub fn proof(&self) -> AccountAssetRegistrationProof {
        AccountAssetRegistrationProof {
            inner: self.proof.clone(),
        }
    }

    /// Gets the registration proof as a batched proof (containing a single proof).
    ///
    /// This is useful if you want to combine multiple registration proofs into a single
    /// batched transaction later.
    ///
    /// # Returns
    /// A `BatchedAccountAssetRegistrationProof` containing this single proof.
    ///
    /// # Example
    /// ```javascript
    /// const batchedProof = registration.batchedProof();
    /// ```
    #[wasm_bindgen(js_name = batchedProof)]
    pub fn batched_proof(&self) -> BatchedAccountAssetRegistrationProof {
        BatchedAccountAssetRegistrationProof {
            proofs: vec![self.proof.clone()],
        }
    }

    /// Gets the resulting account asset state that should be tracked locally.
    ///
    /// After submitting the registration proof on-chain, record the leaf index from the
    /// transaction results with `setLeafIndex()`. A registration has no pending state to commit.
    ///
    /// # Returns
    /// An `AccountAssetState` object that can be used to track the account's
    /// confidential balance and generate future proofs.
    ///
    /// # Example
    /// ```javascript
    /// const accountState = registration.accountAssetState();
    ///
    /// // After submitting the proof
    /// const results = await signer.registerAccountAsset(registration.proof());
    /// accountState.setLeafIndex(results.leafIndex());
    ///
    /// // Now you can use the state for future operations
    /// console.log('Balance:', accountState.balance());
    /// ```
    #[wasm_bindgen(js_name = accountAssetState)]
    pub fn account_asset_state(&self) -> AccountAssetState {
        self.state.clone()
    }
}

/// A zero-knowledge proof that allows minting new confidential assets.
///
/// This proof demonstrates that the account holder has the authority to mint assets
/// without revealing the amount being minted or the account details. Only authorized
/// issuers can generate valid minting proofs for their assets.
///
/// # Example
/// ```javascript
/// const mintingProof = accountState.assetMintingProof(keys, path, 1000000n);
/// const results = await issuer.mintAsset(mintingProof);
/// accountState.commitPendingState(results.leafIndex());
/// ```
#[wasm_bindgen]
pub struct AssetMintingProof {
    pub(crate) inner: NativeAssetMintingProof,
}

wasm_codec!(AssetMintingProof, inner: NativeAssetMintingProof, "minting proof");
proof_accessors!(AssetMintingProof, inner);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::codec::hex_encode;
    use crate::error::ErrorCode;
    use crate::test_support::{fixed_keys, mint, settle, setup, TestLedger, DID};
    use polymesh_dart::AccountStateUpdate;

    /// DART's canonical hex for a commitment or nullifier: `0x` + its SCALE encoding.
    fn dart_hex(value: &impl Encode) -> String {
        hex_encode(&value.encode())
    }

    #[test]
    fn commitment_matches_registration_leaf() {
        let mut ledger = TestLedger::new();
        let asset = ledger.create_asset(&[], &[]);
        let keys = fixed_keys("issuer");
        let (proof, native) = NativeAccountAssetRegistrationProof::<()>::new(
            &mut rand::rngs::OsRng,
            &keys,
            asset.asset_id,
            0,
            &DID,
            polymesh_dart::curve_tree::get_account_curve_tree_parameters(),
            None,
        )
        .expect("registration proof");
        let state = AccountAssetState::new(native);
        ledger.insert_account_leaf(&proof.account_state_commitment);

        let commitment = state.commitment_hex().expect("commitment");
        assert_eq!(commitment, dart_hex(&proof.account_state_commitment));
        // 32 bytes (a compressed point), lowercase, `0x`-prefixed.
        assert_eq!(commitment.len(), 2 + 64);
        assert!(commitment.starts_with("0x"));
        assert_eq!(commitment, commitment.to_lowercase());
        assert_eq!(state.pending_commitment_hex().expect("no pending"), None);
    }

    #[test]
    fn pending_commitment_is_next_leaf() {
        let (mut ledger, _asset, mut holder, _) = setup("issuer", "investor");
        let minting = mint(&ledger, &mut holder, 1000);
        let next = dart_hex(&minting.account_state_commitment());

        let mut state = AccountAssetState::new(holder.state.clone());
        assert_eq!(
            state.pending_commitment_hex().expect("pending"),
            Some(next.clone())
        );
        assert_ne!(state.commitment_hex().expect("commitment"), next);

        state
            .commit_pending_state(9)
            .expect("commit the minted state");
        assert_eq!(state.commitment_hex().expect("commitment"), next);
        assert_eq!(state.pending_commitment_hex().expect("no pending"), None);

        // It is the leaf the chain inserts: a proof against that leaf verifies.
        holder.commit(&mut ledger, &minting);
        let next_minting = mint(&ledger, &mut holder, 1);
        ledger
            .verify_minting(&next_minting, &DID)
            .expect("a proof from the committed leaf verifies");
    }

    #[test]
    fn nullifier_changes_after_commit() {
        let (mut ledger, _asset, mut holder, _) = setup("issuer", "investor");
        let before = AccountAssetState::new(holder.state.clone())
            .nullifier_hex()
            .expect("nullifier");
        let minting = mint(&ledger, &mut holder, 1000);
        // The proof spends the current state, so it reveals the state's nullifier.
        assert_eq!(before, dart_hex(&minting.nullifier()));
        assert_eq!(before.len(), 2 + 64);
        assert_eq!(before, before.to_lowercase());

        holder.commit(&mut ledger, &minting);
        let after = AccountAssetState::new(holder.state.clone())
            .nullifier_hex()
            .expect("nullifier");
        assert_ne!(after, before);
        let next = mint(&ledger, &mut holder, 1);
        assert_eq!(after, dart_hex(&next.nullifier()));
    }

    #[test]
    fn counter_counts_pending_affirmations() {
        let (mut ledger, asset, mut issuer, investor) = setup("issuer", "investor");
        let minting = mint(&ledger, &mut issuer, 1000);
        issuer.commit(&mut ledger, &minting);
        let state = AccountAssetState::new(issuer.state.clone());
        assert_eq!(state.counter_value().expect("counter"), 0);

        let (leg_ref, leg_enc) = settle(&ledger, &issuer, &investor, &asset, 400);
        let path = ledger.account_path(issuer.leaf_index);
        let proof = NativeSenderAffirmationProof::<()>::new(
            &mut rand::rngs::OsRng,
            &issuer.keys,
            &leg_ref,
            400,
            &leg_enc,
            &mut issuer.state,
            &path,
        )
        .expect("sender affirmation proof");
        issuer.commit(&mut ledger, &proof);
        let state = AccountAssetState::new(issuer.state.clone());
        assert_eq!(state.counter_value().expect("counter"), 1);
    }

    #[test]
    fn receiver_revert_verifies_and_decrements_counter() {
        let (mut ledger, asset, issuer, mut investor) = setup("issuer", "investor");
        let (leg_ref, leg_enc) = settle(&ledger, &issuer, &investor, &asset, 400);

        // Receive: the receiver affirms the leg.
        let path = ledger.account_path(investor.leaf_index);
        let proof = NativeReceiverAffirmationProof::<()>::new(
            &mut rand::rngs::OsRng,
            &investor.keys,
            &leg_ref,
            &leg_enc,
            400,
            &mut investor.state,
            &path,
        )
        .expect("receiver affirmation proof");
        investor.commit(&mut ledger, &proof);
        let mut state = AccountAssetState::new(investor.state.clone());
        assert_eq!(state.counter_value().expect("counter"), 1);

        // Revert it.
        let path = ledger.account_path(investor.leaf_index);
        let revert = state
            .receiver_revert_affirmation(
                &investor.keys,
                &path,
                &leg_ref,
                &leg_enc,
                LegCheck {
                    asset_id: asset.asset_id,
                    amount: Some(400),
                },
            )
            .expect("receiver revert proof");
        ledger
            .verify_receiver_revert(&revert, &leg_enc)
            .expect("receiver revert verifies");
        let leaf_index = ledger.insert_account_leaf(&revert.account_state_commitment());
        state
            .commit_pending_state(leaf_index)
            .expect("commit the reverted state");

        assert_eq!(state.counter_value().expect("counter"), 0);
        assert_eq!(state.inner.current_state.balance, 0);
        assert_eq!(state.leaf_index(), Some(leaf_index));
    }

    /// An instant affirmation moves the balance at once, with no claim or counter update after
    /// it: the sender's balance goes down and the receiver's up, and neither counter changes.
    #[test]
    fn instant_send_receive_verify_and_balances() {
        // Proof-level only: both sides of one leg go instant, which the chain refuses (only the
        // last pending affirmation can be instant); each proof still verifies on its own.
        let (mut ledger, asset, mut issuer, investor) = setup("issuer", "investor");
        let minting = mint(&ledger, &mut issuer, 1000);
        issuer.commit(&mut ledger, &minting);
        let (leg_ref, leg_enc) = settle(&ledger, &issuer, &investor, &asset, 400);

        let mut sender = AccountAssetState::new(issuer.state.clone());
        let path = ledger.account_path(issuer.leaf_index);
        let send = sender
            .instant_sender_affirmation(
                &issuer.keys,
                &path,
                &leg_ref,
                &leg_enc,
                LegCheck {
                    asset_id: asset.asset_id,
                    amount: Some(400),
                },
                &[],
            )
            .expect("instant sender affirmation proof");
        ledger
            .verify_instant_sender_affirmation(&send, &leg_enc)
            .expect("instant sender affirmation verifies");
        let leaf_index = ledger.insert_account_leaf(&send.account_state_commitment());
        sender
            .commit_pending_state(leaf_index)
            .expect("commit the sent state");
        assert_eq!(sender.inner.current_state.balance, 600);
        assert_eq!(sender.counter_value().expect("counter"), 0);

        let mut receiver = AccountAssetState::new(investor.state.clone());
        let path = ledger.account_path(investor.leaf_index);
        let receive = receiver
            .instant_receiver_affirmation(
                &investor.keys,
                &path,
                &leg_ref,
                &leg_enc,
                LegCheck {
                    asset_id: asset.asset_id,
                    amount: None,
                },
                &[],
            )
            .expect("instant receiver affirmation proof");
        ledger
            .verify_instant_receiver_affirmation(&receive, &leg_enc)
            .expect("instant receiver affirmation verifies");
        let leaf_index = ledger.insert_account_leaf(&receive.account_state_commitment());
        receiver
            .commit_pending_state(leaf_index)
            .expect("commit the received state");
        assert_eq!(receiver.inner.current_state.balance, 400);
        assert_eq!(receiver.counter_value().expect("counter"), 0);
    }

    #[test]
    fn prepare_leg_wrong_amount_rejected() {
        let (ledger, asset, issuer, investor) = setup("issuer", "investor");
        let (_, leg_enc) = settle(&ledger, &issuer, &investor, &asset, 400);
        let prepare = |amount| {
            let check = LegCheck {
                asset_id: asset.asset_id,
                amount,
            };
            prepare_leg(&investor.keys, &leg_enc, check, &RECEIVER_AFFIRMATION)
        };

        let err = prepare(Some(399)).expect_err("the amount does not match");
        assert_eq!(err.code, ErrorCode::AmountMismatch);
        assert_eq!(err.message, "Settlement leg amount does not match");

        assert_eq!(prepare(Some(400)).expect("matches").amount, 400);
        assert_eq!(prepare(None).expect("no amount to check").amount, 400);
    }

    /// `prepare_leg` raises its failures in order: decryption, then the asset ID, then the
    /// amount. The amount comes already parsed: a bad one was rejected at the boundary.
    #[test]
    fn prepare_leg_checks_in_order() {
        let (ledger, asset, issuer, investor) = setup("issuer", "investor");
        let (_, leg_enc) = settle(&ledger, &issuer, &investor, &asset, 400);
        let wrong = LegCheck {
            asset_id: asset.asset_id + 1,
            amount: Some(399),
        };

        // The issuer is not the receiver: decryption fails before any other check.
        let err = prepare_leg(&issuer.keys, &leg_enc, wrong, &RECEIVER_AFFIRMATION)
            .expect_err("not the receiver");
        assert_eq!(err.code, ErrorCode::DecryptFailed);
        assert!(
            err.message
                .starts_with("Failed to decrypt settlement leg: "),
            "{}",
            err.message
        );

        let err = prepare_leg(&investor.keys, &leg_enc, wrong, &RECEIVER_AFFIRMATION)
            .expect_err("another asset");
        assert_eq!(err.code, ErrorCode::AssetMismatch);
        assert_eq!(err.message, "Settlement leg asset id does not match");

        // The sender affirmations word the mismatches their own way.
        let err = prepare_leg(&issuer.keys, &leg_enc, wrong, &SENDER_AFFIRMATION)
            .expect_err("another asset");
        assert_eq!(err.code, ErrorCode::AssetMismatch);
        assert_eq!(err.message, "Settlement leg asset ID does not match");
        let wrong_amount = LegCheck {
            asset_id: asset.asset_id,
            amount: Some(399),
        };
        let err = prepare_leg(&issuer.keys, &leg_enc, wrong_amount, &SENDER_AFFIRMATION)
            .expect_err("another amount");
        assert_eq!(err.code, ErrorCode::AmountMismatch);
        assert_eq!(
            err.message,
            "Settlement leg amount does not match provided amount"
        );

        // The sender decrypts it in the sender role.
        let check = LegCheck {
            asset_id: asset.asset_id,
            amount: None,
        };
        let leg = prepare_leg(&issuer.keys, &leg_enc, check, &SENDER_COUNTER_UPDATE)
            .expect("the sender's leg");
        assert_eq!(leg.amount, 400);
    }

    /// Every leg proof kind decrypts in its party's role, with its mismatch wording and its name
    /// in the `ProofFailed` message.
    #[test]
    fn leg_proof_kinds() {
        let kinds = [
            (
                &SENDER_AFFIRMATION,
                LegRole::sender(),
                "sender affirmation proof",
            ),
            (
                &SENDER_COUNTER_UPDATE,
                LegRole::sender(),
                "sender counter update proof",
            ),
            (&SENDER_REVERT, LegRole::sender(), "sender revert proof"),
            (
                &RECEIVER_AFFIRMATION,
                LegRole::receiver(),
                "receiver affirmation proof",
            ),
            (&RECEIVER_CLAIM, LegRole::receiver(), "receiver claim proof"),
            (
                &RECEIVER_REVERT,
                LegRole::receiver(),
                "receiver revert proof",
            ),
            (
                &INSTANT_SENDER_AFFIRMATION,
                LegRole::sender(),
                "instant sender affirmation proof",
            ),
            (
                &INSTANT_RECEIVER_AFFIRMATION,
                LegRole::receiver(),
                "instant receiver affirmation proof",
            ),
        ];
        for (kind, role, proof) in kinds {
            assert_eq!((kind.role)(), role, "{proof}");
            assert_eq!(kind.proof, proof);
            let sender_affirmation = proof.ends_with("sender affirmation proof");
            assert_eq!(
                kind.mismatch.asset,
                if sender_affirmation {
                    SENDER_AFFIRM_MISMATCH.asset
                } else {
                    LEG_MISMATCH.asset
                },
                "{proof}"
            );
        }
    }

    /// The five leg proofs that were reachable only through the bindings build natively too: a
    /// whole transfer (both affirmations, the claim and the counter update), then a sender's
    /// revert of a second leg, each proof verifying against the ledger.
    #[test]
    fn native_leg_proofs_verify() {
        let (mut ledger, asset, mut issuer, investor) = setup("issuer", "investor");
        let minting = mint(&ledger, &mut issuer, 1000);
        issuer.commit(&mut ledger, &minting);
        let (leg_ref, leg_enc) = settle(&ledger, &issuer, &investor, &asset, 400);
        let check = LegCheck {
            asset_id: asset.asset_id,
            amount: Some(400),
        };
        let mut sender = AccountAssetState::new(issuer.state.clone());
        sender.set_leaf_index(issuer.leaf_index);
        let mut receiver = AccountAssetState::new(investor.state.clone());
        receiver.set_leaf_index(investor.leaf_index);

        // Commits `state`'s pending state at a new leaf for `commitment`.
        let commit = |ledger: &mut TestLedger,
                      state: &mut AccountAssetState,
                      commitment: AccountStateCommitment| {
            let leaf_index = ledger.insert_account_leaf(&commitment);
            state.commit_pending_state(leaf_index).expect("commit");
        };
        let path = |ledger: &TestLedger, state: &AccountAssetState| {
            ledger.account_path(state.leaf_index().expect("a leaf"))
        };

        let p = path(&ledger, &sender);
        let proof = sender
            .sender_affirmation(&issuer.keys, &p, &leg_ref, &leg_enc, check)
            .expect("sender affirmation proof");
        ledger
            .verify_sender_affirmation(&proof, &leg_enc)
            .expect("sender affirmation verifies");
        commit(&mut ledger, &mut sender, proof.account_state_commitment());

        let p = path(&ledger, &receiver);
        let proof = receiver
            .receiver_affirmation(&investor.keys, &p, &leg_ref, &leg_enc, check)
            .expect("receiver affirmation proof");
        ledger
            .verify_receiver_affirmation(&proof, &leg_enc)
            .expect("receiver affirmation verifies");
        commit(&mut ledger, &mut receiver, proof.account_state_commitment());

        let p = path(&ledger, &receiver);
        let proof = receiver
            .receiver_claim(&investor.keys, &p, &leg_ref, &leg_enc, check)
            .expect("receiver claim proof");
        ledger
            .verify_claim(&proof, &leg_enc)
            .expect("receiver claim verifies");
        commit(&mut ledger, &mut receiver, proof.account_state_commitment());
        assert_eq!(receiver.inner.current_state.balance, 400);
        assert_eq!(receiver.counter_value().expect("counter"), 0);

        let p = path(&ledger, &sender);
        let proof = sender
            .sender_counter_update(&issuer.keys, &p, &leg_ref, &leg_enc, check)
            .expect("sender counter update proof");
        ledger
            .verify_counter_update(&proof, &leg_enc)
            .expect("sender counter update verifies");
        commit(&mut ledger, &mut sender, proof.account_state_commitment());
        assert_eq!(sender.inner.current_state.balance, 600);
        assert_eq!(sender.counter_value().expect("counter"), 0);

        // A second leg, affirmed then reverted: the amount comes back.
        let (leg_ref, leg_enc) = settle(&ledger, &issuer, &investor, &asset, 100);
        let check = LegCheck {
            asset_id: asset.asset_id,
            amount: None,
        };
        let p = path(&ledger, &sender);
        let proof = sender
            .sender_affirmation(&issuer.keys, &p, &leg_ref, &leg_enc, check)
            .expect("sender affirmation proof");
        commit(&mut ledger, &mut sender, proof.account_state_commitment());
        let p = path(&ledger, &sender);
        let proof = sender
            .sender_revert_affirmation(&issuer.keys, &p, &leg_ref, &leg_enc, check)
            .expect("sender revert proof");
        ledger
            .verify_sender_revert(&proof, &leg_enc)
            .expect("sender revert verifies");
        commit(&mut ledger, &mut sender, proof.account_state_commitment());
        assert_eq!(sender.inner.current_state.balance, 600);
        assert_eq!(sender.counter_value().expect("counter"), 0);
    }

    /// A proof DART refuses to build is `ProofFailed`, worded with the proof kind's name, and
    /// leaves no pending state.
    #[test]
    fn leg_proof_failure_is_proof_failed() {
        let (ledger, asset, issuer, investor) = setup("issuer", "investor");
        // The issuer has minted nothing, so it can't send the leg.
        let (leg_ref, leg_enc) = settle(&ledger, &issuer, &investor, &asset, 400);
        let mut state = AccountAssetState::new(issuer.state.clone());
        let path = ledger.account_path(issuer.leaf_index);
        let check = LegCheck {
            asset_id: asset.asset_id,
            amount: None,
        };
        let err = state
            .sender_affirmation(&issuer.keys, &path, &leg_ref, &leg_enc, check)
            .expect_err("nothing to send");
        assert_eq!(err.code, ErrorCode::ProofFailed);
        assert!(
            err.message
                .starts_with("Failed to generate sender affirmation proof: "),
            "{}",
            err.message
        );
        assert!(state.inner.pending_state.is_none());
    }

    #[test]
    fn counter_overflow_is_internal() {
        let (_ledger, _asset, holder, _) = setup("issuer", "investor");
        let mut state = AccountAssetState::new(holder.state);
        state.inner.current_state.counter = u64::from(u32::MAX);
        assert_eq!(state.counter_value().expect("fits"), u32::MAX);
        state.inner.current_state.counter = u64::from(u32::MAX) + 1;
        let err = state.counter_value().expect_err("wider than a u32");
        assert_eq!(err.code, ErrorCode::Internal);
    }

    #[test]
    fn json_has_only_public_fields() {
        let (ledger, _asset, mut holder, _) = setup("issuer", "investor");
        let state = AccountAssetState::new(holder.state.clone());
        let json: serde_json::Value =
            serde_json::from_str(&state.json().expect("json")).expect("valid JSON");
        assert_eq!(
            json,
            serde_json::json!({
                "assetId": 0,
                "balance": "0",
                "counter": 0,
                "leafIndex": null,
                "commitment": state.commitment_hex().expect("commitment"),
                "nullifier": state.nullifier_hex().expect("nullifier"),
                "hasPendingState": false,
            })
        );

        mint(&ledger, &mut holder, 1000);
        let mut state = AccountAssetState::new(holder.state.clone());
        let pending = state.json().expect("json");
        assert!(
            pending.ends_with(r#","hasPendingState":true}"#),
            "{pending}"
        );
        state.commit_pending_state(u64::MAX).expect("commit");
        let text = state.json().expect("json");
        // The fields are in the documented order, and the u64s are decimal strings.
        let head = r#"{"assetId":0,"balance":"1000","counter":0,"leafIndex":"18446744073709551615","commitment":"0x"#;
        assert!(text.starts_with(head), "{text}");
        assert!(text.ends_with(r#","hasPendingState":false}"#), "{text}");
        for secret in ["rho", "randomness", "current_rho", "identity", "keys"] {
            assert!(!text.contains(secret), "{secret} in {text}");
        }
    }

    #[test]
    fn debug_redacts_state_secrets() {
        let (_ledger, _asset, holder, _) = setup("issuer", "investor");
        let state = AccountAssetState::new(holder.state.clone());
        let debug = format!("{:?}", state);
        let current = &holder.state.current_state;
        for secret in [
            format!("{:?}", current.rho),
            format!("{:?}", current.current_rho),
            format!("{:?}", current.randomness),
            format!("{:?}", current.current_randomness),
        ] {
            assert!(!debug.contains(&secret), "{secret} in {debug}");
        }
        assert!(debug.contains("<redacted>"), "{debug}");
    }

    #[test]
    fn commit_without_pending_throws_and_keeps_leaf() {
        let (_ledger, _asset, holder, _) = setup("issuer", "investor");
        let mut state = AccountAssetState::new(holder.state);
        assert!(!state.has_pending_state());

        let err = state
            .commit_pending_state(5)
            .expect_err("no pending state to commit");
        assert_eq!(err.code, ErrorCode::NoPendingState);
        assert_eq!(state.leaf_index(), None);
    }

    #[test]
    fn commit_then_commit_again_throws() {
        let (ledger, _asset, mut holder, _) = setup("issuer", "investor");
        mint(&ledger, &mut holder, 1000);
        let mut state = AccountAssetState::new(holder.state.clone());
        assert!(state.has_pending_state());

        state
            .commit_pending_state(7)
            .expect("commit the minted state");
        assert_eq!(state.leaf_index(), Some(7));
        assert_eq!(state.inner.current_state.balance, 1000);
        assert!(!state.has_pending_state());

        let err = state
            .commit_pending_state(8)
            .expect_err("the pending state was already committed");
        assert_eq!(err.code, ErrorCode::NoPendingState);
        assert_eq!(state.leaf_index(), Some(7));
        assert_eq!(state.inner.current_state.balance, 1000);
    }

    #[test]
    fn discard_returns_whether_pending_existed() {
        let (ledger, _asset, mut holder, _) = setup("issuer", "investor");
        mint(&ledger, &mut holder, 1000);
        let mut state = AccountAssetState::new(holder.state.clone());
        state.set_leaf_index(3);

        assert!(state.discard(), "a pending state was dropped");
        assert!(!state.has_pending_state());
        assert!(!state.discard(), "nothing left to drop");
        assert_eq!(state.inner.current_state.balance, 0);
        assert_eq!(state.leaf_index(), Some(3));
    }

    #[test]
    fn max_leaf_index_is_an_ordinary_index() {
        let (ledger, _asset, mut holder, _) = setup("issuer", "investor");
        mint(&ledger, &mut holder, 1000);
        let mut state = AccountAssetState::new(holder.state.clone());

        state
            .commit_pending_state(u64::MAX)
            .expect("u64::MAX is just a large index");
        assert_eq!(state.leaf_index(), Some(u64::MAX));
        assert_eq!(state.inner.current_state.balance, 1000);
    }

    #[test]
    fn state_roundtrip_with_pending() {
        let (ledger, _asset, mut holder, _) = setup("issuer", "investor");
        mint(&ledger, &mut holder, 1000);
        let mut state = AccountAssetState::new(holder.state.clone());
        state.set_leaf_index(2);
        let pending = state.pending_commitment_hex().expect("pending");
        assert!(pending.is_some());

        let mut restored = AccountAssetState::from_bytes(&state.to_bytes()).expect("round-trips");
        assert!(restored.has_pending_state());
        assert_eq!(restored.pending_commitment_hex().expect("pending"), pending);
        assert_eq!(restored.leaf_index(), Some(2));
        assert_eq!(restored.inner.current_state.balance, 0);

        restored
            .commit_pending_state(9)
            .expect("commit the restored pending state");
        assert!(!restored.has_pending_state());
        assert_eq!(restored.inner.current_state.balance, 1000);
        assert_eq!(restored.leaf_index(), Some(9));
        assert_eq!(
            restored.commitment_hex().expect("commitment"),
            pending.unwrap()
        );
    }

    #[test]
    fn set_leaf_index_keeps_the_pending_state() {
        let (ledger, _asset, mut holder, _) = setup("issuer", "investor");
        mint(&ledger, &mut holder, 1000);
        let mut state = AccountAssetState::new(holder.state.clone());

        state.set_leaf_index(4);
        assert_eq!(state.leaf_index(), Some(4));
        assert!(state.has_pending_state());
        assert_eq!(state.inner.current_state.balance, 0);
    }
}
