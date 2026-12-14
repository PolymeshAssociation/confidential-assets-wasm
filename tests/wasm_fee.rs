//! Fee account bindings: registration, top-ups, batched proofs, relayer contexts and payments,
//! and the `submitter` forms of the leg proof builders.
//!
//! The fee state and paths come from the fixtures in `tests/fixtures/fee/`, written by the
//! native `dump_fee_fixtures` test in `src/test_support/fixtures.rs`: account 0 of
//! `issuer_mnemonic.txt` registered a fee account of 1000 as DID `0x07…07`, and `path_later.hex`
//! is the path to the same fee leaf at a later root block. The sender and receiver legs are the
//! `sender/` and `receiver/` fixtures, as in `wasm_settlement.rs`.

mod common;

use common::code;
use polymesh_dart_wasm::*;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_test::*;

const VALID_DID: &str = "0x0707070707070707070707070707070707070707070707070707070707070707";
const ASSET_ID: u32 = 0;
const AMOUNT: u64 = 250;

macro_rules! fixture {
    ($name:literal) => {
        include_str!(concat!("fixtures/", $name)).trim()
    };
}

fn bigint(n: u64) -> JsValue {
    js_sys::BigInt::from(n).into()
}

fn did() -> DidLike {
    JsValue::from_str(VALID_DID).unchecked_into()
}

fn keys(account: u32) -> AccountKeys {
    MasterSeed::from_mnemonic(fixture!("issuer_mnemonic.txt").to_string(), None)
        .unwrap()
        .derive_account_keys(JsValue::from(account))
        .unwrap()
}

fn fee_state() -> FeeAccountState {
    let bytes = hex::decode(&fixture!("fee/state.hex")[2..]).unwrap();
    FeeAccountState::from_bytes(&bytes).unwrap()
}

fn fee_path() -> FeeAccountLeafPathAndRoot {
    FeeAccountLeafPathAndRoot::from_hex(fixture!("fee/path.hex")).unwrap()
}

fn fee_path_later() -> FeeAccountLeafPathAndRoot {
    FeeAccountLeafPathAndRoot::from_hex(fixture!("fee/path_later.hex")).unwrap()
}

fn sender_state() -> AccountAssetState {
    let bytes = hex::decode(&fixture!("sender/state.hex")[2..]).unwrap();
    AccountAssetState::from_bytes(&bytes).unwrap()
}

fn sender_path() -> AccountLeafPathAndRoot {
    AccountLeafPathAndRoot::from_hex(fixture!("sender/path.hex")).unwrap()
}

fn sender_leg() -> SettlementLegEncrypted {
    SettlementLegEncrypted::from_hex(fixture!("sender/leg.hex")).unwrap()
}

fn receiver_state() -> AccountAssetState {
    let bytes = hex::decode(&fixture!("receiver/state.hex")[2..]).unwrap();
    AccountAssetState::from_bytes(&bytes).unwrap()
}

fn receiver_path() -> AccountLeafPathAndRoot {
    AccountLeafPathAndRoot::from_hex(fixture!("receiver/path.hex")).unwrap()
}

fn leg() -> SettlementLegEncrypted {
    SettlementLegEncrypted::from_hex(fixture!("receiver/leg.hex")).unwrap()
}

fn object(fields: &[(&str, JsValue)]) -> JsValue {
    let object = js_sys::Object::new();
    for (name, value) in fields {
        js_sys::Reflect::set(&object, &JsValue::from_str(name), value).unwrap();
    }
    object.into()
}

fn leg_ref_of(settlement_ref: &str) -> JsValue {
    object(&[
        ("settlementRef", JsValue::from_str(settlement_ref)),
        ("legId", JsValue::from(0)),
    ])
}

fn sender_leg_ref() -> JsValue {
    leg_ref_of(fixture!("sender/settlement_ref.hex"))
}

fn receiver_leg_ref() -> JsValue {
    leg_ref_of(fixture!("receiver/settlement_ref.hex"))
}

fn check(asset_id: u32, amount: Option<u64>) -> JsValue {
    object(&[
        ("assetId", JsValue::from(asset_id)),
        ("amount", amount.map_or(JsValue::UNDEFINED, bigint)),
    ])
}

#[wasm_bindgen_test]
fn fee_account_registration_round_trip() {
    let registration: FeeAccountRegistration = keys(0)
        .fee_account_registration(JsValue::from(1000u64), did())
        .unwrap();
    let proof: FeeAccountRegistrationProof = registration.proof();
    assert_eq!(proof.amount(), bigint(1000));
    assert_eq!(proof.commitment().len(), 66);
    let state: FeeAccountState = registration.fee_account_state();
    assert_eq!(state.balance(), bigint(1000));
    assert_eq!(state.commitment().unwrap(), proof.commitment());
    let decoded = FeeAccountRegistrationProof::from_hex(&proof.to_hex()).unwrap();
    assert_eq!(decoded.to_hex(), proof.to_hex());
    let decoded_bytes = FeeAccountRegistrationProof::from_bytes(&proof.to_bytes()).unwrap();
    assert_eq!(decoded_bytes.to_bytes(), proof.to_bytes());
}

#[wasm_bindgen_test]
fn fee_state_accessors_and_bytes() {
    let state = fee_state();
    assert_eq!(state.balance(), bigint(1000));
    assert_eq!(state.leaf_index(), Some(0));
    assert_eq!(state.commitment().unwrap().len(), 66);
    assert_eq!(state.nullifier().unwrap().len(), 66);
    assert_eq!(state.pending_commitment().unwrap(), None);
    assert!(!state.has_pending_state());
    let decoded = FeeAccountState::from_bytes(&state.to_bytes()).unwrap();
    assert_eq!(decoded.commitment().unwrap(), state.commitment().unwrap());
    assert_eq!(decoded.leaf_index(), state.leaf_index());
    // Account state bytes mean nothing to the fee decoder, and the reverse.
    let err = AccountAssetState::from_bytes(&state.to_bytes())
        .err()
        .unwrap();
    assert_eq!(code(err), "UnsupportedStateVersion");
    let account_state = keys(0)
        .account_asset_registration(JsValue::from(1), did(), None, None)
        .unwrap()
        .account_asset_state();
    let err = FeeAccountState::from_bytes(&account_state.to_bytes())
        .err()
        .unwrap();
    assert_eq!(code(err), "UnsupportedStateVersion");
}

#[wasm_bindgen_test]
fn fee_state_pending_state_lifecycle() {
    let mut state = fee_state();
    assert!(!state.discard_pending_state());
    let err = state
        .commit_pending_state_js(JsValue::from(1u64), JsValue::from_str("0x00"))
        .err()
        .unwrap();
    assert_eq!(code(err), "DecodeFailed");

    let batch = state
        .topup_proof(&keys(0), &fee_path(), JsValue::from(250u64), did())
        .unwrap();
    assert_eq!(batch.root_block(), fee_path().root_block());
    assert_eq!(batch.len(), 1);
    assert!(!batch.is_empty());
    let decoded = BatchedFeeAccountTopupProof::from_hex(&batch.to_hex()).unwrap();
    assert_eq!(decoded.to_hex(), batch.to_hex());
    let decoded_bytes = BatchedFeeAccountTopupProof::from_bytes(&batch.to_bytes()).unwrap();
    assert_eq!(decoded_bytes.to_bytes(), batch.to_bytes());
    assert!(state.has_pending_state());
    let pending = state.pending_commitment().unwrap().unwrap();
    // The inherent form, as Rust callers use it.
    let pending_native: polymesh_dart::FeeAccountStateCommitment =
        codec::Decode::decode(&mut &hex::decode(&pending[2..]).unwrap()[..]).unwrap();
    state.commit_pending_state(1, &pending_native).unwrap();
    assert!(!state.has_pending_state());
    assert_eq!(state.balance(), bigint(1250));
    assert_eq!(state.leaf_index(), Some(1));
}

#[wasm_bindgen_test]
fn fee_topup_merge_refuses_mixed_root_blocks() {
    let mut first_state = fee_state();
    let first = first_state
        .topup_proof(&keys(0), &fee_path(), JsValue::from(250u64), did())
        .unwrap();
    let mut later_state = fee_state();
    let later = later_state
        .topup_proof(&keys(0), &fee_path_later(), JsValue::from(250u64), did())
        .unwrap();
    assert_ne!(first.root_block(), later.root_block());

    let merged = BatchedFeeAccountTopupProof::merge(JsValue::from(vec![first.clone()])).unwrap();
    assert_eq!(merged.len(), 1);
    // Two batches at one root block merge into one.
    let mut second_state = fee_state();
    let second = second_state
        .topup_proof(&keys(0), &fee_path(), JsValue::from(250u64), did())
        .unwrap();
    let pair = js_sys::Array::new();
    pair.push(&first.clone().into());
    pair.push(&second.into());
    let merged_pair = BatchedFeeAccountTopupProof::merge(pair.into()).unwrap();
    assert_eq!(merged_pair.len(), 2);
    assert_eq!(merged_pair.root_block(), first.root_block());
    // More proofs than one batch holds don't merge.
    let many = js_sys::Array::new();
    for _ in 0..11 {
        many.push(&first.clone().into());
    }
    let err = BatchedFeeAccountTopupProof::merge(many.into())
        .err()
        .unwrap();
    assert_eq!(code(err), "InvalidInput");
    let list = js_sys::Array::new();
    list.push(&first.into());
    list.push(&later.into());
    let err = BatchedFeeAccountTopupProof::merge(list.into())
        .err()
        .unwrap();
    assert_eq!(code(err), "InvalidInput");
    let err = BatchedFeeAccountTopupProof::merge(js_sys::Array::new().into())
        .err()
        .unwrap();
    assert_eq!(code(err), "InvalidInput");
}

#[wasm_bindgen_test]
fn relayer_context_codec_round_trip() {
    let context = fee_state().relayer_context().unwrap();
    let bytes = context.to_bytes();
    assert_eq!(bytes.len(), 32);
    let decoded = RelayerContext::from_bytes(&bytes).unwrap();
    assert_eq!(decoded.to_hex(), context.to_hex());
    let decoded_hex = RelayerContext::from_hex(&context.to_hex()).unwrap();
    assert_eq!(decoded_hex.to_bytes(), bytes);
}

#[wasm_bindgen_test]
fn fee_payment_proof_paths() {
    let path = fee_path();
    let mut state = fee_state();
    let context = state.relayer_context().unwrap();
    let batch = BatchedProofsBuilder::new().build();
    let payment = state
        .fee_payment_proof(
            &keys(0),
            &path,
            &batch,
            JsValue::from(10u64),
            JsValue::NULL,
            &context,
        )
        .unwrap();
    assert_eq!(payment.amount(), bigint(10));
    assert_eq!(payment.root_block(), path.root_block());
    assert!(payment.is_broadcast());
    assert_eq!(payment.nullifier().len(), 66);
    assert_eq!(payment.updated_commitment().len(), 66);
    assert_eq!(payment.batched_proofs().len(), 0);
    assert!(payment.batched_proofs().is_empty());
    let decoded = FeePaymentWithBatchedProofs::from_hex(&payment.to_hex()).unwrap();
    assert_eq!(decoded.to_hex(), payment.to_hex());
    let decoded_bytes = FeePaymentWithBatchedProofs::from_bytes(&payment.to_bytes()).unwrap();
    assert_eq!(decoded_bytes.to_bytes(), payment.to_bytes());

    // A named relayer is not a broadcast payment.
    let mut state = fee_state();
    let context = state.relayer_context().unwrap();
    let batch = BatchedProofsBuilder::new().build();
    let relayer =
        JsValue::from_str("0x0505050505050505050505050505050505050505050505050505050505050505");
    let named = state
        .fee_payment_proof(
            &keys(0),
            &path,
            &batch,
            JsValue::from(10u64),
            relayer,
            &context,
        )
        .unwrap();
    assert!(!named.is_broadcast());

    // A top-up in between makes the old context stale.
    let mut state = fee_state();
    let stale = state.relayer_context().unwrap();
    let topup = state
        .topup_proof(&keys(0), &path, JsValue::from(1u64), did())
        .unwrap();
    let _ = topup;
    let pending = state.pending_commitment().unwrap().unwrap();
    state
        .commit_pending_state_js(JsValue::from(1u64), JsValue::from_str(&pending))
        .unwrap();
    let batch = BatchedProofsBuilder::new().build();
    let err = state
        .fee_payment_proof(
            &keys(0),
            &path,
            &batch,
            JsValue::from(10u64),
            JsValue::NULL,
            &stale,
        )
        .err()
        .unwrap();
    assert_eq!(code(err), "InvalidInput");
}

#[wasm_bindgen_test]
fn batched_proofs_builder_adds_each_proof_kind() {
    let settlement = SettlementProof::from_hex(fixture!("codec/SettlementProof.hex")).unwrap();
    let sender =
        SenderAffirmationProof::from_hex(fixture!("codec/SenderAffirmationProof.hex")).unwrap();
    let receiver =
        ReceiverAffirmationProof::from_hex(fixture!("codec/ReceiverAffirmationProof.hex")).unwrap();
    let mediator =
        MediatorAffirmationProof::from_hex(fixture!("codec/MediatorAffirmationProof.hex")).unwrap();
    let counter_update =
        SenderCounterUpdateProof::from_hex(fixture!("codec/SenderCounterUpdateProof.hex")).unwrap();
    let sender_revert =
        SenderRevertAffirmationProof::from_hex(fixture!("codec/SenderRevertAffirmationProof.hex"))
            .unwrap();
    let claim = ReceiverClaimProof::from_hex(fixture!("codec/ReceiverClaimProof.hex")).unwrap();
    let instant_settlement =
        InstantSettlementProof::from_hex(fixture!("fee/instant_settlement_proof.hex")).unwrap();
    let instant_sender =
        InstantSenderAffirmationProof::from_hex(fixture!("fee/instant_sender_proof.hex")).unwrap();
    let instant_receiver =
        InstantReceiverAffirmationProof::from_hex(fixture!("fee/instant_receiver_proof.hex"))
            .unwrap();
    let receiver_revert = receiver_state()
        .receiver_revert_affirmation_proof(
            &keys(1),
            &receiver_path(),
            receiver_leg_ref(),
            &leg(),
            check(ASSET_ID, Some(AMOUNT)),
            None,
        )
        .unwrap();

    // An instant settlement adds and builds on its own.
    let mut instant_builder = BatchedProofsBuilder::new();
    instant_builder
        .add_instant_settlement(&instant_settlement)
        .unwrap();
    assert_eq!(instant_builder.build().len(), 1);

    let mut builder = BatchedProofsBuilder::new();
    builder.add_settlement(&settlement).unwrap();
    builder.add_sender_affirmation(&sender).unwrap();
    builder.add_receiver_affirmation(&receiver).unwrap();
    builder
        .add_mediator_affirmation(&mediator, Some(JsValue::from(2)))
        .unwrap();
    builder
        .add_sender_counter_update(&counter_update, None)
        .unwrap();
    builder
        .add_sender_revert_affirmation(&sender_revert, None)
        .unwrap();
    builder
        .add_receiver_revert_affirmation(&receiver_revert, None)
        .unwrap();
    builder.add_receiver_claim(&claim, None).unwrap();
    builder
        .add_instant_sender_affirmation(&instant_sender, None)
        .unwrap();
    builder
        .add_instant_receiver_affirmation(&instant_receiver, None)
        .unwrap();
    // The batch is full at ten proofs.
    let err = builder
        .add_instant_settlement(&instant_settlement)
        .err()
        .unwrap();
    assert_eq!(code(err), "InvalidInput");
    let batch: BatchedProofs = builder.build();
    assert_eq!(batch.len(), 10);
    let decoded = BatchedProofs::from_hex(&batch.to_hex()).unwrap();
    assert_eq!(decoded.to_hex(), batch.to_hex());
    assert_eq!(decoded.len(), 10);
    let decoded_bytes = BatchedProofs::from_bytes(&batch.to_bytes()).unwrap();
    assert_eq!(decoded_bytes.to_bytes(), batch.to_bytes());
}

#[wasm_bindgen_test]
fn leg_count_is_a_u8() {
    let mediator =
        MediatorAffirmationProof::from_hex(fixture!("codec/MediatorAffirmationProof.hex")).unwrap();
    let mut builder = BatchedProofsBuilder::new();
    let err = builder
        .add_mediator_affirmation(&mediator, Some(JsValue::from(256)))
        .err()
        .unwrap();
    assert_eq!(code(err), "InvalidInput");
    let err = builder
        .add_mediator_affirmation(&mediator, Some(JsValue::from_str("1")))
        .err()
        .unwrap();
    assert_eq!(code(err), "InvalidInput");
}

#[wasm_bindgen_test]
fn submitter_accepts_a_relayer_context_an_account_and_null() {
    let context = fee_state().relayer_context().unwrap();
    let mut state = sender_state();
    let proof = state
        .sender_affirmation_proof(
            &keys(0),
            &sender_path(),
            sender_leg_ref(),
            &sender_leg(),
            check(ASSET_ID, None),
            Some(context.into()),
        )
        .unwrap();
    assert!(proof.leg_ref().is_ok());

    let mut state = sender_state();
    let account =
        JsValue::from_str("0x0505050505050505050505050505050505050505050505050505050505050505");
    state
        .sender_affirmation_proof(
            &keys(0),
            &sender_path(),
            sender_leg_ref(),
            &sender_leg(),
            check(ASSET_ID, None),
            Some(account),
        )
        .unwrap();

    let mut state = sender_state();
    state
        .sender_affirmation_proof(
            &keys(0),
            &sender_path(),
            sender_leg_ref(),
            &sender_leg(),
            check(ASSET_ID, None),
            Some(JsValue::NULL),
        )
        .unwrap();

    // A fee account state is not a submitter.
    let mut state = sender_state();
    let err = state
        .sender_affirmation_proof(
            &keys(0),
            &sender_path(),
            sender_leg_ref(),
            &sender_leg(),
            check(ASSET_ID, None),
            Some(fee_state().into()),
        )
        .err()
        .unwrap();
    assert_eq!(code(err), "InvalidInput");
}

#[wasm_bindgen_test]
fn fee_apply_observed_transition_rejects_an_unknown_kind() {
    let mut state = fee_state();
    let transition = object(&[
        ("kind", JsValue::from_str("Bogus")),
        ("amount", JsValue::from(1u64)),
        ("newCommitment", JsValue::from_str("0x00")),
        ("leafIndex", JsValue::from(1u64)),
    ]);
    let err = state.apply_observed_transition(transition).err().unwrap();
    assert_eq!(code(err), "UnknownTransitionKind");
}

#[wasm_bindgen_test]
fn fee_account_leaf_path_builder() {
    let path = fee_path();
    let mut builder = FeeAccountLeafPathBuilder::new(
        JsValue::from(0u64),
        JsValue::from(6),
        JsValue::from(path.root_block()),
    )
    .unwrap();
    assert_eq!(builder.l(), 64);
    assert_eq!(builder.m(), 1);
    assert!(!builder.node_locations().is_empty());
    assert_eq!(builder.min_leaf_index(), 0);
    assert_eq!(builder.max_leaf_index(), 64);
    assert!(builder.leaf_indices().contains(&0));

    let state = fee_state();
    builder
        .set_leaf(
            JsValue::from(0u64),
            Some(JsValue::from_str(&state.commitment().unwrap())),
        )
        .unwrap();
    builder.set_leaf(JsValue::from(0u64), None).unwrap();
    builder.set_node_at_index(JsValue::from(0), None).unwrap();

    let _ = builder.set_root(&[0u8; 32]);
    let err = builder
        .set_root_js(JsValue::from_str("0x00"))
        .err()
        .unwrap();
    assert_eq!(code(err), "DecodeFailed");
    let err = builder.build_leaf_path_with_root().err().unwrap();
    assert_eq!(code(err), "InvalidInput");

    let err = FeeAccountLeafPathBuilder::new(
        JsValue::from_str("0"),
        JsValue::from(6),
        JsValue::from(path.root_block()),
    )
    .err()
    .unwrap();
    assert_eq!(code(err), "InvalidInput");
}

#[wasm_bindgen_test]
fn fee_registration_batch() {
    let first: FeeAccountRegistration = keys(0)
        .fee_account_registration(JsValue::from(1000u64), did())
        .unwrap();
    let batch: BatchedFeeAccountRegistrationProof = first.batched_proof();
    assert_eq!(batch.len(), 1);
    assert!(!batch.is_empty());
    assert_eq!(batch.proofs()[0].to_hex(), first.proof().to_hex());
    let decoded = BatchedFeeAccountRegistrationProof::from_hex(&batch.to_hex()).unwrap();
    assert_eq!(decoded.to_hex(), batch.to_hex());
    let decoded_bytes = BatchedFeeAccountRegistrationProof::from_bytes(&batch.to_bytes()).unwrap();
    assert_eq!(decoded_bytes.to_bytes(), batch.to_bytes());

    let second: FeeAccountRegistration = keys(0)
        .fee_account_registration(JsValue::from(5u64), did())
        .unwrap();
    let second_batch = second.batched_proof();
    let pair = js_sys::Array::new();
    pair.push(&batch.clone().into());
    pair.push(&second_batch.into());
    let merged = BatchedFeeAccountRegistrationProof::merge(pair.into()).unwrap();
    assert_eq!(merged.len(), 2);

    let err = BatchedFeeAccountRegistrationProof::merge(js_sys::Array::new().into())
        .err()
        .unwrap();
    assert_eq!(code(err), "InvalidInput");
    let many = js_sys::Array::new();
    for _ in 0..11 {
        many.push(&batch.clone().into());
    }
    let err = BatchedFeeAccountRegistrationProof::merge(many.into())
        .err()
        .unwrap();
    assert_eq!(code(err), "InvalidInput");
}
