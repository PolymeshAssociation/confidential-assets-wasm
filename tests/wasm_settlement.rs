//! The settlement leg proof builders of `AccountAssetState`, and the accessors of the account
//! state proofs, through the bindings.
//!
//! The receiver's state, path and leg come from the fixtures in `tests/fixtures/receiver/`,
//! written from a seeded RNG by the native `dump_receiver_fixtures` test in
//! `src/test_support/fixtures.rs` (see there to regenerate them): the receiver, account 1 of
//! `issuer_mnemonic.txt`, has affirmed leg 0 of a settlement of 250 of asset 0, so its counter
//! is 1.
//!
//! The sender's come from `tests/fixtures/sender/`, written the same way by
//! `dump_sender_fixtures`: the sender, account 0, has 1000 of asset 0 and a leg of 250 to account
//! 1 that nobody has affirmed, so its counter is 0.
//!
//! The affirmed sender's come from `tests/fixtures/sender_affirmed/`, written the same way by
//! `dump_sender_affirmed_fixtures`: the sender, account 0, minted 1000 of asset 0 and affirmed a
//! leg of 250 to account 1, so its balance is 750 and its counter is 1. The leg's asset has one
//! mediator, account 2. These fixtures build what finishes a sender's leg (the counter update or
//! the revert) and the mediator's affirmation.
//!
//! The proof accessors' test also builds a minting proof from `issuer_state.hex` and
//! `account_path.hex`, written by `dump_fixtures`.

use polymesh_dart_wasm::*;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_test::*;

/// The asset and the amount of the fixture legs.
const ASSET_ID: u32 = 0;
const AMOUNT: u64 = 250;

/// A fixture file of `tests/fixtures/`, without its trailing newline.
macro_rules! fixture {
    ($name:literal) => {
        include_str!(concat!("fixtures/", $name)).trim()
    };
}

/// The `code` and `message` of a thrown `DartWasmError`.
fn code_and_message(err: JsValue) -> (String, String) {
    let err: js_sys::Error = err.dyn_into().expect("errors are Error objects");
    assert_eq!(String::from(err.name()), "DartWasmError");
    let code = js_sys::Reflect::get(&err, &JsValue::from_str("code"))
        .unwrap()
        .as_string()
        .expect("code is a string");
    (code, String::from(err.message()))
}

fn bigint(n: u64) -> JsValue {
    js_sys::BigInt::from(n).into()
}

fn amount(n: u64) -> Option<BalanceLike> {
    Some(bigint(n).unchecked_into())
}

/// Account `account` of the fixture mnemonic: 0 is the leg's sender, 1 its receiver, and 2 the
/// mediator of the `sender_affirmed/` leg.
fn keys(account: u32) -> AccountKeys {
    MasterSeed::from_mnemonic(fixture!("issuer_mnemonic.txt").to_string(), None)
        .unwrap()
        .derive_account_keys(JsValue::from(account))
        .unwrap()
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

fn settlement_ref() -> BytesLike {
    JsValue::from_str(fixture!("receiver/settlement_ref.hex")).unchecked_into()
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

fn sender_settlement_ref() -> BytesLike {
    JsValue::from_str(fixture!("sender/settlement_ref.hex")).unchecked_into()
}

fn affirmed_state() -> AccountAssetState {
    let bytes = hex::decode(&fixture!("sender_affirmed/state.hex")[2..]).unwrap();
    AccountAssetState::from_bytes(&bytes).unwrap()
}

fn affirmed_path() -> AccountLeafPathAndRoot {
    AccountLeafPathAndRoot::from_hex(fixture!("sender_affirmed/path.hex")).unwrap()
}

fn affirmed_leg() -> SettlementLegEncrypted {
    SettlementLegEncrypted::from_hex(fixture!("sender_affirmed/leg.hex")).unwrap()
}

fn affirmed_settlement_ref() -> BytesLike {
    JsValue::from_str(fixture!("sender_affirmed/settlement_ref.hex")).unchecked_into()
}

/// Checks the codec of `$proof`, a `$ty`: exact round trips through bytes and hex, lowercase
/// `0x` hex, and trailing bytes rejected.
macro_rules! assert_codec {
    ($ty:ident, $proof:expr) => {{
        let proof: &$ty = $proof;
        let bytes = proof.to_bytes();
        assert_eq!($ty::from_bytes(&bytes).unwrap().to_bytes(), bytes);
        let hex = proof.to_hex();
        assert_eq!(hex, format!("0x{}", hex::encode(&bytes)));
        assert_eq!($ty::from_hex(&hex).unwrap().to_hex(), hex);
        let err = $ty::from_hex(&format!("{hex}00")).err().unwrap();
        assert_eq!(code_and_message(err).0, "TrailingBytes");
    }};
}

#[wasm_bindgen_test]
fn receiver_revert_binding_smoke() {
    let mut state = receiver_state();
    assert_eq!(state.counter().unwrap(), 1);
    let leaf_index = state.leaf_index().unwrap();

    let proof: ReceiverRevertAffirmationProof = state
        .receiver_revert_proof(
            &keys(1),
            &receiver_path(),
            settlement_ref(),
            JsValue::from(0),
            &leg(),
            JsValue::from(ASSET_ID),
            amount(AMOUNT),
        )
        .unwrap();
    assert!(state.has_pending_state());
    assert_codec!(ReceiverRevertAffirmationProof, &proof);

    // After the revert, the counter is back to 0 and the balance is unchanged.
    state.commit_pending_state(leaf_index + 1).unwrap();
    assert_eq!(state.counter().unwrap(), 0);
    assert_eq!(state.balance(), bigint(0));

    // There is no affirmation left to revert.
    let err = state
        .receiver_revert_proof(
            &keys(1),
            &receiver_path(),
            settlement_ref(),
            JsValue::from(0),
            &leg(),
            JsValue::from(ASSET_ID),
            None,
        )
        .err()
        .unwrap();
    let (code, message) = code_and_message(err);
    assert_eq!(code, "ProofFailed");
    assert!(
        message.starts_with("Failed to generate receiver revert proof:"),
        "{message}"
    );
    assert!(!state.has_pending_state(), "the failed proof left no state");
}

/// A leg proof builder of `AccountAssetState`, with leg ID 0, its proof dropped.
type Build = fn(
    &mut AccountAssetState,
    &AccountKeys,
    &AccountLeafPathAndRoot,
    BytesLike,
    &SettlementLegEncrypted,
    u32,
    Option<BalanceLike>,
) -> Result<(), JsValue>;

/// Fixture accounts and values of one side of a leg: the party's account, a state, path, leg and
/// settlement reference to build its proofs from.
struct Side {
    account: u32,
    state: fn() -> AccountAssetState,
    path: fn() -> AccountLeafPathAndRoot,
    leg: fn() -> SettlementLegEncrypted,
    settlement_ref: fn() -> BytesLike,
}

const RECEIVER: Side = Side {
    account: 1,
    state: receiver_state,
    path: receiver_path,
    leg,
    settlement_ref,
};

const SENDER: Side = Side {
    account: 0,
    state: sender_state,
    path: sender_path,
    leg: sender_leg,
    settlement_ref: sender_settlement_ref,
};

/// `build` rejects bad arguments as its twin does: the same code and message, in the same order,
/// with no proof started.
fn assert_checks_like(side: &Side, build: Build, twin: Build) {
    let good_ref = || JsValue::from((side.settlement_ref)());
    let bad_ref = || JsValue::from_str("0x1234");
    let bad_amount = || Some(JsValue::from_str("abc"));
    let wrong_amount = || Some(bigint(AMOUNT + 1));
    // The other account of the leg can't decrypt it in this side's role.
    let other = 1 - side.account;
    // (keys account, settlement ref, asset, amount, expected code), each case failing one check
    // later than the one before.
    let cases = [
        (
            side.account,
            bad_ref(),
            ASSET_ID + 1,
            bad_amount(),
            "InvalidInput",
        ),
        (
            other,
            good_ref(),
            ASSET_ID + 1,
            bad_amount(),
            "DecryptFailed",
        ),
        (
            side.account,
            good_ref(),
            ASSET_ID + 1,
            bad_amount(),
            "AssetMismatch",
        ),
        (
            side.account,
            good_ref(),
            ASSET_ID,
            bad_amount(),
            "InvalidInput",
        ),
        (
            side.account,
            good_ref(),
            ASSET_ID,
            wrong_amount(),
            "AmountMismatch",
        ),
    ];
    for (account, settlement_ref, asset_id, amount, expected) in cases {
        let mut state = (side.state)();
        let run = |build: Build, state: &mut AccountAssetState| {
            let err = build(
                state,
                &keys(account),
                &(side.path)(),
                settlement_ref.clone().unchecked_into(),
                &(side.leg)(),
                asset_id,
                amount.clone().map(JsCast::unchecked_into),
            )
            .err()
            .unwrap();
            code_and_message(err)
        };
        let built = run(build, &mut state);
        assert_eq!(built.0, expected, "{built:?}");
        assert_eq!(built, run(twin, &mut state));
        assert!(
            !state.has_pending_state(),
            "{expected}: no proof was started"
        );
    }
}

/// `receiverRevertProof` rejects bad arguments as `receiverAffirmProof` does.
#[wasm_bindgen_test]
fn receiver_revert_checks_like_receiver_affirm() {
    assert_checks_like(
        &RECEIVER,
        |s, k, p, r, l, a, m| {
            s.receiver_revert_proof(k, p, r, JsValue::from(0), l, JsValue::from(a), m)
                .map(drop)
        },
        |s, k, p, r, l, a, m| {
            s.receiver_affirm_proof(k, p, r, JsValue::from(0), l, JsValue::from(a), m)
                .map(drop)
        },
    );
}

/// `instantReceiverAffirmProof` rejects bad arguments as `receiverAffirmProof` does.
#[wasm_bindgen_test]
fn instant_receiver_checks_like_receiver_affirm() {
    assert_checks_like(
        &RECEIVER,
        |s, k, p, r, l, a, m| {
            s.instant_receiver_affirm_proof(k, p, r, JsValue::from(0), l, JsValue::from(a), m, None)
                .map(drop)
        },
        |s, k, p, r, l, a, m| {
            s.receiver_affirm_proof(k, p, r, JsValue::from(0), l, JsValue::from(a), m)
                .map(drop)
        },
    );
}

/// `instantSenderAffirmProof` rejects bad arguments as `senderAffirmProof` does, with its
/// wording of the mismatch messages.
#[wasm_bindgen_test]
fn instant_sender_checks_like_sender_affirm() {
    assert_checks_like(
        &SENDER,
        |s, k, p, r, l, a, m| {
            s.instant_sender_affirm_proof(k, p, r, JsValue::from(0), l, JsValue::from(a), m, None)
                .map(drop)
        },
        |s, k, p, r, l, a, m| {
            s.sender_affirm_proof(k, p, r, JsValue::from(0), l, JsValue::from(a), m)
                .map(drop)
        },
    );
    // `instantSenderAffirmProof` gives `senderAffirmProof`'s frozen mismatch wording (the twin
    // check above pins that the two match).
    let mut state = sender_state();
    let err = state
        .instant_sender_affirm_proof(
            &keys(0),
            &sender_path(),
            sender_settlement_ref(),
            JsValue::from(0),
            &sender_leg(),
            JsValue::from(ASSET_ID + 1),
            None,
            None,
        )
        .err()
        .unwrap();
    assert_eq!(
        code_and_message(err),
        (
            "AssetMismatch".to_string(),
            "Settlement leg asset ID does not match".to_string()
        )
    );
    let err = state
        .instant_sender_affirm_proof(
            &keys(0),
            &sender_path(),
            sender_settlement_ref(),
            JsValue::from(0),
            &sender_leg(),
            JsValue::from(ASSET_ID),
            amount(AMOUNT + 1),
            None,
        )
        .err()
        .unwrap();
    assert_eq!(
        code_and_message(err),
        (
            "AmountMismatch".to_string(),
            "Settlement leg amount does not match provided amount".to_string()
        )
    );
}

/// The instant sender affirmation: the balance goes down by the leg amount at once, and the
/// counter is unchanged.
#[wasm_bindgen_test]
fn instant_sender_binding_smoke() {
    let mut state = sender_state();
    assert_eq!(state.balance(), bigint(1000));
    assert_eq!(state.counter().unwrap(), 0);
    let leaf_index = state.leaf_index().unwrap();

    let proof: InstantSenderAffirmationProof = state
        .instant_sender_affirm_proof(
            &keys(0),
            &sender_path(),
            sender_settlement_ref(),
            JsValue::from(0),
            &sender_leg(),
            JsValue::from(ASSET_ID),
            amount(AMOUNT),
            None,
        )
        .unwrap();
    assert!(state.has_pending_state());
    assert_codec!(InstantSenderAffirmationProof, &proof);

    state.commit_pending_state(leaf_index + 1).unwrap();
    assert_eq!(state.balance(), bigint(1000 - AMOUNT));
    assert_eq!(state.counter().unwrap(), 0);

    // The issuer fixture, the same account right after registering, has nothing to send.
    let mut empty = issuer_state();
    let err = empty
        .instant_sender_affirm_proof(
            &keys(0),
            &issuer_path(),
            sender_settlement_ref(),
            JsValue::from(0),
            &sender_leg(),
            JsValue::from(ASSET_ID),
            None,
            None,
        )
        .err()
        .unwrap();
    let (code, message) = code_and_message(err);
    assert_eq!(code, "ProofFailed");
    assert!(
        message.starts_with("Failed to generate instant sender affirmation proof:"),
        "{message}"
    );
    assert!(!empty.has_pending_state(), "the failed proof left no state");
}

/// The instant receiver affirmation: the balance goes up by the leg amount at once, and the
/// counter is unchanged.
#[wasm_bindgen_test]
fn instant_receiver_binding_smoke() {
    // Proof-level only: the receiver fixture state has already affirmed this leg, so the chain
    // would refuse this with `InvalidAffirmationStatusTransition`; the proof itself is valid.
    let mut state = receiver_state();
    assert_eq!(state.balance(), bigint(0));
    assert_eq!(state.counter().unwrap(), 1);
    let leaf_index = state.leaf_index().unwrap();

    let proof: InstantReceiverAffirmationProof = state
        .instant_receiver_affirm_proof(
            &keys(1),
            &receiver_path(),
            settlement_ref(),
            JsValue::from(0),
            &leg(),
            JsValue::from(ASSET_ID),
            amount(AMOUNT),
            None,
        )
        .unwrap();
    assert!(state.has_pending_state());
    assert_codec!(InstantReceiverAffirmationProof, &proof);

    state.commit_pending_state(leaf_index + 1).unwrap();
    assert_eq!(state.balance(), bigint(AMOUNT));
    assert_eq!(state.counter().unwrap(), 1);
}

/// The issuer, account 0 of the mnemonic, right after registering, and its path: the codec
/// fixtures `issuer_state.hex` and `account_path.hex`.
fn issuer_state() -> AccountAssetState {
    let bytes = hex::decode(&fixture!("issuer_state.hex")[2..]).unwrap();
    AccountAssetState::from_bytes(&bytes).unwrap()
}

fn issuer_path() -> AccountLeafPathAndRoot {
    AccountLeafPathAndRoot::from_hex(fixture!("account_path.hex")).unwrap()
}

/// What a proof's accessors return.
struct Accessors {
    nullifier: String,
    updated_commitment: String,
    root_block: u32,
    leg_ref: JsValue,
    update_kind: JsValue,
}

/// Calls every accessor of `$proof`.
macro_rules! accessors {
    ($proof:expr) => {{
        let proof = $proof;
        Accessors {
            nullifier: proof.nullifier(),
            updated_commitment: proof.updated_commitment(),
            root_block: proof.root_block(),
            leg_ref: proof.leg_ref().unwrap(),
            update_kind: proof.update_kind().unwrap(),
        }
    }};
}

/// A proof built in the test, with what its accessors must return.
struct Built {
    accessors: Accessors,
    /// The state's `nullifier()` before the proof.
    nullifier: String,
    /// The state's `pendingCommitment()` after the proof.
    pending: String,
    /// The path's block.
    block: u32,
    /// The leg's `(settlementRef, legId)`, or `None` for minting.
    leg_ref: Option<(String, f64)>,
    kind: &'static str,
}

/// The `{ settlementRef, legId }` of a `legRef()`, checked to have exactly those two properties.
fn leg_ref_fields(leg_ref: &JsValue) -> (String, f64) {
    let object: &js_sys::Object = leg_ref.unchecked_ref();
    let keys: Vec<String> = js_sys::Object::keys(object)
        .iter()
        .map(|k| k.as_string().unwrap())
        .collect();
    assert_eq!(keys, ["settlementRef", "legId"]);
    let get = |name: &str| js_sys::Reflect::get(leg_ref, &JsValue::from_str(name)).unwrap();
    let settlement_ref = get("settlementRef").as_string().expect("a string");
    let leg_id = get("legId").as_f64().expect("a number, not a bigint");
    (settlement_ref, leg_id)
}

/// The accessors of every account state proof type. The proofs built here are checked against
/// the state that built them: `nullifier()` is the state's `nullifier()` before the proof,
/// `updatedCommitment()` its `pendingCommitment()` after, and `rootBlock()` the path's block.
#[wasm_bindgen_test]
fn proof_accessors_match_state() {
    let receiver_ref = (fixture!("receiver/settlement_ref.hex").to_string(), 0.0);
    let mut built: Vec<Built> = vec![];

    let mut state = issuer_state();
    let before = state.nullifier().unwrap();
    let proof: AssetMintingProof = state
        .asset_minting_proof(
            &keys(0),
            &issuer_path(),
            JsValue::from_str(&format!("0x{}", "07".repeat(32))).unchecked_into(),
            amount(1000).unwrap(),
        )
        .unwrap();
    built.push(Built {
        accessors: accessors!(proof),
        nullifier: before,
        pending: state.pending_commitment().unwrap().unwrap(),
        block: issuer_path().get_block_number().unwrap(),
        leg_ref: None,
        kind: "AssetMinting",
    });

    // The receiver's proofs, each from the fixture state.
    type Accessed = fn(&mut AccountAssetState) -> Accessors;
    let receiver_proofs: [(Accessed, &str); 4] = [
        (
            |state| {
                let proof: ReceiverAffirmationProof = state
                    .receiver_affirm_proof(
                        &keys(1),
                        &receiver_path(),
                        settlement_ref(),
                        JsValue::from(0),
                        &leg(),
                        JsValue::from(ASSET_ID),
                        None,
                    )
                    .unwrap();
                accessors!(proof)
            },
            "ReceiverAffirmation",
        ),
        (
            |state| {
                let proof: ReceiverClaimProof = state
                    .receiver_claim_proof(
                        &keys(1),
                        &receiver_path(),
                        settlement_ref(),
                        JsValue::from(0),
                        &leg(),
                        JsValue::from(ASSET_ID),
                        None,
                    )
                    .unwrap();
                accessors!(proof)
            },
            "ReceiverClaim",
        ),
        (
            |state| {
                let proof: ReceiverRevertAffirmationProof = state
                    .receiver_revert_proof(
                        &keys(1),
                        &receiver_path(),
                        settlement_ref(),
                        JsValue::from(0),
                        &leg(),
                        JsValue::from(ASSET_ID),
                        None,
                    )
                    .unwrap();
                accessors!(proof)
            },
            "ReceiverRevertAffirmation",
        ),
        (
            |state| {
                // Proof-level only: the chain would refuse an instant affirmation of a leg this
                // receiver already affirmed (`InvalidAffirmationStatusTransition`).
                let proof: InstantReceiverAffirmationProof = state
                    .instant_receiver_affirm_proof(
                        &keys(1),
                        &receiver_path(),
                        settlement_ref(),
                        JsValue::from(0),
                        &leg(),
                        JsValue::from(ASSET_ID),
                        None,
                        None,
                    )
                    .unwrap();
                accessors!(proof)
            },
            "InstantReceiverAffirmation",
        ),
    ];
    for (build, kind) in receiver_proofs {
        let mut state = receiver_state();
        let before = state.nullifier().unwrap();
        let accessors = build(&mut state);
        built.push(Built {
            accessors,
            nullifier: before,
            pending: state.pending_commitment().unwrap().unwrap(),
            block: receiver_path().get_block_number().unwrap(),
            leg_ref: Some(receiver_ref.clone()),
            kind,
        });
    }

    // The sender's proofs, each from the sender fixture state.
    let sender_ref = (fixture!("sender/settlement_ref.hex").to_string(), 0.0);
    let sender_proofs: [(Accessed, &str); 2] = [
        (
            |state| {
                let proof: SenderAffirmationProof = state
                    .sender_affirm_proof(
                        &keys(0),
                        &sender_path(),
                        sender_settlement_ref(),
                        JsValue::from(0),
                        &sender_leg(),
                        JsValue::from(ASSET_ID),
                        None,
                    )
                    .unwrap();
                accessors!(proof)
            },
            "SenderAffirmation",
        ),
        (
            |state| {
                // Proof-level only: an alternative to the ordinary affirmation above, from the
                // same state; the chain would accept only one of them.
                let proof: InstantSenderAffirmationProof = state
                    .instant_sender_affirm_proof(
                        &keys(0),
                        &sender_path(),
                        sender_settlement_ref(),
                        JsValue::from(0),
                        &sender_leg(),
                        JsValue::from(ASSET_ID),
                        None,
                        None,
                    )
                    .unwrap();
                accessors!(proof)
            },
            "InstantSenderAffirmation",
        ),
    ];
    for (build, kind) in sender_proofs {
        let mut state = sender_state();
        let before = state.nullifier().unwrap();
        let accessors = build(&mut state);
        built.push(Built {
            accessors,
            nullifier: before,
            pending: state.pending_commitment().unwrap().unwrap(),
            block: sender_path().get_block_number().unwrap(),
            leg_ref: Some(sender_ref.clone()),
            kind,
        });
    }

    // What finishes the sender's leg, each from the affirmed sender fixture state.
    let affirmed_ref = (
        fixture!("sender_affirmed/settlement_ref.hex").to_string(),
        0.0,
    );
    let affirmed_proofs: [(Accessed, &str); 2] = [
        (
            |state| {
                let proof: SenderCounterUpdateProof = state
                    .sender_counter_update_proof(
                        &keys(0),
                        &affirmed_path(),
                        affirmed_settlement_ref(),
                        JsValue::from(0),
                        &affirmed_leg(),
                        JsValue::from(ASSET_ID),
                        None,
                    )
                    .unwrap();
                accessors!(proof)
            },
            "SenderUpdateCounter",
        ),
        (
            |state| {
                // Proof-level only: an alternative to the counter update above, from the same
                // state; the chain would accept only one of them.
                let proof: SenderRevertAffirmationProof = state
                    .sender_revert_proof(
                        &keys(0),
                        &affirmed_path(),
                        affirmed_settlement_ref(),
                        JsValue::from(0),
                        &affirmed_leg(),
                        JsValue::from(ASSET_ID),
                        None,
                    )
                    .unwrap();
                accessors!(proof)
            },
            "SenderRevertAffirmation",
        ),
    ];
    for (build, kind) in affirmed_proofs {
        let mut state = affirmed_state();
        let before = state.nullifier().unwrap();
        let accessors = build(&mut state);
        built.push(Built {
            accessors,
            nullifier: before,
            pending: state.pending_commitment().unwrap().unwrap(),
            block: affirmed_path().get_block_number().unwrap(),
            leg_ref: Some(affirmed_ref.clone()),
            kind,
        });
    }

    for Built {
        accessors,
        nullifier,
        pending,
        block,
        leg_ref,
        kind,
    } in built
    {
        assert_eq!(accessors.update_kind.as_string().unwrap(), kind);
        assert_eq!(accessors.nullifier, nullifier, "{kind}");
        assert_eq!(accessors.updated_commitment, pending, "{kind}");
        assert_eq!(accessors.root_block, block, "{kind}");
        match leg_ref {
            None => assert!(accessors.leg_ref.is_undefined(), "{kind}"),
            Some(leg_ref) => assert_eq!(leg_ref_fields(&accessors.leg_ref), leg_ref, "{kind}"),
        }
    }
}

/// A proof's accessors are what `applyObservedTransition` takes: `updateKind()` is its `kind` and
/// `updatedCommitment()` its `newCommitment`. Replaying them is accepted both by the state that
/// built the proof, whose pending state it then adopts and clears, and by a state with no pending
/// state, as when a host resyncs a transaction that landed after the pending state was lost.
#[wasm_bindgen_test]
fn proof_accessors_feed_apply_observed_transition() {
    let build = |state: &mut AccountAssetState| {
        state
            .receiver_revert_proof(
                &keys(1),
                &receiver_path(),
                settlement_ref(),
                JsValue::from(0),
                &leg(),
                JsValue::from(ASSET_ID),
                amount(AMOUNT),
            )
            .unwrap()
    };
    let observed = |proof: &ReceiverRevertAffirmationProof, leaf_index: u64| {
        let t = js_sys::Object::new();
        let set = |k: &str, v: &JsValue| {
            js_sys::Reflect::set(&t, &JsValue::from_str(k), v).unwrap();
        };
        set("kind", &proof.update_kind().unwrap());
        set(
            "newCommitment",
            &JsValue::from_str(&proof.updated_commitment()),
        );
        set("leafIndex", &bigint(leaf_index));
        JsValue::from(t)
    };
    let leaf_index = receiver_state().leaf_index().unwrap() + 1;

    // (a) The state still holds the proof's pending state: it is adopted and cleared.
    let mut state = receiver_state();
    let proof = build(&mut state);
    assert_eq!(
        proof.update_kind().unwrap().as_string().as_deref(),
        Some("ReceiverRevertAffirmation")
    );
    assert_eq!(
        state.pending_commitment().unwrap(),
        Some(proof.updated_commitment())
    );
    state
        .apply_observed_transition(observed(&proof, leaf_index))
        .unwrap();
    assert!(!state.has_pending_state(), "the pending state is cleared");
    assert_eq!(state.commitment().unwrap(), proof.updated_commitment());
    assert_eq!(state.leaf_index(), Some(leaf_index));
    assert_eq!(state.counter().unwrap(), 0);
    assert_eq!(state.balance(), bigint(0));

    // (b) A state with no pending state replays the same update to the same state.
    let mut fresh = receiver_state();
    assert!(!fresh.has_pending_state());
    fresh
        .apply_observed_transition(observed(&proof, leaf_index))
        .unwrap();
    assert!(!fresh.has_pending_state());
    assert_eq!(fresh.commitment().unwrap(), proof.updated_commitment());
    assert_eq!(fresh.leaf_index(), Some(leaf_index));
    assert_eq!(fresh.counter().unwrap(), 0);
    assert_eq!(fresh.to_bytes(), state.to_bytes());
}

/// The sender counter update, after the settlement executes: the counter goes back down to 0 and
/// the balance, already down by the leg amount since the affirmation, is unchanged.
#[wasm_bindgen_test]
fn sender_counter_update_binding_smoke() {
    let mut state = affirmed_state();
    assert_eq!(state.balance(), bigint(1000 - AMOUNT));
    assert_eq!(state.counter().unwrap(), 1);
    let leaf_index = state.leaf_index().unwrap();

    let proof: SenderCounterUpdateProof = state
        .sender_counter_update_proof(
            &keys(0),
            &affirmed_path(),
            affirmed_settlement_ref(),
            JsValue::from(0),
            &affirmed_leg(),
            JsValue::from(ASSET_ID),
            amount(AMOUNT),
        )
        .unwrap();
    assert!(state.has_pending_state());
    assert_codec!(SenderCounterUpdateProof, &proof);

    state.commit_pending_state(leaf_index + 1).unwrap();
    assert_eq!(state.balance(), bigint(1000 - AMOUNT));
    assert_eq!(state.counter().unwrap(), 0);
}

/// The sender revert, after the settlement is rejected: the counter goes back down to 0 and the
/// leg amount comes back to the balance.
#[wasm_bindgen_test]
fn sender_revert_binding_smoke() {
    let mut state = affirmed_state();
    let leaf_index = state.leaf_index().unwrap();

    let proof: SenderRevertAffirmationProof = state
        .sender_revert_proof(
            &keys(0),
            &affirmed_path(),
            affirmed_settlement_ref(),
            JsValue::from(0),
            &affirmed_leg(),
            JsValue::from(ASSET_ID),
            amount(AMOUNT),
        )
        .unwrap();
    assert!(state.has_pending_state());
    assert_codec!(SenderRevertAffirmationProof, &proof);

    state.commit_pending_state(leaf_index + 1).unwrap();
    assert_eq!(state.balance(), bigint(1000));
    assert_eq!(state.counter().unwrap(), 0);
}

/// The mediator's affirmation, accepting and rejecting: each proof decodes as DART's own
/// `MediatorAffirmationProof`, carries the leg reference and the decision, and verifies against
/// the leg's encryption for that mediator.
#[wasm_bindgen_test]
fn mediator_affirmation_binding_smoke() {
    use codec::Decode;

    let leg_enc = <polymesh_dart::LegEncrypted as Decode>::decode(
        &mut &hex::decode(&fixture!("sender_affirmed/leg.hex")[2..]).unwrap()[..],
    )
    .unwrap();
    let settlement_ref = hex::decode(&fixture!("sender_affirmed/settlement_ref.hex")[2..]).unwrap();
    let mediator = keys(2);
    for accept in [true, false] {
        let proof: MediatorAffirmationProof = mediator
            .mediator_affirmation_proof(
                affirmed_settlement_ref(),
                JsValue::from(0),
                &affirmed_leg(),
                JsValue::from(accept),
                JsValue::from(ASSET_ID),
                amount(AMOUNT),
                None,
            )
            .unwrap();
        assert_codec!(MediatorAffirmationProof, &proof);

        let native =
            <polymesh_dart::MediatorAffirmationProof as Decode>::decode(&mut &proof.to_bytes()[..])
                .unwrap();
        assert_eq!(native.accept, accept);
        assert_eq!(native.leg_ref.settlement.0[..], settlement_ref[..]);
        assert_eq!(native.leg_ref.leg_id, 0);
        let encryption = leg_enc.mediator_encryption(native.key_index).unwrap();
        native.verify(&encryption).expect("the proof verifies");
    }
}
