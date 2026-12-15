use crate::{WasmError, WasmResult};
use codec::Encode;
use polymesh_dart::{
    AccountAssetRegistrationProof as NativeAccountAssetRegistrationProof,
    AccountAssetState as NativeAccountAssetState, AccountKeys as NativeAccountKeys,
    AccountState as NativeAccountState, AccountStateCommitment, AccountStateNullifier,
    AccountStateUpdateAction as NativeAccountStateUpdateAction,
    AssetMintingProof as NativeAssetMintingProof, Balance, DecryptedLeg as NativeDecryptedLeg,
    InstantReceiverAffirmationProof as NativeInstantReceiverAffirmationProof,
    InstantSenderAffirmationProof as NativeInstantSenderAffirmationProof, Leg as NativeLeg,
    LegEncrypted as NativeLegEncrypted, LegRef, LegRoleKind,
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
    balance_to_js, list_elements, name_field, parse_balance, parse_bytes, parse_did,
    parse_leg_check, parse_leg_ref, parse_proof_context, parse_string, parse_u64,
};
use crate::core::codec::hex_encode;
use crate::core::decrypt::decrypt_as_role;
use crate::core::state_format::{decode_state, encode_state, ACCOUNT_ASSET_STATE};
use crate::recovery::{commitment_from_hex, Role};
use crate::{
    AccountKeys, AccountLeafPathAndRoot, BalanceLike, DidLike, InstantReceiverAffirmationProof,
    InstantSenderAffirmationProof, NativeAccountLeafPathAndRoot, ReceiverAffirmationProof,
    ReceiverClaimProof, ReceiverRevertAffirmationProof, SenderAffirmationProof,
    SenderCounterUpdateProof, SenderRevertAffirmationProof, SettlementLegEncrypted,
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
/// accountState.commitPendingState(minted.leafIndex(), minted.commitment());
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
        decode_state(&ACCOUNT_ASSET_STATE, bytes)
            .map(|(inner, leaf_index)| AccountAssetState { inner, leaf_index })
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
    /// `commitPendingState` does, if the pending state's commitment is `commitment`. Fails,
    /// changing nothing, with `NoPendingState` if there is no pending state, and with
    /// `CommitmentMismatch` if its commitment isn't `commitment`. For Rust callers.
    pub fn commit_pending_state(
        &mut self,
        leaf_index: u64,
        commitment: &AccountStateCommitment,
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
                commitment_hex_of(&pending_commitment),
                commitment_hex_of(commitment)
            )));
        }
        self.inner
            .commit_pending_state()
            .map_err(|e| WasmError::internal(format!("Failed to commit pending state: {}", e)))?;
        self.leaf_index = Some(leaf_index);
        Ok(())
    }

    /// Calls `build` with this state, which builds a proof named `proof`, and maps its failure to
    /// `ProofFailed` `Failed to generate {proof}: …`. DART's proof constructors restore the
    /// pending state they set if they fail, so a failed build leaves it as it was.
    fn build_proof<P>(
        &mut self,
        proof: &str,
        build: impl FnOnce(&mut NativeAccountAssetState) -> Result<P, polymesh_dart::Error>,
    ) -> WasmResult<P> {
        build(&mut self.inner)
            .map_err(|e| WasmError::proof_failed(format!("Failed to generate {}: {}", proof, e)))
    }

    /// The shared core of the leg proof builders: decrypts `leg_enc` with `keys` in `kind`'s role,
    /// checks it against `check` (see [`prepare_leg`]), then builds the proof with `build`, given
    /// this state and the leg's amount, as [`Self::build_proof`] does.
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
        self.build_proof(kind.proof, |state| build(state, leg.amount))
    }

    /// Builds a sender affirmation proof for the leg `leg_ref`, encrypted as `leg_enc`, as
    /// JavaScript's `senderAffirmationProof` does once its arguments are parsed. `ctx` is the
    /// proof context, from [`crate::core::proof_context::ProofContext`].
    pub(crate) fn sender_affirmation(
        &mut self,
        keys: &NativeAccountKeys,
        path: &NativeAccountLeafPathAndRoot,
        leg_ref: &LegRef,
        leg_enc: &NativeLegEncrypted,
        check: LegCheck,
        ctx: &[u8],
    ) -> WasmResult<NativeSenderAffirmationProof> {
        self.leg_proof(
            keys,
            leg_enc,
            check,
            &SENDER_AFFIRMATION,
            |state, amount| {
                NativeSenderAffirmationProof::new_with_context(
                    &mut OsRng, keys, leg_ref, ctx, amount, leg_enc, state, path,
                )
            },
        )
    }

    /// Builds a sender counter update proof, as JavaScript's `senderCounterUpdateProof` does once
    /// its arguments are parsed. `ctx` is the proof context, from
    /// [`crate::core::proof_context::ProofContext`].
    pub(crate) fn sender_counter_update(
        &mut self,
        keys: &NativeAccountKeys,
        path: &NativeAccountLeafPathAndRoot,
        leg_ref: &LegRef,
        leg_enc: &NativeLegEncrypted,
        check: LegCheck,
        ctx: &[u8],
    ) -> WasmResult<NativeSenderCounterUpdateProof> {
        self.leg_proof(
            keys,
            leg_enc,
            check,
            &SENDER_COUNTER_UPDATE,
            |state, amount| {
                NativeSenderCounterUpdateProof::new_with_context(
                    &mut OsRng, keys, leg_ref, ctx, leg_enc, amount, state, path,
                )
            },
        )
    }

    /// Builds a sender revert proof, as JavaScript's `senderRevertAffirmationProof` does once its
    /// arguments are parsed. `ctx` is the proof context, from
    /// [`crate::core::proof_context::ProofContext`].
    pub(crate) fn sender_revert_affirmation(
        &mut self,
        keys: &NativeAccountKeys,
        path: &NativeAccountLeafPathAndRoot,
        leg_ref: &LegRef,
        leg_enc: &NativeLegEncrypted,
        check: LegCheck,
        ctx: &[u8],
    ) -> WasmResult<NativeSenderRevertAffirmationProof> {
        self.leg_proof(keys, leg_enc, check, &SENDER_REVERT, |state, amount| {
            NativeSenderRevertAffirmationProof::new_with_context(
                &mut OsRng, keys, leg_ref, ctx, amount, leg_enc, state, path,
            )
        })
    }

    /// Builds a receiver affirmation proof, as JavaScript's `receiverAffirmationProof` does once
    /// its arguments are parsed. `ctx` is the proof context, from
    /// [`crate::core::proof_context::ProofContext`].
    pub(crate) fn receiver_affirmation(
        &mut self,
        keys: &NativeAccountKeys,
        path: &NativeAccountLeafPathAndRoot,
        leg_ref: &LegRef,
        leg_enc: &NativeLegEncrypted,
        check: LegCheck,
        ctx: &[u8],
    ) -> WasmResult<NativeReceiverAffirmationProof> {
        self.leg_proof(
            keys,
            leg_enc,
            check,
            &RECEIVER_AFFIRMATION,
            |state, amount| {
                NativeReceiverAffirmationProof::new_with_context(
                    &mut OsRng, keys, leg_ref, ctx, leg_enc, amount, state, path,
                )
            },
        )
    }

    /// Builds a receiver claim proof, as JavaScript's `receiverClaimProof` does once its
    /// arguments are parsed. `ctx` is the proof context, from
    /// [`crate::core::proof_context::ProofContext`].
    pub(crate) fn receiver_claim(
        &mut self,
        keys: &NativeAccountKeys,
        path: &NativeAccountLeafPathAndRoot,
        leg_ref: &LegRef,
        leg_enc: &NativeLegEncrypted,
        check: LegCheck,
        ctx: &[u8],
    ) -> WasmResult<NativeReceiverClaimProof> {
        self.leg_proof(keys, leg_enc, check, &RECEIVER_CLAIM, |state, amount| {
            NativeReceiverClaimProof::new_with_context(
                &mut OsRng, keys, leg_ref, ctx, amount, leg_enc, state, path,
            )
        })
    }

    /// Builds a receiver revert proof, as JavaScript's `receiverRevertAffirmationProof` does once
    /// its arguments are parsed. `ctx` is the proof context, from
    /// [`crate::core::proof_context::ProofContext`].
    pub(crate) fn receiver_revert_affirmation(
        &mut self,
        keys: &NativeAccountKeys,
        path: &NativeAccountLeafPathAndRoot,
        leg_ref: &LegRef,
        leg_enc: &NativeLegEncrypted,
        check: LegCheck,
        ctx: &[u8],
    ) -> WasmResult<NativeReceiverRevertAffirmationProof> {
        self.leg_proof(keys, leg_enc, check, &RECEIVER_REVERT, |state, amount| {
            NativeReceiverRevertAffirmationProof::new_with_context(
                &mut OsRng, keys, leg_ref, ctx, leg_enc, amount, state, path,
            )
        })
    }

    /// Builds an instant sender affirmation proof, as JavaScript's `instantSenderAffirmationProof`
    /// does once its arguments are parsed. It checks the leg as [`Self::sender_affirmation`] does.
    /// `ctx` is the proof context, from [`crate::core::proof_context::ProofContext`].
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
    /// [`Self::receiver_affirmation`] does. `ctx` is the proof context, from
    /// [`crate::core::proof_context::ProofContext`].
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

/// One account state update, decoded from a chain event: the fields its leaf insertion carries.
///
/// `commitPendingState(leafIndex, commitment)` consumes the first two; `action` is the update
/// the event records, for matching one update out of several.
#[wasm_bindgen]
#[derive(Clone)]
pub struct DecodedAccountStateUpdate {
    pub(crate) leaf_index: u64,
    pub(crate) commitment: AccountStateCommitment,
    pub(crate) action: NativeAccountStateUpdateAction,
}

/// The last update in `updates` whose action `pick` accepts, as `(leaf_index, commitment)`:
/// exactly what `AccountAssetState.commit_pending_state` (or `set_leaf_index` after a
/// registration) takes. `None` if no update matches.
pub fn last_account_update(
    updates: &[DecodedAccountStateUpdate],
    pick: impl Fn(&NativeAccountStateUpdateAction) -> bool,
) -> Option<(u64, AccountStateCommitment)> {
    updates
        .iter()
        .rev()
        .find(|update| pick(&update.action))
        .map(|update| (update.leaf_index, update.commitment))
}

/// The party and the leg of an instant affirmation's action: `None` for any other update.
fn instant_party(action: &NativeAccountStateUpdateAction) -> Option<(LegRoleKind, LegRef)> {
    match action {
        NativeAccountStateUpdateAction::InstantSenderAffirmation { leg_ref, .. } => {
            Some((LegRoleKind::Sender, *leg_ref))
        }
        NativeAccountStateUpdateAction::InstantReceiverAffirmation { leg_ref, .. } => {
            Some((LegRoleKind::Receiver, *leg_ref))
        }
        NativeAccountStateUpdateAction::AccountAssetRegistration { .. }
        | NativeAccountStateUpdateAction::AssetMinting { .. }
        | NativeAccountStateUpdateAction::SenderAffirmation { .. }
        | NativeAccountStateUpdateAction::ReceiverAffirmation { .. }
        | NativeAccountStateUpdateAction::SenderUpdateCounter { .. }
        | NativeAccountStateUpdateAction::ReceiverClaim { .. }
        | NativeAccountStateUpdateAction::SenderRevertAffirmation { .. }
        | NativeAccountStateUpdateAction::ReceiverRevertAffirmation { .. } => None,
    }
}

#[wasm_bindgen]
impl DecodedAccountStateUpdate {
    /// One decoded account state update, from its event fields.
    ///
    /// # Arguments
    /// * `leafIndex` - The leaf the update inserted, a `bigint`.
    /// * `commitment` - That leaf's commitment, as `BytesLike` (32 bytes).
    /// * `action` - The update the event records, as `BytesLike`: its SCALE encoding as the
    ///   chain's `AccountStateUpdateAction` (with Polkadot.js, the event field's `toU8a()`).
    ///
    /// # Errors
    /// * Throws `InvalidInput` if `leafIndex` isn't a `bigint` from 0 to 2^64 - 1, or
    ///   `commitment` or `action` isn't bytes.
    /// * Throws `DecodeFailed` if `commitment` or `action` isn't exactly one value.
    ///
    /// # Example
    /// ```javascript
    /// const update = new DecodedAccountStateUpdate(leafIndex, commitment, action.toU8a());
    /// ```
    #[wasm_bindgen(constructor)]
    pub fn new(
        #[wasm_bindgen(js_name = leafIndex, unchecked_param_type = "bigint")] leaf_index: JsValue,
        #[wasm_bindgen(unchecked_param_type = "BytesLike")] commitment: JsValue,
        #[wasm_bindgen(unchecked_param_type = "BytesLike")] action: JsValue,
    ) -> Result<Self, JsValue> {
        let leaf_index = parse_u64(&leaf_index, "leafIndex")?;
        let commitment = parse_bytes(&commitment)
            .and_then(|bytes| crate::core::codec::decode_exact(&bytes, "commitment"))
            .map_err(|e| name_field("commitment", e))?;
        let action = parse_bytes(&action)
            .and_then(|bytes| {
                crate::core::codec::decode_exact(&bytes, "account state update action")
            })
            .map_err(|e| name_field("action", e))?;
        Ok(DecodedAccountStateUpdate {
            leaf_index,
            commitment,
            action,
        })
    }

    /// The leaf this update inserted, a `bigint`.
    #[wasm_bindgen(js_name = leafIndex)]
    pub fn leaf_index(&self) -> u64 {
        self.leaf_index
    }

    /// This update's commitment, as `0x` + the lowercase hex of its 32-byte SCALE encoding:
    /// pass it with `leafIndex()` to `commitPendingState`.
    #[wasm_bindgen(js_name = commitment)]
    pub fn commitment(&self) -> String {
        commitment_hex_of(&self.commitment)
    }

    /// The update this element records, as a `Uint8Array`: its SCALE encoding as the chain's
    /// `AccountStateUpdateAction`, the `action` argument of the constructor.
    #[wasm_bindgen(js_name = action)]
    pub fn action(&self) -> Vec<u8> {
        self.action.encode()
    }
}

/// The update in `e` if it is a `DecodedAccountStateUpdate` instance, read through its
/// accessors without consuming it.
fn decoded_update_from_js(e: &JsValue) -> WasmResult<DecodedAccountStateUpdate> {
    thread_local!(static PROTOTYPE: JsValue = crate::convert::prototype_of(
        DecodedAccountStateUpdate {
            leaf_index: 0,
            commitment: AccountStateCommitment::from(polymesh_dart::CompressedAffine::default()),
            action: NativeAccountStateUpdateAction::AccountAssetRegistration {
                account: Default::default(),
                asset_id: 0,
                counter: 0,
            },
        }
        .into()
    ));
    let invalid = || WasmError::invalid_input("expected a decoded account state update");
    // The `instanceof` test of `class_instance_bytes`, without its `toBytes` call: this
    // type has no encoding of its own, so its fields are read through the accessors below.
    let is_instance = PROTOTYPE.with(|prototype| -> WasmResult<bool> {
        let read = |target: &JsValue, key: &JsValue| {
            js_sys::Reflect::get(target, key)
                .map_err(|_| WasmError::internal("Failed to read a class"))
        };
        let constructor = read(prototype, &JsValue::from_str("constructor"))?;
        let has_instance = read(&constructor, &js_sys::Symbol::has_instance())?;
        let has_instance = has_instance
            .dyn_ref::<js_sys::Function>()
            .ok_or_else(|| WasmError::internal("Symbol.hasInstance is not a function"))?;
        Ok(
            js_sys::Reflect::apply(has_instance, &constructor, &js_sys::Array::of1(e))
                .map_err(|_| invalid())?
                .is_truthy(),
        )
    })?;
    if !is_instance {
        return Err(invalid());
    }
    let call = |name: &str| -> WasmResult<JsValue> {
        let method = js_sys::Reflect::get(e, &JsValue::from_str(name)).map_err(|_| invalid())?;
        let method = method.dyn_ref::<js_sys::Function>().ok_or_else(invalid)?;
        js_sys::Reflect::apply(method, e, &js_sys::Array::new()).map_err(|_| invalid())
    };
    let leaf_index = parse_u64(&call("leafIndex")?, "leafIndex")?;
    let commitment = parse_bytes(&call("commitment")?)
        .and_then(|bytes| crate::core::codec::decode_exact(&bytes, "commitment"))?;
    let action = parse_bytes(&call("action")?).and_then(|bytes| {
        crate::core::codec::decode_exact(&bytes, "account state update action")
    })?;
    Ok(DecodedAccountStateUpdate {
        leaf_index,
        commitment,
        action,
    })
}

/// The updates in `updates`, read without consuming the caller's objects.
fn parse_decoded_updates(updates: &JsValue) -> WasmResult<Vec<DecodedAccountStateUpdate>> {
    let mut parsed = Vec::new();
    for (index, element) in
        list_elements(updates, "updates", "decoded account state updates")?.enumerate()
    {
        let element = element?;
        parsed.push(
            decoded_update_from_js(&element)
                .map_err(|e| name_field(&format!("updates[{index}]"), e))?,
        );
    }
    Ok(parsed)
}

/// The last of `updates`, if any: the update a transaction's result reads for
/// `commitPendingState` (or `setLeafIndex` after a registration). `updates` is read without
/// consuming it, so the same array can be matched again.
///
/// # Errors
/// * Throws `InvalidInput` if `updates` isn't an array of `DecodedAccountStateUpdate`s.
#[wasm_bindgen(js_name = lastAccountStateUpdate, unchecked_return_type = "DecodedAccountStateUpdate | undefined")]
pub fn last_account_state_update(
    updates: JsValue,
) -> Result<Option<DecodedAccountStateUpdate>, JsValue> {
    Ok(parse_decoded_updates(&updates)?.last().cloned())
}

/// The last instant-affirmation update in `updates` for `party` on `legRef`, if any: the update
/// an instant affirmation's result reads for `commitPendingState`. `updates` is read without
/// consuming it, so the same array can be matched again.
///
/// # Errors
/// * Throws `InvalidInput` if `updates` isn't an array of `DecodedAccountStateUpdate`s, if
///   `party` isn't `"Sender"` or `"Receiver"`, or `legRef` isn't a `LegRefLike`.
///
/// # Example
/// ```javascript
/// const update = instantAccountStateUpdate(updates, 'Sender', { settlementRef, legId: 0 });
/// if (update !== undefined) senderState.commitPendingState(update.leafIndex(), update.commitment());
/// ```
#[wasm_bindgen(js_name = instantAccountStateUpdate, unchecked_return_type = "DecodedAccountStateUpdate | undefined")]
pub fn instant_account_state_update(
    updates: JsValue,
    #[wasm_bindgen(unchecked_param_type = "LegRole")] party: JsValue,
    #[wasm_bindgen(js_name = legRef, unchecked_param_type = "LegRefLike")] leg_ref: JsValue,
) -> Result<Option<DecodedAccountStateUpdate>, JsValue> {
    let party_name = parse_string(&party, "party")?;
    let party = match Role::ALL.iter().find(|role| role.as_str() == party_name) {
        Some(Role::Sender) => LegRoleKind::Sender,
        Some(Role::Receiver) => LegRoleKind::Receiver,
        _ => {
            return Err(WasmError::invalid_input(format!(
                "Invalid party: expected \"Sender\" or \"Receiver\", not {party_name:?}"
            ))
            .into());
        }
    };
    let leg_ref = parse_leg_ref(&leg_ref)?;
    let updates = parse_decoded_updates(&updates)?;
    Ok(updates
        .iter()
        .rev()
        .find(|update| instant_party(&update.action) == Some((party, leg_ref)))
        .cloned())
}

/// The last instant-affirmation update in `updates` for `party` on `leg_ref`, as
/// [`last_account_update`] returns one.
pub fn instant_account_update(
    updates: &[DecodedAccountStateUpdate],
    party: LegRoleKind,
    leg_ref: &LegRef,
) -> Option<(u64, AccountStateCommitment)> {
    last_account_update(updates, |action| {
        instant_party(action) == Some((party, *leg_ref))
    })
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

/// The messages of a leg check's `AssetMismatch` and `AmountMismatch` errors.
struct MismatchMessages {
    asset: &'static str,
    amount: &'static str,
}

/// The mismatch messages of every leg proof builder but `senderAffirmationProof`.
const LEG_MISMATCH: MismatchMessages = MismatchMessages {
    asset: "Settlement leg asset id does not match",
    amount: "Settlement leg amount does not match",
};

/// The mismatch messages of `senderAffirmationProof`: v0.1's wording, kept for callers that
/// matched v0.1's message text.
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
    mismatch: &LEG_MISMATCH,
    proof: "instant sender affirmation proof",
};
const INSTANT_RECEIVER_AFFIRMATION: LegProofKind = LegProofKind {
    role: LegRole::receiver,
    mismatch: &LEG_MISMATCH,
    proof: "instant receiver affirmation proof",
};

/// Decrypts `leg_enc` with `keys`, then checks it against `check` with `kind`'s messages:
/// `DecodeFailed` if the leg doesn't decode, `DecryptFailed` if `keys` aren't the leg's party in
/// `kind`'s role or the leg doesn't decrypt, then as [`check_leg`] fails. A leg that hides the
/// counterparty from this role decrypts, and so does a leg whose sender and receiver are both
/// `keys`, in either role.
fn prepare_leg(
    keys: &NativeAccountKeys,
    leg_enc: &NativeLegEncrypted,
    check: LegCheck,
    kind: &LegProofKind,
) -> WasmResult<NativeDecryptedLeg> {
    let expected = (kind.role)().kind;
    let leg = decrypt_as_role(leg_enc, keys, expected)?.ok_or_else(|| {
        WasmError::decrypt_failed(format!("The keys are not the leg's {:?}", expected))
    })?;
    check_leg_with(leg.asset_id, leg.amount, check, kind.mismatch)?;
    Ok(leg)
}

/// Checks a decrypted leg against `check`: `AssetMismatch` if its asset is not `check.asset_id`,
/// then, if `check.amount` is given, `AmountMismatch` if the leg's amount differs.
pub(crate) fn check_leg(leg: &NativeLeg, check: LegCheck) -> WasmResult<()> {
    check_leg_with(leg.asset_id, leg.amount, check, &LEG_MISMATCH)
}

/// Checks the public asset ID of a leg whose asset ID is revealed: `AssetMismatch` if it is not
/// `check.asset_id`.
pub(crate) fn check_revealed_asset_id(asset_id: AssetId, check: LegCheck) -> WasmResult<()> {
    if asset_id != check.asset_id {
        return Err(WasmError::asset_mismatch(LEG_MISMATCH.asset));
    }
    Ok(())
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
    /// # Example
    /// ```javascript
    /// const bytes = accountState.toBytes();
    /// // Store bytes in local storage or a database
    /// localStorage.setItem('accountState', JSON.stringify(Array.from(bytes)));
    /// ```
    #[wasm_bindgen(js_name = toBytes)]
    pub fn to_bytes(&self) -> Vec<u8> {
        encode_state(&ACCOUNT_ASSET_STATE, &self.inner, self.leaf_index)
    }

    /// Deserializes account asset state written by `toBytes()`.
    ///
    /// # Arguments
    /// * `bytes` - A `Uint8Array` from `toBytes()`.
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

    /// The Asset ID of the asset this state is for.
    #[wasm_bindgen(js_name = assetId)]
    pub fn asset_id(&self) -> AssetId {
        self.inner.asset_id()
    }

    /// Gets the leaf index of this account in the account curve tree.
    ///
    /// The leaf index is the position of the account's current state commitment in the account
    /// curve tree, needed to fetch the tree path for the next proof. It is set by
    /// `setLeafIndex()` after registration and by `commitPendingState()` after each later
    /// transaction. It is `undefined` until one of them sets it.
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
    /// affirming a settlement), call this method with the new leaf index and the leaf's
    /// commitment from the transaction results. The pending state is committed only if its
    /// commitment is that leaf, so the local state stays the one the chain stores.
    ///
    /// # Arguments
    /// * `leafIndex` - The new leaf index from the transaction results. Every value,
    ///   including `2n ** 64n - 1n`, is an ordinary leaf index.
    /// * `commitment` - The leaf the transaction inserted, from the transaction results, as a hex
    ///   string (32 bytes, with an optional `0x` or `0X` prefix and digits in either case), as
    ///   `pendingCommitment()` returns it.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if `leafIndex` isn't a `bigint` from 0 to 2^64 - 1 (nothing is
    ///   coerced or wrapped: `-1n`, `2n ** 64n`, `7` and `"7"` all throw), or if `commitment`
    ///   isn't a string of hex.
    /// * Throws `DecodeFailed` if `commitment` is hex of a length other than 32 bytes.
    /// * Throws `NoPendingState` if there is no pending state (no proof was built since the
    ///   last commit or discard, or the state was just registered: use `setLeafIndex()` for
    ///   that).
    /// * Throws `CommitmentMismatch` if the pending state's commitment isn't `commitment`: the
    ///   transaction results are for another proof, or the local state is out of sync. Resync
    ///   with `applyObservedTransition`.
    ///
    /// On any error the state, the pending state and the leaf index are left unchanged.
    ///
    /// # Example
    /// ```javascript
    /// // Generate and submit a minting proof
    /// const mintingProof = accountState.assetMintingProof(keys, path, did, 1000n);
    /// const results = await signer.mintAsset(mintingProof);
    ///
    /// // Commit the pending state at the leaf the mint inserted
    /// accountState.commitPendingState(results.leafIndex(), results.commitment());
    /// ```
    #[wasm_bindgen(js_name = commitPendingState)]
    pub fn commit_pending_state_js(
        &mut self,
        #[wasm_bindgen(js_name = leafIndex, unchecked_param_type = "bigint")] leaf_index: JsValue,
        #[wasm_bindgen(unchecked_param_type = "string")] commitment: JsValue,
    ) -> Result<(), JsValue> {
        let leaf_index = parse_u64(&leaf_index, "leafIndex")?;
        let commitment = parse_string(&commitment, "commitment")
            .and_then(|s| commitment_from_hex(&s))
            .map_err(|e| name_field("commitment", e))?;
        Ok(self.commit_pending_state(leaf_index, &commitment)?)
    }

    /// Drops the pending state change, keeping the current state and the leaf index.
    ///
    /// Use it when nothing changed on chain: the chain refused the transaction a proof was built
    /// for, or it was never submitted. For a transaction a signer submitted, that is any error code but `Chain`,
    /// which is an unknown outcome: keep the pending state and resync (README "Pending state").
    ///
    /// # Returns
    /// `true` if a pending state was dropped, `false` if there was none.
    ///
    /// # Example
    /// ```javascript
    /// let results;
    /// try {
    ///   results = await signer.mintAsset(mintingProof);
    /// } catch (e) {
    ///   // Any code but `Chain` means nothing changed on chain (README "Pending state").
    ///   if (e.code !== 'Chain') accountState.discardPendingState();
    ///   throw e;
    /// }
    /// accountState.commitPendingState(results.leafIndex(), results.commitment());
    /// ```
    #[wasm_bindgen(js_name = discardPendingState)]
    pub fn discard_pending_state(&mut self) -> bool {
        self.inner.pending_state.take().is_some()
    }

    /// Checks if there is a pending state change that hasn't been committed yet.
    ///
    /// A pending state exists after generating a proof but before committing the
    /// transaction results. This is useful to prevent generating multiple proofs
    /// before committing the first one.
    ///
    /// # Example
    /// ```javascript
    /// if (accountState.hasPendingState()) {
    ///   console.log('Pending state exists: commit or discard it before building a new proof.');
    /// }
    /// ```
    #[wasm_bindgen(js_name = hasPendingState)]
    pub fn has_pending_state(&self) -> bool {
        self.inner.pending_state.is_some()
    }

    /// The current state's confidential balance. A pending state's balance counts only once it is
    /// committed.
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
    pub fn commitment(&self) -> WasmResult<String> {
        state_commitment_hex(&self.inner.current_state)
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
    pub fn nullifier(&self) -> WasmResult<String> {
        let nullifier = self
            .inner
            .current_state
            .nullifier()
            .map_err(|e| WasmError::internal(format!("Failed to compute nullifier: {}", e)))?;
        Ok(nullifier_hex_of(&nullifier))
    }

    /// Gets the commitment of the pending state: the leaf the chain will insert if the last
    /// proof's transaction succeeds.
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
    pub fn pending_commitment(&self) -> WasmResult<Option<String>> {
        self.inner
            .pending_state
            .as_ref()
            .map(state_commitment_hex)
            .transpose()
    }

    /// Gets the pending-transaction counter of the current state: the number of settlement legs
    /// this account has affirmed, as sender or receiver, that are not finished for it yet. A
    /// sender or receiver affirmation adds one; a claim, a sender counter update, a sender revert
    /// or a receiver revert takes one away. Instant affirmations leave it unchanged.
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
    pub fn counter(&self) -> WasmResult<u32> {
        let counter = self.inner.current_state.counter;
        u32::try_from(counter).map_err(|_| {
            WasmError::internal(format!(
                "Pending transaction counter {} does not fit in a u32",
                counter
            ))
        })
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
    /// A JSON string, such as:
    /// ```json
    /// {"assetId":1,"balance":"1000","counter":0,"leafIndex":"7","commitment":"0x…",
    ///  "nullifier":"0x…","hasPendingState":false}
    /// ```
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
    pub fn to_json(&self) -> WasmResult<String> {
        let json = StateJson {
            asset_id: self.inner.asset_id(),
            balance: self.inner.current_state.balance.to_string(),
            counter: self.counter()?,
            leaf_index: self.leaf_index.map(|i| i.to_string()),
            commitment: self.commitment()?,
            nullifier: self.nullifier()?,
            has_pending_state: self.inner.pending_state.is_some(),
        };
        serde_json::to_string(&json)
            .map_err(|e| WasmError::internal(format!("Failed to serialize to JSON: {}", e)))
    }

    /// Generates a zero-knowledge proof for minting new assets to this account.
    ///
    /// This proof demonstrates that the account holder has the authority to mint
    /// assets without revealing the amount or account details. The proof must be
    /// submitted with the chain's `mintAsset` extrinsic.
    ///
    /// # Arguments
    /// * `keys` - The account keys proving ownership of this account.
    /// * `path` - The curve tree path from the account leaf to the tree root, obtained
    ///   from `AccountCurveTree.getLeafPathAndRoot()`.
    /// * `did` - The identity ID (DID) of the account holder. Accepts:
    ///   - Hex string with or without "0x" prefix (e.g., "0x1234...")
    ///   - 32-byte `Uint8Array`
    /// * `amount` - The amount to mint. Accepts:
    ///   - JavaScript number that is a safe integer (e.g., `1000`)
    ///   - JavaScript BigInt (e.g., `1000n`)
    ///   - Decimal string (e.g., `"1000"`)
    ///   - Hex string with 0x prefix (e.g., `"0x3e8"`)
    ///
    /// # Errors
    /// * Throws `ProofFailed` if the proof generation fails.
    /// * Throws `InvalidInput` if the amount isn't a valid `BalanceLike`, or the DID isn't 32
    ///   bytes.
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
    /// issuerAccountState.commitPendingState(results.leafIndex(), results.commitment());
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
        let inner = self.build_proof("asset minting proof", |state| {
            NativeAssetMintingProof::new(&mut OsRng, &keys.inner, &did.0, state, &path.path, amount)
        })?;
        Ok(AssetMintingProof { inner })
    }

    /// Generates a zero-knowledge proof for the sender to affirm their participation in a
    /// settlement leg.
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
    /// * `submitter` - Omit for a proof submitted on its own. An `AccountIdLike` for a proof
    ///   that account submits in a batch, or a
    ///   `RelayerContext` for a relayer batch.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if `legRef` or `check` isn't a plain object, or one of their fields
    ///   is invalid, or if `submitter` isn't an `AccountIdLike` or a `RelayerContext`. The
    ///   arguments are checked before the leg is decrypted.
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
    /// senderAccountState.commitPendingState(results.leafIndex(), results.commitment());
    /// ```
    #[wasm_bindgen(js_name = senderAffirmationProof)]
    pub fn sender_affirmation_proof(
        &mut self,
        keys: &AccountKeys,
        path: &AccountLeafPathAndRoot,
        #[wasm_bindgen(js_name = legRef, unchecked_param_type = "LegRefLike")] leg_ref: JsValue,
        #[wasm_bindgen(js_name = legEnc)] leg_enc: &SettlementLegEncrypted,
        #[wasm_bindgen(unchecked_param_type = "LegCheck")] check: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "AccountIdLike | RelayerContext | null")]
        submitter: Option<JsValue>,
    ) -> Result<SenderAffirmationProof, JsValue> {
        let leg_ref = parse_leg_ref(&leg_ref)?;
        let check = parse_leg_check(&check)?;
        let ctx = parse_proof_context(submitter)?.bytes();
        let inner = self.sender_affirmation(
            &keys.inner,
            &path.path,
            &leg_ref,
            &leg_enc.inner,
            check,
            &ctx,
        )?;
        Ok(SenderAffirmationProof { inner })
    }

    /// Generates a zero-knowledge proof for the sender to finish a leg after the settlement has
    /// executed.
    ///
    /// The proof takes away the pending transaction counter that the sender's affirmation added
    /// (see `counter()`). The balance is unchanged: the affirmation already took the leg amount.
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
    /// * `submitter` - Omit for a proof submitted on its own. An `AccountIdLike` for a proof
    ///   that account submits in a batch, or a
    ///   `RelayerContext` for a relayer batch.
    ///
    /// Submit the proof with the chain's `senderUpdateCounter` extrinsic.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if `legRef` or `check` isn't a plain object, or one of their fields
    ///   is invalid, or if `submitter` isn't an `AccountIdLike` or a `RelayerContext`. The
    ///   arguments are checked before the leg is decrypted.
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
        #[wasm_bindgen(unchecked_optional_param_type = "AccountIdLike | RelayerContext | null")]
        submitter: Option<JsValue>,
    ) -> Result<SenderCounterUpdateProof, JsValue> {
        let leg_ref = parse_leg_ref(&leg_ref)?;
        let check = parse_leg_check(&check)?;
        let ctx = parse_proof_context(submitter)?.bytes();
        let inner = self.sender_counter_update(
            &keys.inner,
            &path.path,
            &leg_ref,
            &leg_enc.inner,
            check,
            &ctx,
        )?;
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
    /// refuses still builds a proof and leaves a pending state: discard it if the chain refuses
    /// the transaction (README "Pending state").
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
    /// * `submitter` - Omit for a proof submitted on its own. An `AccountIdLike` for a proof
    ///   that account submits in a batch, or a
    ///   `RelayerContext` for a relayer batch.
    ///
    /// Submit the proof with the chain's `senderRevertAffirmation` extrinsic.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if `legRef` or `check` isn't a plain object, or one of their fields
    ///   is invalid, or if `submitter` isn't an `AccountIdLike` or a `RelayerContext`. The
    ///   arguments are checked before the leg is decrypted.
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
    /// let results;
    /// try {
    ///   results = await sender.senderRevert(revertProof);
    /// } catch (err) {
    ///   // Any code but `Chain` means nothing changed on chain (README "Pending state").
    ///   if (err.code !== 'Chain') senderAccountState.discardPendingState();
    ///   throw err;
    /// }
    /// senderAccountState.commitPendingState(results.leafIndex(), results.commitment());
    /// ```
    #[wasm_bindgen(js_name = senderRevertAffirmationProof)]
    pub fn sender_revert_affirmation_proof(
        &mut self,
        keys: &AccountKeys,
        path: &AccountLeafPathAndRoot,
        #[wasm_bindgen(js_name = legRef, unchecked_param_type = "LegRefLike")] leg_ref: JsValue,
        #[wasm_bindgen(js_name = legEnc)] leg_enc: &SettlementLegEncrypted,
        #[wasm_bindgen(unchecked_param_type = "LegCheck")] check: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "AccountIdLike | RelayerContext | null")]
        submitter: Option<JsValue>,
    ) -> Result<SenderRevertAffirmationProof, JsValue> {
        let leg_ref = parse_leg_ref(&leg_ref)?;
        let check = parse_leg_check(&check)?;
        let ctx = parse_proof_context(submitter)?.bytes();
        let inner = self.sender_revert_affirmation(
            &keys.inner,
            &path.path,
            &leg_ref,
            &leg_enc.inner,
            check,
            &ctx,
        )?;
        Ok(SenderRevertAffirmationProof { inner })
    }

    /// Generates a zero-knowledge proof for the receiver to affirm their participation
    /// in a settlement leg.
    ///
    /// As the receiver in a confidential asset transfer, you must affirm the settlement leg
    /// by proving you can receive the assets. This doesn't credit your balance: once the
    /// settlement has executed, claim the amount with `receiverClaimProof()`.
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
    /// * `submitter` - Omit for a proof submitted on its own. An `AccountIdLike` for a proof
    ///   that account submits in a batch, or a
    ///   `RelayerContext` for a relayer batch.
    ///
    /// Submit the proof with the chain's `receiverAffirmation` extrinsic.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if `legRef` or `check` isn't a plain object, or one of their fields
    ///   is invalid, or if `submitter` isn't an `AccountIdLike` or a `RelayerContext`. The
    ///   arguments are checked before the leg is decrypted.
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
    /// receiverAccountState.commitPendingState(results.leafIndex(), results.commitment());
    /// ```
    #[wasm_bindgen(js_name = receiverAffirmationProof)]
    pub fn receiver_affirmation_proof(
        &mut self,
        keys: &AccountKeys,
        path: &AccountLeafPathAndRoot,
        #[wasm_bindgen(js_name = legRef, unchecked_param_type = "LegRefLike")] leg_ref: JsValue,
        #[wasm_bindgen(js_name = legEnc)] leg_enc: &SettlementLegEncrypted,
        #[wasm_bindgen(unchecked_param_type = "LegCheck")] check: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "AccountIdLike | RelayerContext | null")]
        submitter: Option<JsValue>,
    ) -> Result<ReceiverAffirmationProof, JsValue> {
        let leg_ref = parse_leg_ref(&leg_ref)?;
        let check = parse_leg_check(&check)?;
        let ctx = parse_proof_context(submitter)?.bytes();
        let inner = self.receiver_affirmation(
            &keys.inner,
            &path.path,
            &leg_ref,
            &leg_enc.inner,
            check,
            &ctx,
        )?;
        Ok(ReceiverAffirmationProof { inner })
    }

    /// Generates a zero-knowledge proof for the receiver to claim assets from an affirmed
    /// settlement leg.
    ///
    /// Once the settlement has executed (every party of every leg, mediators included, has
    /// affirmed), the receiver submits a claim proof to receive the leg amount into its
    /// confidential balance. The proof also takes away the pending transaction counter that the
    /// receiver's affirmation added (see `counter()`).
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
    /// * `submitter` - Omit for a proof submitted on its own. An `AccountIdLike` for a proof
    ///   that account submits in a batch, or a
    ///   `RelayerContext` for a relayer batch.
    ///
    /// Submit the proof with the chain's `receiverClaim` extrinsic.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if `legRef` or `check` isn't a plain object, or one of their fields
    ///   is invalid, or if `submitter` isn't an `AccountIdLike` or a `RelayerContext`. The
    ///   arguments are checked before the leg is decrypted.
    /// * Throws `DecryptFailed` if the keys can't decrypt the leg as its receiver.
    /// * Throws `AssetMismatch` if the leg's asset isn't `check.assetId`.
    /// * Throws `AmountMismatch` if `check.amount` is given and isn't the leg's amount.
    /// * Throws `ProofFailed` if proof generation fails.
    ///
    /// # Example
    /// ```javascript
    /// // Once the settlement has executed, the receiver can claim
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
    /// receiverAccountState.commitPendingState(results.leafIndex(), results.commitment());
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
        #[wasm_bindgen(unchecked_optional_param_type = "AccountIdLike | RelayerContext | null")]
        submitter: Option<JsValue>,
    ) -> Result<ReceiverClaimProof, JsValue> {
        let leg_ref = parse_leg_ref(&leg_ref)?;
        let check = parse_leg_check(&check)?;
        let ctx = parse_proof_context(submitter)?.bytes();
        let inner = self.receiver_claim(
            &keys.inner,
            &path.path,
            &leg_ref,
            &leg_enc.inner,
            check,
            &ctx,
        )?;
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
    /// state: discard it if the chain refuses the transaction (README "Pending state").
    ///
    /// Submit the proof with the chain's `receiverRevertAffirmation` extrinsic, or as the
    /// `confidentialAssets.receiverRevertAffirmation` extrinsic with Polkadot.js
    /// (`proof.toHex()`).
    ///
    /// It takes the same arguments as `receiverAffirmationProof()`, and checks them in the same
    /// order.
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
    /// * `submitter` - Omit for a proof submitted on its own. An `AccountIdLike` for a proof
    ///   that account submits in a batch, or a
    ///   `RelayerContext` for a relayer batch.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if `legRef` or `check` isn't a plain object, or one of their fields
    ///   is invalid, or if `submitter` isn't an `AccountIdLike` or a `RelayerContext`. The
    ///   arguments are checked before the leg is decrypted.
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
    /// let results;
    /// try {
    ///   results = await receiver.receiverRevert(revertProof);
    /// } catch (err) {
    ///   // Any code but `Chain` means nothing changed on chain (README "Pending state").
    ///   if (err.code !== 'Chain') receiverAccountState.discardPendingState();
    ///   throw err;
    /// }
    /// receiverAccountState.commitPendingState(results.leafIndex(), results.commitment());
    /// ```
    #[wasm_bindgen(js_name = receiverRevertAffirmationProof)]
    pub fn receiver_revert_affirmation_proof(
        &mut self,
        keys: &AccountKeys,
        path: &AccountLeafPathAndRoot,
        #[wasm_bindgen(js_name = legRef, unchecked_param_type = "LegRefLike")] leg_ref: JsValue,
        #[wasm_bindgen(js_name = legEnc)] leg_enc: &SettlementLegEncrypted,
        #[wasm_bindgen(unchecked_param_type = "LegCheck")] check: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "AccountIdLike | RelayerContext | null")]
        submitter: Option<JsValue>,
    ) -> Result<ReceiverRevertAffirmationProof, JsValue> {
        let leg_ref = parse_leg_ref(&leg_ref)?;
        let check = parse_leg_check(&check)?;
        let ctx = parse_proof_context(submitter)?.bytes();
        let inner = self.receiver_revert_affirmation(
            &keys.inner,
            &path.path,
            &leg_ref,
            &leg_enc.inner,
            check,
            &ctx,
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
    ///   affirm instantly with this call. To create and settle a whole settlement in one
    ///   transaction instead, build every party's proof with a `submitter` and bundle them with
    ///   `InstantSettlementProofBuilder`.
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
    /// and leaves a pending state: discard it if the chain refuses the transaction (README
    /// "Pending state").
    ///
    /// Submit the proof with the chain's `instantSenderAffirmation` extrinsic, or as the
    /// `confidentialAssets.instantSenderAffirmation` extrinsic with Polkadot.js (`proof.toHex()`).
    ///
    /// It takes the arguments of `senderAffirmationProof()`, and checks them in the same order,
    /// with the same errors, then the optional `submitter`.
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
    /// * `submitter` - The account that signs the bundle's `executeInstantSettlement` (see
    ///   `InstantSettlementProofBuilder`), an `AccountIdLike`: its 32-byte account ID or its SS58
    ///   address. Leave it out for a proof submitted on its own.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if `legRef` or `check` isn't a plain object, or one of their fields
    ///   is invalid, or if `submitter` isn't an `AccountIdLike`. The arguments are checked before
    ///   the leg is decrypted.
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
    /// let results;
    /// try {
    ///   results = await sender.instantSenderAffirmation(proof);
    /// } catch (err) {
    ///   // Any code but `Chain` means nothing changed on chain (README "Pending state").
    ///   if (err.code !== 'Chain') senderAccountState.discardPendingState();
    ///   throw err;
    /// }
    /// senderAccountState.commitPendingState(results.leafIndex(), results.commitment());
    /// ```
    #[wasm_bindgen(js_name = instantSenderAffirmationProof)]
    pub fn instant_sender_affirmation_proof(
        &mut self,
        keys: &AccountKeys,
        path: &AccountLeafPathAndRoot,
        #[wasm_bindgen(js_name = legRef, unchecked_param_type = "LegRefLike")] leg_ref: JsValue,
        #[wasm_bindgen(js_name = legEnc)] leg_enc: &SettlementLegEncrypted,
        #[wasm_bindgen(unchecked_param_type = "LegCheck")] check: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "AccountIdLike | RelayerContext | null")]
        submitter: Option<JsValue>,
    ) -> Result<InstantSenderAffirmationProof, JsValue> {
        let leg_ref = parse_leg_ref(&leg_ref)?;
        let check = parse_leg_check(&check)?;
        let ctx = parse_proof_context(submitter)?.bytes();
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
    ///   affirm instantly with this call. To create and settle a whole settlement in one
    ///   transaction instead, build every party's proof with a `submitter` and bundle them with
    ///   `InstantSettlementProofBuilder`.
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
    /// and leaves a pending state: discard it if the chain refuses the transaction (README
    /// "Pending state").
    ///
    /// Submit the proof with the chain's `instantReceiverAffirmation` extrinsic, or as the
    /// `confidentialAssets.instantReceiverAffirmation` extrinsic with Polkadot.js
    /// (`proof.toHex()`).
    ///
    /// It takes the arguments of `receiverAffirmationProof()`, and checks them in the same order,
    /// with the same errors, then the optional `submitter`.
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
    /// * `submitter` - The account that signs the bundle's `executeInstantSettlement` (see
    ///   `InstantSettlementProofBuilder`), an `AccountIdLike`: its 32-byte account ID or its SS58
    ///   address. Leave it out for a proof submitted on its own.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if `legRef` or `check` isn't a plain object, or one of their fields
    ///   is invalid, or if `submitter` isn't an `AccountIdLike`. The arguments are checked before
    ///   the leg is decrypted.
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
    /// let results;
    /// try {
    ///   results = await receiver.instantReceiverAffirmation(proof);
    /// } catch (err) {
    ///   // Any code but `Chain` means nothing changed on chain (README "Pending state").
    ///   if (err.code !== 'Chain') receiverAccountState.discardPendingState();
    ///   throw err;
    /// }
    /// receiverAccountState.commitPendingState(results.leafIndex(), results.commitment());
    /// ```
    #[wasm_bindgen(js_name = instantReceiverAffirmationProof)]
    pub fn instant_receiver_affirmation_proof(
        &mut self,
        keys: &AccountKeys,
        path: &AccountLeafPathAndRoot,
        #[wasm_bindgen(js_name = legRef, unchecked_param_type = "LegRefLike")] leg_ref: JsValue,
        #[wasm_bindgen(js_name = legEnc)] leg_enc: &SettlementLegEncrypted,
        #[wasm_bindgen(unchecked_param_type = "LegCheck")] check: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "AccountIdLike | RelayerContext | null")]
        submitter: Option<JsValue>,
    ) -> Result<InstantReceiverAffirmationProof, JsValue> {
        let leg_ref = parse_leg_ref(&leg_ref)?;
        let check = parse_leg_check(&check)?;
        let ctx = parse_proof_context(submitter)?.bytes();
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

/// Account asset registration proofs in the form the chain's
/// `confidentialAssets.registerAccountAssets` extrinsic takes.
///
/// `AccountAssetRegistration.batchedProof()` gives one holding a single proof, to submit with
/// Polkadot.js; a client signer makes this wrapping itself. This API has
/// no way to combine several registrations into one.
///
/// # Example
/// ```javascript
/// const batchedProof = registration.batchedProof();
/// await api.tx.confidentialAssets
///   .registerAccountAssets(batchedProof.toHex())
///   .signAndSend(account);
/// ```
#[wasm_bindgen]
pub struct BatchedAccountAssetRegistrationProof {
    pub(crate) proofs: Vec<NativeAccountAssetRegistrationProof>,
}

wasm_codec!(BatchedAccountAssetRegistrationProof, proofs: Vec<NativeAccountAssetRegistrationProof>, "batched registration proof");

#[wasm_bindgen]
impl BatchedAccountAssetRegistrationProof {
    /// The registration proofs in the batch, in order.
    #[wasm_bindgen(js_name = proofs)]
    pub fn proofs(&self) -> Vec<AccountAssetRegistrationProof> {
        self.proofs
            .iter()
            .map(|inner| AccountAssetRegistrationProof {
                inner: inner.clone(),
            })
            .collect()
    }
}

/// A zero-knowledge proof that registers an account for a specific confidential asset.
///
/// This proof demonstrates that the account holder has the authority to participate
/// in transactions for the specified asset without revealing their identity or other
/// sensitive information. The proof must be submitted with the chain's
/// `registerAccountAssets` extrinsic.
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

#[wasm_bindgen]
impl AccountAssetRegistrationProof {
    /// Whether the proof escrows the account's `rho` and `randomness` to a trustee key.
    #[wasm_bindgen(js_name = hasTrusteeEscrow)]
    pub fn has_trustee_escrow(&self) -> Result<bool, JsValue> {
        self.inner
            .has_encrypted_state()
            .map_err(|e| WasmError::decode_failed(e.to_string()).into())
    }
}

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
    /// The registration proof, for the chain's `registerAccountAssets` extrinsic.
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

    /// The registration proof as a `BatchedAccountAssetRegistrationProof` holding this one proof:
    /// the argument of the chain's `confidentialAssets.registerAccountAssets` extrinsic, for
    /// submitting with Polkadot.js (`toHex()`).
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
/// const mintingProof = accountState.assetMintingProof(keys, path, did, 1000000n);
/// const results = await issuer.mintAsset(mintingProof);
/// accountState.commitPendingState(results.leafIndex(), results.commitment());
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

        let commitment = state.commitment().expect("commitment");
        assert_eq!(commitment, dart_hex(&proof.account_state_commitment));
        // 32 bytes (a compressed point), lowercase, `0x`-prefixed.
        assert_eq!(commitment.len(), 2 + 64);
        assert!(commitment.starts_with("0x"));
        assert_eq!(commitment, commitment.to_lowercase());
        assert_eq!(state.pending_commitment().expect("no pending"), None);
    }

    #[test]
    fn pending_commitment_is_next_leaf() {
        let (mut ledger, _asset, mut holder, _) = setup("issuer", "investor");
        let minting = mint(&ledger, &mut holder, 1000);
        let next = dart_hex(&minting.account_state_commitment());

        let mut state = AccountAssetState::new(holder.state.clone());
        assert_eq!(
            state.pending_commitment().expect("pending"),
            Some(next.clone())
        );
        assert_ne!(state.commitment().expect("commitment"), next);

        state
            .commit_pending_state(9, &minting.account_state_commitment())
            .expect("commit the minted state");
        assert_eq!(state.commitment().expect("commitment"), next);
        assert_eq!(state.pending_commitment().expect("no pending"), None);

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
            .nullifier()
            .expect("nullifier");
        let minting = mint(&ledger, &mut holder, 1000);
        // The proof spends the current state, so it reveals the state's nullifier.
        assert_eq!(before, dart_hex(&minting.nullifier()));
        assert_eq!(before.len(), 2 + 64);
        assert_eq!(before, before.to_lowercase());

        holder.commit(&mut ledger, &minting);
        let after = AccountAssetState::new(holder.state.clone())
            .nullifier()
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
        assert_eq!(state.counter().expect("counter"), 0);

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
        assert_eq!(state.counter().expect("counter"), 1);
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
        assert_eq!(state.counter().expect("counter"), 1);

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
                &[],
            )
            .expect("receiver revert proof");
        ledger
            .verify_receiver_revert(&revert, &leg_enc)
            .expect("receiver revert verifies");
        let leaf_index = ledger.insert_account_leaf(&revert.account_state_commitment());
        state
            .commit_pending_state(leaf_index, &revert.account_state_commitment())
            .expect("commit the reverted state");

        assert_eq!(state.counter().expect("counter"), 0);
        assert_eq!(state.inner.current_state.balance, 0);
        assert_eq!(state.leaf_index(), Some(leaf_index));
    }

    /// A leg that hides each party from the other still decrypts for both, so each builds its
    /// affirmation, and both proofs verify.
    #[test]
    fn parties_affirm_a_leg_that_hides_the_counterparty() {
        let (mut ledger, asset, mut issuer, investor) = setup("issuer", "investor");
        let minting = mint(&ledger, &mut issuer, 1000);
        issuer.commit(&mut ledger, &minting);
        let proof = polymesh_dart::SettlementBuilder::<()>::new(b"test")
            .leg(polymesh_dart::LegBuilder {
                sender: issuer.keys.public_keys(),
                receiver: investor.keys.public_keys(),
                asset: asset.clone(),
                amount: 400,
                config: polymesh_dart::LegConfig {
                    visibility: polymesh_dart::PartyVisibility::NoVisibility,
                    ..Default::default()
                },
                public_enc_keys: vec![],
            })
            .encrypt_and_prove(&mut OsRng, ledger.asset_tree())
            .expect("settlement proof");
        let leg_ref = LegRef::new(proof.settlement_ref(), 0);
        let leg_enc = proof.legs[0].leg_enc().clone();
        let check = LegCheck {
            asset_id: asset.asset_id,
            amount: Some(400),
        };

        let mut sender = AccountAssetState::new(issuer.state.clone());
        let path = ledger.account_path(issuer.leaf_index);
        let send = sender
            .sender_affirmation(&issuer.keys, &path, &leg_ref, &leg_enc, check, &[])
            .expect("sender affirmation proof");
        ledger
            .verify_sender_affirmation(&send, &leg_enc)
            .expect("sender affirmation verifies");

        let mut receiver = AccountAssetState::new(investor.state.clone());
        let path = ledger.account_path(investor.leaf_index);
        let receive = receiver
            .receiver_affirmation(&investor.keys, &path, &leg_ref, &leg_enc, check, &[])
            .expect("receiver affirmation proof");
        ledger
            .verify_receiver_affirmation(&receive, &leg_enc)
            .expect("receiver affirmation verifies");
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
            .commit_pending_state(leaf_index, &send.account_state_commitment())
            .expect("commit the sent state");
        assert_eq!(sender.inner.current_state.balance, 600);
        assert_eq!(sender.counter().expect("counter"), 0);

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
            .commit_pending_state(leaf_index, &receive.account_state_commitment())
            .expect("commit the received state");
        assert_eq!(receiver.inner.current_state.balance, 400);
        assert_eq!(receiver.counter().expect("counter"), 0);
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
        assert_eq!(err.code, ErrorCode::DecryptFailed, "{}", err.message);

        let err = prepare_leg(&investor.keys, &leg_enc, wrong, &RECEIVER_AFFIRMATION)
            .expect_err("another asset");
        assert_eq!(err.code, ErrorCode::AssetMismatch);
        assert_eq!(err.message, "Settlement leg asset id does not match");

        // The sender affirmation words the mismatches its own way.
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
            assert_eq!(
                kind.mismatch.asset,
                if proof == "sender affirmation proof" {
                    SENDER_AFFIRM_MISMATCH.asset
                } else {
                    LEG_MISMATCH.asset
                },
                "{proof}"
            );
        }
    }

    /// The leg proofs build natively: a whole transfer (both affirmations, the claim and the
    /// counter update), then a sender's revert of a second leg, each proof verifying against the
    /// ledger.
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
            state
                .commit_pending_state(leaf_index, &commitment)
                .expect("commit");
        };
        let path = |ledger: &TestLedger, state: &AccountAssetState| {
            ledger.account_path(state.leaf_index().expect("a leaf"))
        };

        let p = path(&ledger, &sender);
        let proof = sender
            .sender_affirmation(&issuer.keys, &p, &leg_ref, &leg_enc, check, &[])
            .expect("sender affirmation proof");
        ledger
            .verify_sender_affirmation(&proof, &leg_enc)
            .expect("sender affirmation verifies");
        commit(&mut ledger, &mut sender, proof.account_state_commitment());

        let p = path(&ledger, &receiver);
        let proof = receiver
            .receiver_affirmation(&investor.keys, &p, &leg_ref, &leg_enc, check, &[])
            .expect("receiver affirmation proof");
        ledger
            .verify_receiver_affirmation(&proof, &leg_enc)
            .expect("receiver affirmation verifies");
        commit(&mut ledger, &mut receiver, proof.account_state_commitment());

        let p = path(&ledger, &receiver);
        let proof = receiver
            .receiver_claim(&investor.keys, &p, &leg_ref, &leg_enc, check, &[])
            .expect("receiver claim proof");
        ledger
            .verify_claim(&proof, &leg_enc)
            .expect("receiver claim verifies");
        commit(&mut ledger, &mut receiver, proof.account_state_commitment());
        assert_eq!(receiver.inner.current_state.balance, 400);
        assert_eq!(receiver.counter().expect("counter"), 0);

        let p = path(&ledger, &sender);
        let proof = sender
            .sender_counter_update(&issuer.keys, &p, &leg_ref, &leg_enc, check, &[])
            .expect("sender counter update proof");
        ledger
            .verify_counter_update(&proof, &leg_enc)
            .expect("sender counter update verifies");
        commit(&mut ledger, &mut sender, proof.account_state_commitment());
        assert_eq!(sender.inner.current_state.balance, 600);
        assert_eq!(sender.counter().expect("counter"), 0);

        // A second leg, affirmed then reverted: the amount comes back.
        let (leg_ref, leg_enc) = settle(&ledger, &issuer, &investor, &asset, 100);
        let check = LegCheck {
            asset_id: asset.asset_id,
            amount: None,
        };
        let p = path(&ledger, &sender);
        let proof = sender
            .sender_affirmation(&issuer.keys, &p, &leg_ref, &leg_enc, check, &[])
            .expect("sender affirmation proof");
        commit(&mut ledger, &mut sender, proof.account_state_commitment());
        let p = path(&ledger, &sender);
        let proof = sender
            .sender_revert_affirmation(&issuer.keys, &p, &leg_ref, &leg_enc, check, &[])
            .expect("sender revert proof");
        ledger
            .verify_sender_revert(&proof, &leg_enc)
            .expect("sender revert verifies");
        commit(&mut ledger, &mut sender, proof.account_state_commitment());
        assert_eq!(sender.inner.current_state.balance, 600);
        assert_eq!(sender.counter().expect("counter"), 0);
    }

    /// A leg whose sender and receiver are the same account settles through the leg proofs: the
    /// account affirms as the sender, then as the receiver, claims and updates its counter, each
    /// proof verifying, and its balance ends where it began.
    #[test]
    fn same_account_leg_proofs_verify() {
        let (mut ledger, asset, mut issuer, _) = setup("issuer", "investor");
        let minting = mint(&ledger, &mut issuer, 1000);
        issuer.commit(&mut ledger, &minting);
        let (leg_ref, leg_enc) = settle(&ledger, &issuer, &issuer, &asset, 400);
        let check = LegCheck {
            asset_id: asset.asset_id,
            amount: Some(400),
        };
        let mut state = AccountAssetState::new(issuer.state.clone());
        state.set_leaf_index(issuer.leaf_index);
        let keys = &issuer.keys;
        let commit = |ledger: &mut TestLedger,
                      state: &mut AccountAssetState,
                      commitment: AccountStateCommitment| {
            let leaf_index = ledger.insert_account_leaf(&commitment);
            state
                .commit_pending_state(leaf_index, &commitment)
                .expect("commit");
        };
        let path = |ledger: &TestLedger, state: &AccountAssetState| {
            ledger.account_path(state.leaf_index().expect("a leaf"))
        };

        let p = path(&ledger, &state);
        let proof = state
            .sender_affirmation(keys, &p, &leg_ref, &leg_enc, check, &[])
            .expect("sender affirmation proof");
        ledger
            .verify_sender_affirmation(&proof, &leg_enc)
            .expect("sender affirmation verifies");
        commit(&mut ledger, &mut state, proof.account_state_commitment());
        assert_eq!(state.inner.current_state.balance, 600);

        let p = path(&ledger, &state);
        let proof = state
            .receiver_affirmation(keys, &p, &leg_ref, &leg_enc, check, &[])
            .expect("receiver affirmation proof");
        ledger
            .verify_receiver_affirmation(&proof, &leg_enc)
            .expect("receiver affirmation verifies");
        commit(&mut ledger, &mut state, proof.account_state_commitment());

        let p = path(&ledger, &state);
        let proof = state
            .receiver_claim(keys, &p, &leg_ref, &leg_enc, check, &[])
            .expect("receiver claim proof");
        ledger
            .verify_claim(&proof, &leg_enc)
            .expect("receiver claim verifies");
        commit(&mut ledger, &mut state, proof.account_state_commitment());

        let p = path(&ledger, &state);
        let proof = state
            .sender_counter_update(keys, &p, &leg_ref, &leg_enc, check, &[])
            .expect("sender counter update proof");
        ledger
            .verify_counter_update(&proof, &leg_enc)
            .expect("sender counter update verifies");
        commit(&mut ledger, &mut state, proof.account_state_commitment());
        assert_eq!(state.inner.current_state.balance, 1000);
        assert_eq!(state.counter().expect("counter"), 0);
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
            .sender_affirmation(&issuer.keys, &path, &leg_ref, &leg_enc, check, &[])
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
        assert_eq!(state.counter().expect("fits"), u32::MAX);
        state.inner.current_state.counter = u64::from(u32::MAX) + 1;
        let err = state.counter().expect_err("wider than a u32");
        assert_eq!(err.code, ErrorCode::Internal);
    }

    #[test]
    fn json_has_only_public_fields() {
        let (ledger, _asset, mut holder, _) = setup("issuer", "investor");
        let state = AccountAssetState::new(holder.state.clone());
        let json: serde_json::Value =
            serde_json::from_str(&state.to_json().expect("json")).expect("valid JSON");
        assert_eq!(
            json,
            serde_json::json!({
                "assetId": 0,
                "balance": "0",
                "counter": 0,
                "leafIndex": null,
                "commitment": state.commitment().expect("commitment"),
                "nullifier": state.nullifier().expect("nullifier"),
                "hasPendingState": false,
            })
        );

        let minting = mint(&ledger, &mut holder, 1000);
        let mut state = AccountAssetState::new(holder.state.clone());
        let pending = state.to_json().expect("json");
        assert!(
            pending.ends_with(r#","hasPendingState":true}"#),
            "{pending}"
        );
        state
            .commit_pending_state(u64::MAX, &minting.account_state_commitment())
            .expect("commit");
        let text = state.to_json().expect("json");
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
        let (ledger, _asset, mut holder, _) = setup("issuer", "investor");
        let mut state = AccountAssetState::new(holder.state.clone());
        assert!(!state.has_pending_state());

        let minting = mint(&ledger, &mut holder, 1000);
        let err = state
            .commit_pending_state(5, &minting.account_state_commitment())
            .expect_err("no pending state to commit");
        assert_eq!(err.code, ErrorCode::NoPendingState);
        assert_eq!(state.leaf_index(), None);
    }

    #[test]
    fn commit_then_commit_again_throws() {
        let (ledger, _asset, mut holder, _) = setup("issuer", "investor");
        let minting = mint(&ledger, &mut holder, 1000);
        let mut state = AccountAssetState::new(holder.state.clone());
        assert!(state.has_pending_state());

        state
            .commit_pending_state(7, &minting.account_state_commitment())
            .expect("commit the minted state");
        assert_eq!(state.leaf_index(), Some(7));
        assert_eq!(state.inner.current_state.balance, 1000);
        assert!(!state.has_pending_state());

        let err = state
            .commit_pending_state(8, &minting.account_state_commitment())
            .expect_err("the pending state was already committed");
        assert_eq!(err.code, ErrorCode::NoPendingState);
        assert_eq!(state.leaf_index(), Some(7));
        assert_eq!(state.inner.current_state.balance, 1000);
    }

    /// A commitment other than the pending state's is `CommitmentMismatch`, and changes nothing.
    #[test]
    fn commit_checks_the_commitment() {
        let (ledger, _asset, mut holder, mut investor) = setup("issuer", "investor");
        let other = mint(&ledger, &mut investor, 5);
        let minting = mint(&ledger, &mut holder, 1000);
        let mut state = AccountAssetState::new(holder.state.clone());
        state.set_leaf_index(3);

        let err = state
            .commit_pending_state(7, &other.account_state_commitment())
            .expect_err("not the pending state's commitment");
        assert_eq!(err.code, ErrorCode::CommitmentMismatch);
        assert_eq!(state.leaf_index(), Some(3));
        assert_eq!(state.inner.current_state.balance, 0);
        assert_eq!(
            state.pending_commitment().expect("pending"),
            Some(dart_hex(&minting.account_state_commitment()))
        );

        state
            .commit_pending_state(7, &minting.account_state_commitment())
            .expect("the pending state's commitment");
        assert_eq!(state.inner.current_state.balance, 1000);
    }

    /// A proof that DART fails to build after it has set a new pending state leaves the pending
    /// state the account had before.
    #[test]
    fn failed_build_keeps_the_pending_state() {
        let (ledger, _asset, mut holder, other) = setup("issuer", "investor");
        let minting = mint(&ledger, &mut holder, 1000);
        let mut state = AccountAssetState::new(holder.state.clone());
        let before = state.pending_commitment().expect("pending");
        assert_eq!(before, Some(dart_hex(&minting.account_state_commitment())));

        // The path is to the other account's leaf, so DART fails once it has set the pending
        // state.
        let path = ledger.account_path(other.leaf_index);
        let err = state
            .build_proof::<NativeAssetMintingProof>("asset minting proof", |state| {
                NativeAssetMintingProof::new(&mut OsRng, &holder.keys, &DID, state, &path, 5)
            })
            .expect_err("the path isn't to this account's leaf");
        assert_eq!(err.code, ErrorCode::ProofFailed);
        assert!(
            err.message
                .starts_with("Failed to generate asset minting proof: "),
            "{}",
            err.message
        );
        assert_eq!(state.pending_commitment().expect("pending"), before);
    }

    #[test]
    fn discard_returns_whether_pending_existed() {
        let (ledger, _asset, mut holder, _) = setup("issuer", "investor");
        mint(&ledger, &mut holder, 1000);
        let mut state = AccountAssetState::new(holder.state.clone());
        state.set_leaf_index(3);

        assert!(state.discard_pending_state(), "a pending state was dropped");
        assert!(!state.has_pending_state());
        assert!(!state.discard_pending_state(), "nothing left to drop");
        assert_eq!(state.inner.current_state.balance, 0);
        assert_eq!(state.leaf_index(), Some(3));
    }

    #[test]
    fn max_leaf_index_is_an_ordinary_index() {
        let (ledger, _asset, mut holder, _) = setup("issuer", "investor");
        let minting = mint(&ledger, &mut holder, 1000);
        let mut state = AccountAssetState::new(holder.state.clone());

        state
            .commit_pending_state(u64::MAX, &minting.account_state_commitment())
            .expect("u64::MAX is just a large index");
        assert_eq!(state.leaf_index(), Some(u64::MAX));
        assert_eq!(state.inner.current_state.balance, 1000);
    }

    #[test]
    fn state_roundtrip_with_pending() {
        let (ledger, _asset, mut holder, _) = setup("issuer", "investor");
        let minting = mint(&ledger, &mut holder, 1000);
        let mut state = AccountAssetState::new(holder.state.clone());
        state.set_leaf_index(2);
        let pending = state.pending_commitment().expect("pending");
        assert!(pending.is_some());

        let mut restored = AccountAssetState::from_bytes(&state.to_bytes()).expect("round-trips");
        assert!(restored.has_pending_state());
        assert_eq!(restored.pending_commitment().expect("pending"), pending);
        assert_eq!(restored.leaf_index(), Some(2));
        assert_eq!(restored.inner.current_state.balance, 0);

        restored
            .commit_pending_state(9, &minting.account_state_commitment())
            .expect("commit the restored pending state");
        assert!(!restored.has_pending_state());
        assert_eq!(restored.inner.current_state.balance, 1000);
        assert_eq!(restored.leaf_index(), Some(9));
        assert_eq!(restored.commitment().expect("commitment"), pending.unwrap());
    }

    #[test]
    fn decoded_updates_match_the_last_and_the_instant_ones() {
        use polymesh_dart::{LegRoleKind, SettlementRef};

        let state_of = |label: &str| {
            crate::recovery::derive_initial_state(&fixed_keys(label), 1, &crate::IdentityId(DID), 0)
                .unwrap()
        };
        let (first, second) = (state_of("issuer"), state_of("investor"));
        let leg_ref = LegRef::new(SettlementRef([3u8; 32]), 0);
        let other_leg = LegRef::new(SettlementRef([3u8; 32]), 1);
        let nullifier = first.current_state.nullifier().unwrap();
        let updates = vec![
            DecodedAccountStateUpdate {
                leaf_index: 5,
                commitment: first.current_commitment().unwrap(),
                action: NativeAccountStateUpdateAction::SenderAffirmation { nullifier, leg_ref },
            },
            DecodedAccountStateUpdate {
                leaf_index: 7,
                commitment: second.current_commitment().unwrap(),
                action: NativeAccountStateUpdateAction::InstantSenderAffirmation {
                    nullifier,
                    leg_ref,
                },
            },
            DecodedAccountStateUpdate {
                leaf_index: 9,
                commitment: first.current_commitment().unwrap(),
                action: NativeAccountStateUpdateAction::InstantReceiverAffirmation {
                    nullifier,
                    leg_ref: other_leg,
                },
            },
        ];

        // The last update overall, and the last of a picked kind.
        assert_eq!(
            last_account_update(&updates, |_| true),
            Some((9, first.current_commitment().unwrap()))
        );
        assert_eq!(
            last_account_update(&updates, |action| !matches!(
                action,
                NativeAccountStateUpdateAction::InstantReceiverAffirmation { .. }
            )),
            Some((7, second.current_commitment().unwrap()))
        );
        assert_eq!(last_account_update(&[], |_| true), None);

        // Instant affirmations match by party and leg.
        assert_eq!(
            instant_account_update(&updates, LegRoleKind::Sender, &leg_ref),
            Some((7, second.current_commitment().unwrap()))
        );
        assert_eq!(
            instant_account_update(&updates, LegRoleKind::Receiver, &other_leg),
            Some((9, first.current_commitment().unwrap()))
        );
        assert_eq!(
            instant_account_update(&updates, LegRoleKind::Receiver, &leg_ref),
            None
        );
        assert_eq!(instant_party(&updates[0].action), None);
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
