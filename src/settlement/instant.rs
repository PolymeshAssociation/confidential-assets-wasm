//! Instant settlement: a settlement bundled with every leg's affirmations, which the chain's
//! `confidentialAssets.executeInstantSettlement` creates and settles in one transaction.

use polymesh_dart::{
    Error as DartError, InstantReceiverAffirmationProof as NativeInstantReceiverAffirmationProof,
    InstantSenderAffirmationProof as NativeInstantSenderAffirmationProof,
    InstantSettlementProof as NativeInstantSettlementProof,
    InstantSettlementProofBuilder as NativeInstantSettlementProofBuilder, LegRef,
    MediatorAffirmationProof as NativeMediatorAffirmationProof,
    SettlementProof as NativeSettlementProof,
};
use wasm_bindgen::prelude::*;

use crate::convert::settlement_ref_to_js;
use crate::core::codec::hex_encode;
use crate::{
    InstantReceiverAffirmationProof, InstantSenderAffirmationProof, MediatorAffirmationProof,
    SettlementProof, WasmError, WasmResult,
};

/// Bundles a `SettlementProof` with every leg's sender, receiver and mediator affirmations into
/// an `InstantSettlementProof`, which creates and settles the settlement in one transaction
/// (`PolymeshSigner.executeInstantSettlement()`, or the
/// `confidentialAssets.executeInstantSettlement` extrinsic with Polkadot.js).
///
/// Every proof of the bundle is built for the account that signs that transaction, its
/// `submitter`: the settlement with `SettlementBuilder.build(submitter)`, each leg's instant
/// sender and receiver affirmations with `instantSenderAffirmationProof()` and
/// `instantReceiverAffirmationProof()`, and each mediator's accepting affirmation with
/// `mediatorAffirmationProof()`, each given the same `submitter`. The chain verifies them all
/// against the signing account, and refuses the bundle (`InvalidProof`) if one was built for
/// another account or without a `submitter`. The builder can't check this, as a proof doesn't
/// record its submitter: the client build's `PolymeshSigner.verifyInstantSettlement()` checks
/// the bundle for the signer before it submits it. The `submitter` is an `AccountIdLike`: the
/// account's SS58 address, such as a Polkadot.js keyring pair's `address` or
/// `PolymeshSigner.accountId()`, or its 32-byte account ID as a `Uint8Array` or hex.
///
/// A proof submitted on its own, outside a bundle, is built without a `submitter` (leave it out,
/// or pass `null` or `undefined`): the chain refuses one built with a `submitter` there too.
///
/// Each proof is placed by its own `legRef()`, so they can be added in any order, as each party
/// hands its proof over. The builder checks what it can see before anything is submitted: that
/// every proof is for a leg of this settlement, that every leg has its sender and receiver
/// affirmations, and that every mediator accepts, once.
///
/// # Example
/// ```javascript
/// const submitter = signer.accountId();
/// const settlement = settlementBuilder.build(submitter);
/// const legRef = { settlementRef: settlement.settlementRef(), legId: 0 };
/// const leg = settlement.encryptedLegs().getLeg(0);
///
/// const builder = new InstantSettlementProofBuilder(settlement);
/// builder.addSenderAffirmation(senderState.instantSenderAffirmationProof(
///   senderKeys, senderPath, legRef, leg, { assetId }, submitter));
/// builder.addReceiverAffirmation(receiverState.instantReceiverAffirmationProof(
///   receiverKeys, receiverPath, legRef, leg, { assetId }, submitter));
/// builder.addMediatorAffirmation(
///   mediatorKeys.mediatorAffirmationProof(legRef, leg, true, { assetId }, submitter));
///
/// const proof = builder.build();
/// await signer.verifyInstantSettlement(proof);
/// const result = await signer.executeInstantSettlement(proof);
/// ```
#[wasm_bindgen]
pub struct InstantSettlementProofBuilder {
    settlement: NativeSettlementProof,
    /// The affirmations added for each leg of the settlement, by leg ID.
    legs: Vec<LegAffirmations>,
}

/// The affirmations added for one leg.
#[derive(Clone, Default)]
struct LegAffirmations {
    sender: Option<NativeInstantSenderAffirmationProof>,
    receiver: Option<NativeInstantReceiverAffirmationProof>,
    mediators: Vec<NativeMediatorAffirmationProof>,
}

#[wasm_bindgen]
impl InstantSettlementProofBuilder {
    /// Starts a bundle for `settlement`, a `SettlementProof` built with the bundle's
    /// `submitter`. The builder keeps a copy: `settlement` stays usable.
    #[wasm_bindgen(constructor)]
    pub fn new(settlement: &SettlementProof) -> InstantSettlementProofBuilder {
        InstantSettlementProofBuilder {
            settlement: settlement.inner.clone(),
            legs: vec![LegAffirmations::default(); settlement.inner.legs.len()],
        }
    }

    /// Adds a leg's instant sender affirmation. The leg is the one the proof is for (its
    /// `legRef()`).
    ///
    /// # Errors
    /// * `InvalidInput` if the proof is for a leg of another settlement or one this settlement
    ///   doesn't have, or the leg's sender affirmation is already added.
    ///
    /// # Example
    /// ```javascript
    /// builder.addSenderAffirmation(senderProof);
    /// ```
    #[wasm_bindgen(js_name = addSenderAffirmation)]
    pub fn add_sender_affirmation(
        &mut self,
        proof: &InstantSenderAffirmationProof,
    ) -> WasmResult<()> {
        let (leg, entry) = self.leg_mut(&proof.inner.leg_ref)?;
        add_party(&mut entry.sender, &proof.inner, leg, "sender")
    }

    /// Adds a leg's instant receiver affirmation. The leg is the one the proof is for (its
    /// `legRef()`).
    ///
    /// # Errors
    /// * `InvalidInput` if the proof is for a leg of another settlement or one this settlement
    ///   doesn't have, or the leg's receiver affirmation is already added.
    ///
    /// # Example
    /// ```javascript
    /// builder.addReceiverAffirmation(receiverProof);
    /// ```
    #[wasm_bindgen(js_name = addReceiverAffirmation)]
    pub fn add_receiver_affirmation(
        &mut self,
        proof: &InstantReceiverAffirmationProof,
    ) -> WasmResult<()> {
        let (leg, entry) = self.leg_mut(&proof.inner.leg_ref)?;
        add_party(&mut entry.receiver, &proof.inner, leg, "receiver")
    }

    /// Adds a mediator's affirmation of a leg. The leg is the one the proof is for (its
    /// `legRef()`). An instant settlement executes at once, so every mediator must accept:
    /// `build()` refuses a rejection, and a second affirmation from the same mediator.
    ///
    /// # Errors
    /// * `InvalidInput` if the proof is for a leg of another settlement or one this settlement
    ///   doesn't have.
    ///
    /// # Example
    /// ```javascript
    /// builder.addMediatorAffirmation(
    ///   mediatorKeys.mediatorAffirmationProof(legRef, leg, true, { assetId }, submitter));
    /// ```
    #[wasm_bindgen(js_name = addMediatorAffirmation)]
    pub fn add_mediator_affirmation(&mut self, proof: &MediatorAffirmationProof) -> WasmResult<()> {
        let (_, entry) = self.leg_mut(&proof.inner.leg_ref)?;
        entry.mediators.push(proof.inner.clone());
        Ok(())
    }

    /// Builds the `InstantSettlementProof` with DART's `InstantSettlementProofBuilder`. The
    /// builder is not consumed.
    ///
    /// A leg with a hidden asset ID must have an affirmation from each of its mediators. A leg
    /// whose asset ID is revealed takes its mediators from the asset on chain, which the builder
    /// can't see: the chain refuses the bundle (`BatchedSettlementInvalidLegRefs`) unless it has
    /// one from each of them. Its mediators affirm with `revealedAssetMediatorAffirmationProof`,
    /// each at its `AssetState.mediatorIndex` in the asset's current state.
    ///
    /// # Errors
    /// * `InvalidInput` if a leg's sender or receiver affirmation isn't added, a mediator
    ///   affirmation rejects its leg or repeats a mediator's, a leg with a hidden asset ID lacks
    ///   one of its mediators' affirmations, or the bundle has more legs or mediator
    ///   affirmations than DART allows.
    /// * `DecodeFailed` if a leg of the settlement can't be decoded.
    ///
    /// # Example
    /// ```javascript
    /// const proof = builder.build();
    /// const result = await signer.executeInstantSettlement(proof);
    /// ```
    #[wasm_bindgen(js_name = build)]
    pub fn build(&self) -> WasmResult<InstantSettlementProof> {
        let mut builder = NativeInstantSettlementProofBuilder::new(self.settlement.clone());
        for (leg, entry) in self.legs.iter().enumerate() {
            let missing = |party: &str| {
                WasmError::invalid_input(format!(
                    "Leg {}'s {} affirmation is not added",
                    leg, party
                ))
            };
            let sender = entry.sender.clone().ok_or_else(|| missing("sender"))?;
            let receiver = entry.receiver.clone().ok_or_else(|| missing("receiver"))?;
            builder.add_leg(sender, receiver).map_err(bundle_error)?;
            for mediator in &entry.mediators {
                builder
                    .add_mediator_affirmation(mediator.leg_ref.leg_id, mediator.clone())
                    .map_err(bundle_error)?;
            }
        }
        Ok(InstantSettlementProof {
            inner: builder.build().map_err(bundle_error)?,
        })
    }
}

impl InstantSettlementProofBuilder {
    /// The leg ID and the affirmations of the leg `leg_ref`, if it is a leg of this settlement.
    /// Otherwise `InvalidInput`.
    fn leg_mut(&mut self, leg_ref: &LegRef) -> WasmResult<(usize, &mut LegAffirmations)> {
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

/// The error for a DART error from bundling an instant settlement. The builder places each proof
/// by its leg reference, so DART's leg count and leg reference errors can't occur: they, and any
/// error DART adds, are `Internal`.
fn bundle_error(e: DartError) -> WasmError {
    match e {
        DartError::MediatorRejected { leg_id, mediator } => WasmError::invalid_input(format!(
            "Mediator {} rejects leg {}: an instant settlement needs every mediator to accept",
            mediator, leg_id
        )),
        DartError::DuplicateMediatorAffirmation { leg_id, mediator } => {
            WasmError::invalid_input(format!(
                "Leg {} has two affirmations from mediator {}",
                leg_id, mediator
            ))
        }
        DartError::MediatorCountMismatch {
            leg_id,
            expected,
            actual,
        } => WasmError::invalid_input(format!(
            "Leg {} has {} mediators, but {} mediator affirmations are added",
            leg_id, expected, actual
        )),
        DartError::BoundedContainerSizeLimitExceeded => WasmError::invalid_input(
            "The bundle has more legs or mediator affirmations than DART allows",
        ),
        DartError::ArkworksSerializationError(_) | DartError::DecodeError => {
            WasmError::decode_failed(format!("Failed to decode a leg of the settlement: {}", e))
        }
        _ => WasmError::internal(format!("Failed to bundle the instant settlement: {}", e)),
    }
}

/// Sets a leg's `party` affirmation `slot` to `proof`, unless it is already set.
fn add_party<P: Clone>(slot: &mut Option<P>, proof: &P, leg: usize, party: &str) -> WasmResult<()> {
    if slot.is_some() {
        return Err(WasmError::invalid_input(format!(
            "Leg {}'s {} affirmation is already added",
            leg, party
        )));
    }
    *slot = Some(proof.clone());
    Ok(())
}

/// The DART proof context of a proof bundled for `submitter`: DART's
/// `non_relayer_batch_proof_context`, which the chain derives from the account that signs
/// `executeInstantSettlement` to verify every proof of the bundle. Without a `submitter` it is
/// the empty context of a proof submitted on its own.
pub(crate) fn proof_context(submitter: Option<[u8; 32]>) -> Vec<u8> {
    submitter
        .map(|account| polymesh_dart::non_relayer_batch_proof_context(&account))
        .unwrap_or_default()
}

/// A settlement bundled with every leg's sender, receiver and mediator affirmations, built by
/// `InstantSettlementProofBuilder`.
///
/// Submit it with `PolymeshSigner.executeInstantSettlement()`, or as the
/// `confidentialAssets.executeInstantSettlement` extrinsic with Polkadot.js (`proof.toHex()`),
/// signed by the account its proofs were built for.
///
/// # Example
/// ```javascript
/// const proof = builder.build();
/// await api.tx.confidentialAssets
///   .executeInstantSettlement(proof.toHex())
///   .signAndSend(submitterAccount);
/// ```
#[wasm_bindgen]
pub struct InstantSettlementProof {
    pub(crate) inner: NativeInstantSettlementProof,
}

wasm_codec!(InstantSettlementProof, inner: NativeInstantSettlementProof, "instant settlement proof");

#[wasm_bindgen]
impl InstantSettlementProof {
    /// Gets the settlement reference, as `SettlementProof.settlementRef()` gives it: `0x` + the
    /// lowercase hex of its 32 bytes.
    #[wasm_bindgen(js_name = settlementRef, unchecked_return_type = "string")]
    pub fn settlement_ref(&self) -> JsValue {
        settlement_ref_to_js(&self.inner.settlement_ref())
    }

    /// The number of legs in the settlement.
    #[wasm_bindgen(js_name = legCount)]
    pub fn leg_count(&self) -> usize {
        self.inner.leg_count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{mint, object, setup_with_mediator, Holder, TestLedger, DID};
    use crate::{
        AccountAssetState, AccountKeys, AccountLeafPathAndRoot, AccountPublicKeys,
        AssetLeafPathAndRoot, AssetState, BalanceLike, ErrorCode, LegBuilder, SettlementBuilder,
        SettlementLegEncrypted, TextOrBytes,
    };
    use polymesh_dart::AssetState as NativeAssetState;
    use wasm_bindgen::JsCast;
    use wasm_bindgen_test::*;

    const AMOUNT: u64 = 250;
    /// The account that signs the bundle, and another one.
    const SUBMITTER: [u8; 32] = [5; 32];
    const OTHER: [u8; 32] = [6; 32];

    /// The `submitter` argument of every proof: `SUBMITTER`, as bytes.
    fn submitter() -> Option<JsValue> {
        Some(js_sys::Uint8Array::from(&SUBMITTER[..]).into())
    }

    /// `SUBMITTER` as its SS58 address on Polymesh mainnet (network prefix 12).
    fn ss58_submitter() -> Option<JsValue> {
        Some(JsValue::from_str(
            "2CZVqH6a9dne1qtAWp3acnwcoqGXzbWYv2oAegnkrr67ie4f",
        ))
    }

    /// A one-leg settlement of `AMOUNT` from `sender` to `receiver`, built with the bindings'
    /// `SettlementBuilder` for `SUBMITTER`. Each `memo` gives another settlement reference.
    fn settlement_for(
        ledger: &TestLedger,
        asset: &NativeAssetState,
        sender: &Holder,
        receiver: &Holder,
        memo: &str,
    ) -> SettlementProof {
        let path = AssetLeafPathAndRoot {
            path: ledger.asset_path(asset.asset_id),
        };
        let mut builder = SettlementBuilder::new(
            JsValue::from_str(memo).unchecked_into::<TextOrBytes>(),
            JsValue::from(path.root_block()),
            &path.root().unwrap(),
        )
        .unwrap();
        builder
            .add_asset_path(JsValue::from(asset.asset_id), &path.path())
            .unwrap();
        let keys = |holder: &Holder| AccountPublicKeys::from_native(holder.keys.public_keys());
        builder.add_leg(
            &LegBuilder::new(
                &keys(sender),
                &keys(receiver),
                &AssetState {
                    inner: asset.clone(),
                },
                JsValue::from(AMOUNT).unchecked_into::<BalanceLike>(),
            )
            .unwrap(),
        );
        builder.build(submitter()).unwrap()
    }

    /// A ledger with a one-mediator asset, a sender holding `AMOUNT`, a receiver, and a one-leg
    /// settlement between them built for `SUBMITTER`.
    struct Bundle {
        ledger: TestLedger,
        asset: NativeAssetState,
        sender: Holder,
        receiver: Holder,
        mediator: AccountKeys,
        settlement: SettlementProof,
    }

    impl Bundle {
        fn new() -> Bundle {
            let (mut ledger, asset, mut sender, receiver, mediator) =
                setup_with_mediator("instant sender", "instant receiver", "instant mediator");
            let minted = mint(&ledger, &mut sender, AMOUNT);
            ledger
                .verify_minting(&minted, &DID)
                .expect("minting verifies");
            sender.commit(&mut ledger, &minted);
            let settlement = settlement_for(&ledger, &asset, &sender, &receiver, "instant");
            Bundle {
                ledger,
                asset,
                sender,
                receiver,
                mediator: AccountKeys { inner: mediator },
                settlement,
            }
        }

        /// Another settlement of the same leg, with another reference.
        fn other_settlement(&self) -> SettlementProof {
            let (sender, receiver) = (&self.sender, &self.receiver);
            settlement_for(
                &self.ledger,
                &self.asset,
                sender,
                receiver,
                "another instant",
            )
        }

        /// The `LegRef` of `settlement`'s leg `leg_id`, and its leg 0's encryption: the leg
        /// arguments of a proof of that leg (or, for any other `leg_id`, of a leg it doesn't
        /// have).
        fn leg(
            &self,
            settlement: &SettlementProof,
            leg_id: u8,
        ) -> (JsValue, SettlementLegEncrypted) {
            let leg_ref = object(&[
                ("settlementRef", settlement.settlement_ref()),
                ("legId", JsValue::from(leg_id)),
            ]);
            let leg_enc = settlement.inner.legs[0].leg_enc().clone();
            (leg_ref, SettlementLegEncrypted { inner: leg_enc })
        }

        fn check(&self) -> JsValue {
            object(&[("assetId", JsValue::from(self.asset.asset_id))])
        }

        /// The state, keys and current path of `holder`, as the bindings take them.
        fn party(
            &self,
            holder: &Holder,
        ) -> (AccountAssetState, AccountKeys, AccountLeafPathAndRoot) {
            let mut state = AccountAssetState::new(holder.state.clone());
            state.set_leaf_index(holder.leaf_index);
            (
                state,
                AccountKeys {
                    inner: holder.keys.clone(),
                },
                AccountLeafPathAndRoot {
                    path: self.ledger.account_path(holder.leaf_index),
                },
            )
        }

        /// The sender's instant affirmation of `settlement`'s leg `leg_id`, for `submitter`.
        fn sender_proof(
            &self,
            settlement: &SettlementProof,
            leg_id: u8,
            submitter: Option<JsValue>,
        ) -> InstantSenderAffirmationProof {
            let (mut state, keys, path) = self.party(&self.sender);
            let (leg_ref, leg_enc) = self.leg(settlement, leg_id);
            state
                .instant_sender_affirmation_proof(
                    &keys,
                    &path,
                    leg_ref,
                    &leg_enc,
                    self.check(),
                    submitter,
                )
                .unwrap()
        }

        /// The receiver's instant affirmation of `settlement`'s leg `leg_id`, for `submitter`.
        fn receiver_proof(
            &self,
            settlement: &SettlementProof,
            leg_id: u8,
            submitter: Option<JsValue>,
        ) -> InstantReceiverAffirmationProof {
            let (mut state, keys, path) = self.party(&self.receiver);
            let (leg_ref, leg_enc) = self.leg(settlement, leg_id);
            state
                .instant_receiver_affirmation_proof(
                    &keys,
                    &path,
                    leg_ref,
                    &leg_enc,
                    self.check(),
                    submitter,
                )
                .unwrap()
        }

        /// The mediator's affirmation (`accept`) or rejection of `settlement`'s leg `leg_id`,
        /// for `SUBMITTER`.
        fn mediator_proof(
            &self,
            settlement: &SettlementProof,
            leg_id: u8,
            accept: bool,
        ) -> MediatorAffirmationProof {
            let (leg_ref, leg_enc) = self.leg(settlement, leg_id);
            self.mediator
                .mediator_affirmation_proof(
                    leg_ref,
                    &leg_enc,
                    JsValue::from(accept),
                    self.check(),
                    submitter(),
                )
                .unwrap()
        }
    }

    /// A bundle built for `SUBMITTER` verifies as the chain verifies it when `SUBMITTER` signs,
    /// and fails for any other signer, and the proof survives its codec.
    #[wasm_bindgen_test]
    fn bundle_verifies_for_its_submitter_only() {
        let bundle = Bundle::new();
        let settlement = &bundle.settlement;
        let mut builder = InstantSettlementProofBuilder::new(settlement);
        // The parties' proofs go in any order.
        builder
            .add_mediator_affirmation(&bundle.mediator_proof(settlement, 0, true))
            .unwrap();
        // A `submitter` given as hex, or as its SS58 address, is the same account ID as its
        // bytes.
        let hex_submitter = Some(JsValue::from_str(&hex_encode(&SUBMITTER)));
        builder
            .add_receiver_affirmation(&bundle.receiver_proof(settlement, 0, hex_submitter))
            .unwrap();
        builder
            .add_sender_affirmation(&bundle.sender_proof(settlement, 0, ss58_submitter()))
            .unwrap();
        let proof = builder.build().unwrap();
        assert_eq!(
            proof.settlement_ref().as_string(),
            settlement.settlement_ref().as_string()
        );
        assert_eq!(proof.leg_count(), 1);
        let decoded = InstantSettlementProof::from_hex(&proof.to_hex()).unwrap();
        assert_eq!(decoded.inner, proof.inner);
        assert_eq!(
            InstantSettlementProof::from_bytes(&proof.to_bytes())
                .unwrap()
                .inner,
            proof.inner
        );

        let context = polymesh_dart::non_relayer_batch_proof_context;
        let ledger = &bundle.ledger;
        ledger
            .verify_instant_settlement(&proof.inner, &context(&SUBMITTER))
            .expect("the bundle verifies for its submitter");
        assert!(ledger
            .verify_instant_settlement(&proof.inner, &context(&OTHER))
            .is_err());
        assert!(ledger.verify_instant_settlement(&proof.inner, &[]).is_err());

        // Without a submitter (`null`), a proof is for submitting on its own, and verifies so.
        let standalone = bundle.receiver_proof(settlement, 0, Some(JsValue::NULL));
        let (_, leg_enc) = bundle.leg(settlement, 0);
        ledger
            .verify_instant_receiver_affirmation(&standalone.inner, &leg_enc.inner)
            .expect("a proof without a submitter verifies on its own");
    }

    /// The builder refuses what it can tell is wrong before anything is submitted, with
    /// `InvalidInput`: a proof for another leg when it is added, the rest when it builds. Each
    /// case starts from a new builder.
    #[wasm_bindgen_test]
    fn builder_refuses_incomplete_or_foreign_affirmations() {
        let bundle = Bundle::new();
        let this = &bundle.settlement;
        let other = bundle.other_settlement();
        assert_ne!(other.inner.settlement_ref(), this.inner.settlement_ref());
        let sender = bundle.sender_proof(this, 0, submitter());
        let receiver = bundle.receiver_proof(this, 0, submitter());
        let mediator = bundle.mediator_proof(this, 0, true);

        type Case<'a> = Box<dyn Fn(&mut InstantSettlementProofBuilder) -> WasmResult<()> + 'a>;
        // The affirmations a complete leg has, but `missing`, then the build.
        let build_without = |missing: &'static str| -> Case {
            let (sender, receiver, mediator) = (&sender, &receiver, &mediator);
            Box::new(move |builder| {
                if missing != "sender" {
                    builder.add_sender_affirmation(sender)?;
                }
                if missing != "receiver" {
                    builder.add_receiver_affirmation(receiver)?;
                }
                if missing != "mediator" {
                    builder.add_mediator_affirmation(mediator)?;
                }
                builder.build().map(drop)
            })
        };
        let add_sender = |proof: InstantSenderAffirmationProof| -> Case {
            Box::new(move |builder| builder.add_sender_affirmation(&proof))
        };
        let add_receiver = |proof: InstantReceiverAffirmationProof| -> Case {
            Box::new(move |builder| builder.add_receiver_affirmation(&proof))
        };
        let add_mediator = |proof: MediatorAffirmationProof| -> Case {
            Box::new(move |builder| builder.add_mediator_affirmation(&proof))
        };

        let cases: Vec<(&str, Case)> = vec![
            (
                "nothing added",
                Box::new(|builder| builder.build().map(drop)),
            ),
            ("no sender affirmation", build_without("sender")),
            ("no receiver affirmation", build_without("receiver")),
            ("no mediator affirmation", build_without("mediator")),
            (
                "another settlement's sender",
                add_sender(bundle.sender_proof(&other, 0, submitter())),
            ),
            (
                "another settlement's receiver",
                add_receiver(bundle.receiver_proof(&other, 0, submitter())),
            ),
            (
                "another settlement's mediator",
                add_mediator(bundle.mediator_proof(&other, 0, true)),
            ),
            (
                "a sender of leg 1",
                add_sender(bundle.sender_proof(this, 1, submitter())),
            ),
            (
                "a receiver of leg 1",
                add_receiver(bundle.receiver_proof(this, 1, submitter())),
            ),
            (
                "a mediator of leg 1",
                add_mediator(bundle.mediator_proof(this, 1, true)),
            ),
            (
                "a rejecting mediator",
                Box::new(|builder| {
                    builder.add_sender_affirmation(&sender)?;
                    builder.add_receiver_affirmation(&receiver)?;
                    builder.add_mediator_affirmation(&bundle.mediator_proof(this, 0, false))?;
                    builder.build().map(drop)
                }),
            ),
            (
                "the sender twice",
                Box::new(|builder| {
                    builder.add_sender_affirmation(&sender).expect("added once");
                    builder.add_sender_affirmation(&sender)
                }),
            ),
            (
                "the receiver twice",
                Box::new(|builder| {
                    builder
                        .add_receiver_affirmation(&receiver)
                        .expect("added once");
                    builder.add_receiver_affirmation(&receiver)
                }),
            ),
            (
                "the mediator twice",
                Box::new(|builder| {
                    builder.add_sender_affirmation(&sender)?;
                    builder.add_receiver_affirmation(&receiver)?;
                    builder.add_mediator_affirmation(&mediator)?;
                    builder.add_mediator_affirmation(&mediator)?;
                    builder.build().map(drop)
                }),
            ),
        ];
        for (case, refused) in &cases {
            let mut builder = InstantSettlementProofBuilder::new(this);
            let e = refused(&mut builder).expect_err(case);
            assert_eq!(e.code, ErrorCode::InvalidInput, "{}: {}", case, e);
        }
        // The same proofs make a complete bundle.
        assert!(build_without("")(&mut InstantSettlementProofBuilder::new(this)).is_ok());
    }
}
