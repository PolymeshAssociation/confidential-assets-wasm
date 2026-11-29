//! `proof_accessors!`: what an account state proof says about the update it makes, so a host can
//! match a proof it submitted to the chain's `AccountStateUpdated` event and to indexer rows.

use polymesh_dart::{AccountStateUpdateAction, LegRef};
use wasm_bindgen::JsValue;

use crate::convert::settlement_ref_to_js;
use crate::recovery::TransitionKind;
use crate::{WasmError, WasmResult};

/// Generates the accessors of a `#[wasm_bindgen]` proof type whose field `field` is a DART proof
/// implementing `AccountStateUpdate`, in their own `#[wasm_bindgen] impl` block:
///
/// - `nullifier(): string`: the nullifier of the state the proof spends, as
///   `AccountAssetState.nullifier()` gave it before the proof;
/// - `updatedCommitment(): string`: the commitment of the state the proof creates, as
///   `AccountAssetState.pendingCommitment()` gives it after the proof;
/// - `rootBlock(): number`: the block of the account tree root the proof is against;
/// - `legRef()`: the leg the proof is for. A leg proof, `proof_accessors!(Type, field, leg)`,
///   returns a `LegRef`, which the leg proof builders take back as their `legRef`; the minting
///   proof, `proof_accessors!(Type, field)`, which is for no leg, returns `undefined`;
/// - `updateKind(): TransitionKind`: the kind of update, as the indexer names it.
///
/// For Rust callers it also adds `leg_ref_value()` and `transition_kind()`, the native values of
/// `legRef()` and `updateKind()`.
macro_rules! proof_accessors {
    // A leg proof: `legRef()` is always a `LegRef`.
    ($ty:ident, $field:ident, leg) => {
        proof_accessors!(@common $ty, $field);

        #[::wasm_bindgen::prelude::wasm_bindgen]
        impl $ty {
            /// Gets the settlement leg this proof is for, `{ settlementRef, legId }`, in the form
            /// the leg proof builders take as their `legRef`: `settlementRef` is `0x` + the
            /// lowercase hex of the 32-byte settlement reference, and `legId` the leg's index in
            /// the settlement. It is never `undefined`: a leg proof is always for a leg.
            ///
            /// # Errors
            /// * `Internal` if the object can't be built, or if the proof's update is for no leg,
            ///   which no leg proof's is.
            #[wasm_bindgen(js_name = legRef, unchecked_return_type = "LegRef")]
            pub fn leg_ref(&self) -> Result<::wasm_bindgen::JsValue, ::wasm_bindgen::JsValue> {
                Ok($crate::proof_accessors::required_leg_ref_to_js(
                    self.leg_ref_value(),
                )?)
            }
        }
    };
    // The minting proof: `legRef()` is `undefined`.
    ($ty:ident, $field:ident) => {
        proof_accessors!(@common $ty, $field);

        #[::wasm_bindgen::prelude::wasm_bindgen]
        impl $ty {
            /// Gets the settlement leg this proof is for, which is none: `undefined`, since a
            /// minting proof is for no leg. The leg proofs' `legRef()` returns a `LegRef`
            /// `{ settlementRef, legId }`.
            ///
            /// # Errors
            /// * `Internal` if the object can't be built.
            #[wasm_bindgen(js_name = legRef, unchecked_return_type = "LegRef | undefined")]
            pub fn leg_ref(&self) -> Result<::wasm_bindgen::JsValue, ::wasm_bindgen::JsValue> {
                match self.leg_ref_value() {
                    Some(leg_ref) => Ok($crate::proof_accessors::leg_ref_to_js(&leg_ref)?),
                    None => Ok(::wasm_bindgen::JsValue::UNDEFINED),
                }
            }
        }
    };
    (@common $ty:ident, $field:ident) => {
        #[::wasm_bindgen::prelude::wasm_bindgen]
        impl $ty {
            /// Gets the nullifier of the account state this proof spends: `0x` + the lowercase
            /// hex of its SCALE encoding, the string `AccountAssetState.nullifier()` returned
            /// before the proof was built. The chain's `AccountStateUpdated` event carries it.
            #[wasm_bindgen(js_name = nullifier)]
            pub fn nullifier(&self) -> String {
                $crate::account::nullifier_hex_of(&::polymesh_dart::AccountStateUpdate::nullifier(
                    &self.$field,
                ))
            }

            /// Gets the commitment of the account state this proof creates: the leaf the chain
            /// inserts if the transaction succeeds, as `0x` + the lowercase hex of its SCALE
            /// encoding. It is the string `AccountAssetState.pendingCommitment()` returns after
            /// the proof was built.
            #[wasm_bindgen(js_name = updatedCommitment)]
            pub fn updated_commitment(&self) -> String {
                $crate::account::commitment_hex_of(
                    &::polymesh_dart::AccountStateUpdate::account_state_commitment(&self.$field),
                )
            }

            /// Gets the block number of the account curve tree root the proof was built against.
            #[wasm_bindgen(js_name = rootBlock)]
            pub fn root_block(&self) -> u32 {
                // A `u32`, not `BlockNumber`: were DART's block number to widen to a `u64`, this
                // fails to compile instead of silently returning a `bigint`.
                ::polymesh_dart::AccountStateUpdate::root_block(&self.$field)
            }

            /// Gets the kind of account state update this proof makes, as the indexer's
            /// `ConfidentialAccountStateUpdateKind` names it, the `kind` that
            /// `AccountAssetState.applyObservedTransition` takes.
            ///
            /// # Errors
            /// * `Internal` if the proof's update is not a transition, which no proof type with
            ///   this method makes.
            #[wasm_bindgen(js_name = updateKind, unchecked_return_type = "TransitionKind")]
            pub fn update_kind(&self) -> Result<::wasm_bindgen::JsValue, ::wasm_bindgen::JsValue> {
                Ok(::wasm_bindgen::JsValue::from_str(
                    self.transition_kind()?.as_str(),
                ))
            }
        }

        impl $ty {
            /// The leg of `legRef()`, for Rust callers.
            pub(crate) fn leg_ref_value(&self) -> Option<::polymesh_dart::LegRef> {
                $crate::proof_accessors::action_leg_ref(
                    &::polymesh_dart::AccountStateUpdate::update_action(&self.$field),
                )
            }

            /// The kind of `updateKind()`, for Rust callers.
            pub(crate) fn transition_kind(
                &self,
            ) -> $crate::WasmResult<$crate::recovery::TransitionKind> {
                $crate::proof_accessors::transition_kind(
                    &::polymesh_dart::AccountStateUpdate::update_action(&self.$field),
                )
            }
        }
    };
}

/// The `TransitionKind` of an update action: the kind of the same name. An account asset
/// registration creates a state rather than changing one, so it is no kind: `Internal`, since no
/// proof with accessors makes one.
pub(crate) fn transition_kind(action: &AccountStateUpdateAction) -> WasmResult<TransitionKind> {
    use AccountStateUpdateAction as A;
    // No wildcard arm: a new DART action fails to compile here until it is mapped.
    Ok(match action {
        A::AccountAssetRegistration { .. } => {
            return Err(WasmError::internal(
                "An account asset registration is not an account state transition",
            ))
        }
        A::AssetMinting { .. } => TransitionKind::AssetMinting,
        A::SenderAffirmation { .. } => TransitionKind::SenderAffirmation,
        A::ReceiverAffirmation { .. } => TransitionKind::ReceiverAffirmation,
        A::SenderUpdateCounter { .. } => TransitionKind::SenderUpdateCounter,
        A::ReceiverClaim { .. } => TransitionKind::ReceiverClaim,
        A::SenderRevertAffirmation { .. } => TransitionKind::SenderRevertAffirmation,
        A::ReceiverRevertAffirmation { .. } => TransitionKind::ReceiverRevertAffirmation,
        A::InstantSenderAffirmation { .. } => TransitionKind::InstantSenderAffirmation,
        A::InstantReceiverAffirmation { .. } => TransitionKind::InstantReceiverAffirmation,
    })
}

/// The leg an update action is for: `None` for a registration or a minting.
pub(crate) fn action_leg_ref(action: &AccountStateUpdateAction) -> Option<LegRef> {
    use AccountStateUpdateAction as A;
    match action {
        A::AccountAssetRegistration { .. } | A::AssetMinting { .. } => None,
        A::SenderAffirmation { leg_ref, .. }
        | A::ReceiverAffirmation { leg_ref, .. }
        | A::SenderUpdateCounter { leg_ref, .. }
        | A::ReceiverClaim { leg_ref, .. }
        | A::SenderRevertAffirmation { leg_ref, .. }
        | A::ReceiverRevertAffirmation { leg_ref, .. }
        | A::InstantSenderAffirmation { leg_ref, .. }
        | A::InstantReceiverAffirmation { leg_ref, .. } => Some(*leg_ref),
    }
}

/// A leg proof's leg as the TypeScript `LegRef`, as [`leg_ref_to_js`] builds it; `Internal` if
/// the proof's update has no leg, which no leg proof's has.
pub(crate) fn required_leg_ref_to_js(leg_ref: Option<LegRef>) -> WasmResult<JsValue> {
    let leg_ref =
        leg_ref.ok_or_else(|| WasmError::internal("The leg proof's update is for no leg"))?;
    leg_ref_to_js(&leg_ref)
}

/// A leg reference as the TypeScript `LegRef`, `{ settlementRef, legId }`.
pub(crate) fn leg_ref_to_js(leg_ref: &LegRef) -> WasmResult<JsValue> {
    let object = js_sys::Object::new();
    // `u32::from`: were DART's leg ID to widen to a `u64`, this fails to compile instead of
    // silently making `legId` a `bigint`.
    let fields = [
        ("settlementRef", settlement_ref_to_js(&leg_ref.settlement)),
        ("legId", JsValue::from(u32::from(leg_ref.leg_id))),
    ];
    for (name, value) in fields {
        js_sys::Reflect::set(&object, &JsValue::from_str(name), &value).map_err(|_| {
            WasmError::internal(format!("Failed to set the leg reference's {}", name))
        })?;
    }
    Ok(object.into())
}

#[cfg(test)]
mod tests {
    use crate::LegCheck;
    use polymesh_dart::{
        AccountStateUpdate, AccountStateUpdateAction, LegRef,
        ReceiverAffirmationProof as NativeReceiverAffirmationProof,
        ReceiverClaimProof as NativeReceiverClaimProof,
        ReceiverRevertAffirmationProof as NativeReceiverRevertAffirmationProof,
        SenderAffirmationProof as NativeSenderAffirmationProof,
        SenderCounterUpdateProof as NativeSenderCounterUpdateProof,
        SenderRevertAffirmationProof as NativeSenderRevertAffirmationProof, SettlementRef,
    };

    use super::*;
    use crate::error::ErrorCode;
    use crate::recovery::TransitionKind;
    use crate::test_support::{mint, settle, setup, Holder};
    use crate::{
        AccountAssetState, AssetMintingProof, InstantReceiverAffirmationProof,
        InstantSenderAffirmationProof, ReceiverAffirmationProof, ReceiverClaimProof,
        ReceiverRevertAffirmationProof, SenderAffirmationProof, SenderCounterUpdateProof,
        SenderRevertAffirmationProof,
    };

    /// The current state's nullifier, as `AccountAssetState.nullifier()` gives it.
    fn nullifier_of(holder: &Holder) -> String {
        AccountAssetState::new(holder.state.clone())
            .nullifier_hex()
            .expect("nullifier")
    }

    /// The pending state's commitment, as `AccountAssetState.pendingCommitment()` gives it.
    fn pending_of(holder: &Holder) -> String {
        AccountAssetState::new(holder.state.clone())
            .pending_commitment_hex()
            .expect("commitment")
            .expect("the proof left a pending state")
    }

    /// Checks the accessors of `$proof` (a binding proof type) against the holder's state: the
    /// nullifier the state had before the proof, the pending commitment it has after, the
    /// ledger's block, the leg and the kind. Then commits the proof.
    macro_rules! check {
        ($ledger:expr, $holder:expr, $before:expr, $proof:expr, $leg_ref:expr, $kind:expr) => {{
            let proof = $proof;
            assert_eq!(proof.nullifier(), $before, "{:?}", $kind);
            assert_eq!(
                proof.updated_commitment(),
                pending_of(&$holder),
                "{:?}",
                $kind
            );
            assert_eq!(proof.root_block(), $ledger.block_number(), "{:?}", $kind);
            assert_eq!(proof.leg_ref_value(), $leg_ref, "{:?}", $kind);
            assert_eq!(proof.transition_kind().expect("a kind"), $kind);
            $holder.commit(&mut $ledger, &proof.inner);
        }};
    }

    #[test]
    fn accessors_match_state() {
        let mut rng = rand::rngs::OsRng;
        let (mut ledger, asset, mut issuer, mut investor) = setup("issuer", "investor");

        let before = nullifier_of(&issuer);
        let minting = AssetMintingProof {
            inner: mint(&ledger, &mut issuer, 1000),
        };
        check!(
            ledger,
            issuer,
            before,
            minting,
            None,
            TransitionKind::AssetMinting
        );

        // Leg 1: affirm both sides, claim, then update the sender's counter.
        let (leg_ref, leg_enc) = settle(&ledger, &issuer, &investor, &asset, 400);
        let before = nullifier_of(&issuer);
        let path = ledger.account_path(issuer.leaf_index);
        let inner = NativeSenderAffirmationProof::<()>::new(
            &mut rng,
            &issuer.keys,
            &leg_ref,
            400,
            &leg_enc,
            &mut issuer.state,
            &path,
        )
        .expect("sender affirmation proof");
        check!(
            ledger,
            issuer,
            before,
            SenderAffirmationProof { inner },
            Some(leg_ref),
            TransitionKind::SenderAffirmation
        );

        let before = nullifier_of(&investor);
        let path = ledger.account_path(investor.leaf_index);
        let inner = NativeReceiverAffirmationProof::<()>::new(
            &mut rng,
            &investor.keys,
            &leg_ref,
            &leg_enc,
            400,
            &mut investor.state,
            &path,
        )
        .expect("receiver affirmation proof");
        check!(
            ledger,
            investor,
            before,
            ReceiverAffirmationProof { inner },
            Some(leg_ref),
            TransitionKind::ReceiverAffirmation
        );

        let before = nullifier_of(&investor);
        let path = ledger.account_path(investor.leaf_index);
        let inner = NativeReceiverClaimProof::<()>::new(
            &mut rng,
            &investor.keys,
            &leg_ref,
            400,
            &leg_enc,
            &mut investor.state,
            &path,
        )
        .expect("claim proof");
        check!(
            ledger,
            investor,
            before,
            ReceiverClaimProof { inner },
            Some(leg_ref),
            TransitionKind::ReceiverClaim
        );

        let before = nullifier_of(&issuer);
        let path = ledger.account_path(issuer.leaf_index);
        let inner = NativeSenderCounterUpdateProof::<()>::new(
            &mut rng,
            &issuer.keys,
            &leg_ref,
            &leg_enc,
            400,
            &mut issuer.state,
            &path,
        )
        .expect("counter update proof");
        check!(
            ledger,
            issuer,
            before,
            SenderCounterUpdateProof { inner },
            Some(leg_ref),
            TransitionKind::SenderUpdateCounter
        );

        // Leg 2: both sides affirm, then both revert.
        let (leg_ref, leg_enc) = settle(&ledger, &issuer, &investor, &asset, 100);
        let path = ledger.account_path(issuer.leaf_index);
        let affirm = NativeSenderAffirmationProof::<()>::new(
            &mut rng,
            &issuer.keys,
            &leg_ref,
            100,
            &leg_enc,
            &mut issuer.state,
            &path,
        )
        .expect("sender affirmation proof");
        issuer.commit(&mut ledger, &affirm);
        let path = ledger.account_path(investor.leaf_index);
        let affirm = NativeReceiverAffirmationProof::<()>::new(
            &mut rng,
            &investor.keys,
            &leg_ref,
            &leg_enc,
            100,
            &mut investor.state,
            &path,
        )
        .expect("receiver affirmation proof");
        investor.commit(&mut ledger, &affirm);

        let before = nullifier_of(&issuer);
        let path = ledger.account_path(issuer.leaf_index);
        let inner = NativeSenderRevertAffirmationProof::<()>::new(
            &mut rng,
            &issuer.keys,
            &leg_ref,
            100,
            &leg_enc,
            &mut issuer.state,
            &path,
        )
        .expect("sender revert proof");
        check!(
            ledger,
            issuer,
            before,
            SenderRevertAffirmationProof { inner },
            Some(leg_ref),
            TransitionKind::SenderRevertAffirmation
        );

        let before = nullifier_of(&investor);
        let path = ledger.account_path(investor.leaf_index);
        let inner = NativeReceiverRevertAffirmationProof::<()>::new(
            &mut rng,
            &investor.keys,
            &leg_ref,
            &leg_enc,
            100,
            &mut investor.state,
            &path,
        )
        .expect("receiver revert proof");
        check!(
            ledger,
            investor,
            before,
            ReceiverRevertAffirmationProof { inner },
            Some(leg_ref),
            TransitionKind::ReceiverRevertAffirmation
        );

        // Leg 3: both sides affirm instantly. Proof-level only: the chain allows one instant
        // party per settlement (the last pending affirmation), but each proof is valid alone.
        let (leg_ref, leg_enc) = settle(&ledger, &issuer, &investor, &asset, 50);
        let before = nullifier_of(&issuer);
        let path = ledger.account_path(issuer.leaf_index);
        let mut state = AccountAssetState::new(issuer.state.clone());
        let inner = state
            .instant_sender_affirmation(
                &issuer.keys,
                &path,
                &leg_ref,
                &leg_enc,
                LegCheck {
                    asset_id: asset.asset_id,
                    amount: None,
                },
                &[],
            )
            .expect("instant sender affirmation proof");
        issuer.state = state.inner;
        check!(
            ledger,
            issuer,
            before,
            InstantSenderAffirmationProof { inner },
            Some(leg_ref),
            TransitionKind::InstantSenderAffirmation
        );

        let before = nullifier_of(&investor);
        let path = ledger.account_path(investor.leaf_index);
        let mut state = AccountAssetState::new(investor.state.clone());
        let inner = state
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
        investor.state = state.inner;
        check!(
            ledger,
            investor,
            before,
            InstantReceiverAffirmationProof { inner },
            Some(leg_ref),
            TransitionKind::InstantReceiverAffirmation
        );
        assert_eq!(issuer.state.current_state.balance, 550);
        assert_eq!(investor.state.current_state.balance, 450);
    }

    /// Every update action but a registration maps to the `TransitionKind` of the same name, and
    /// the mapping reaches every kind once.
    #[test]
    fn update_kind_names_match_transition_kind() {
        let (ledger, _asset, mut holder, _) = setup("issuer", "investor");
        let minting = mint(&ledger, &mut holder, 1);
        let nullifier = minting.nullifier();
        let leg_ref = LegRef::new(SettlementRef([9; 32]), 3);
        let actions = [
            minting.update_action(),
            AccountStateUpdateAction::SenderAffirmation { nullifier, leg_ref },
            AccountStateUpdateAction::ReceiverAffirmation { nullifier, leg_ref },
            AccountStateUpdateAction::SenderUpdateCounter { nullifier, leg_ref },
            AccountStateUpdateAction::ReceiverClaim { nullifier, leg_ref },
            AccountStateUpdateAction::SenderRevertAffirmation { nullifier, leg_ref },
            AccountStateUpdateAction::ReceiverRevertAffirmation { nullifier, leg_ref },
            AccountStateUpdateAction::InstantSenderAffirmation { nullifier, leg_ref },
            AccountStateUpdateAction::InstantReceiverAffirmation { nullifier, leg_ref },
        ];
        let kinds: Vec<TransitionKind> = actions
            .iter()
            .map(|action| {
                let kind = transition_kind(action).expect("a transition");
                let name = format!("{:?}", action);
                assert!(
                    name.starts_with(&format!("{} {{", kind.as_str())),
                    "{name} is not {kind}"
                );
                kind
            })
            .collect();
        assert_eq!(kinds, TransitionKind::ALL);

        // Only minting has no leg.
        assert_eq!(action_leg_ref(&actions[0]), None);
        for action in &actions[1..] {
            assert_eq!(action_leg_ref(action), Some(leg_ref), "{action:?}");
        }

        // A registration isn't a transition: it is an internal error, not a panic.
        let registration = AccountStateUpdateAction::AccountAssetRegistration {
            account: holder.keys.public_keys().acct,
            asset_id: 0,
            counter: 0,
        };
        let err = transition_kind(&registration).expect_err("not a transition");
        assert_eq!(err.code, ErrorCode::Internal);
        assert_eq!(action_leg_ref(&registration), None);
    }

    /// A leg proof whose update had no leg would get an `Internal` error from `legRef()`, not
    /// `undefined` (which its `.d.ts` type, `LegRef`, doesn't allow) or a panic.
    #[test]
    fn required_leg_ref_without_a_leg_is_internal() {
        let err = required_leg_ref_to_js(None).expect_err("no leg");
        assert_eq!(err.code, ErrorCode::Internal);
        assert_eq!(err.message, "The leg proof's update is for no leg");
    }
}
