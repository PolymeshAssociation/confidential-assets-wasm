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

mod common;

use common::dart_error;
use polymesh_dart_wasm::*;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_test::*;

/// The account state commitment `hex` (as `updatedCommitment()` gives it) decoded.
fn commitment(hex: &str) -> polymesh_dart::AccountStateCommitment {
    codec::Decode::decode(&mut &hex::decode(&hex[2..]).unwrap()[..]).unwrap()
}

/// The asset and the amount of the fixture legs.
const ASSET_ID: u32 = 0;
const AMOUNT: u64 = 250;

/// A fixture file of `tests/fixtures/`, without its trailing newline.
macro_rules! fixture {
    ($name:literal) => {
        include_str!(concat!("fixtures/", $name)).trim()
    };
}

fn bigint(n: u64) -> JsValue {
    js_sys::BigInt::from(n).into()
}

fn amount(n: u64) -> Option<BalanceLike> {
    Some(bigint(n).unchecked_into())
}

/// A plain object with the properties `fields`.
fn object(fields: &[(&str, JsValue)]) -> JsValue {
    let object = js_sys::Object::new();
    for (name, value) in fields {
        js_sys::Reflect::set(&object, &JsValue::from_str(name), value).unwrap();
    }
    object.into()
}

/// The `LegRef` `{ settlementRef, legId: 0 }`.
fn leg_ref_of(settlement_ref: &str) -> JsValue {
    object(&[
        ("settlementRef", JsValue::from_str(settlement_ref)),
        ("legId", JsValue::from(0)),
    ])
}

/// The `LegCheck` `{ assetId, amount }`, `amount` as it is.
fn check_js(asset_id: u32, amount: JsValue) -> JsValue {
    object(&[("assetId", JsValue::from(asset_id)), ("amount", amount)])
}

/// The `LegCheck` `{ assetId, amount }`, `amount` a `bigint` or `undefined`.
fn check(asset_id: u32, amount: Option<u64>) -> JsValue {
    check_js(asset_id, amount.map_or(JsValue::UNDEFINED, bigint))
}

/// The encryption public key of account `account`, as its hex.
fn enc_key(account: u32) -> JsValue {
    JsValue::from_str(&keys(account).public_keys().encryption_public_key().to_hex())
}

/// The `LegCheck` of a leg of `AMOUNT` from account `sender` to account `receiver`.
fn check_parties(sender: u32, receiver: u32) -> JsValue {
    object(&[
        ("assetId", JsValue::from(ASSET_ID)),
        ("amount", bigint(AMOUNT)),
        ("sender", enc_key(sender)),
        ("receiver", enc_key(receiver)),
    ])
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

/// Leg 0 of the `receiver/` settlement, as a `LegRef`.
fn leg_ref() -> JsValue {
    leg_ref_of(fixture!("receiver/settlement_ref.hex"))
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

/// Leg 0 of the `sender/` settlement, as a `LegRef`.
fn sender_leg_ref() -> JsValue {
    leg_ref_of(fixture!("sender/settlement_ref.hex"))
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

/// Leg 0 of the `sender_affirmed/` settlement, as a `LegRef`.
fn affirmed_leg_ref() -> JsValue {
    leg_ref_of(fixture!("sender_affirmed/settlement_ref.hex"))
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
        assert_eq!(dart_error(err).0, "TrailingBytes");
    }};
}

#[wasm_bindgen_test]
fn receiver_revert_binding_smoke() {
    let mut state = receiver_state();
    assert_eq!(state.counter().unwrap(), 1);
    let leaf_index = state.leaf_index().unwrap();

    let proof: ReceiverRevertAffirmationProof = state
        .receiver_revert_affirmation_proof(
            &keys(1),
            &receiver_path(),
            leg_ref(),
            &leg(),
            check(ASSET_ID, Some(AMOUNT)),
        )
        .unwrap();
    assert!(state.has_pending_state());
    assert_codec!(ReceiverRevertAffirmationProof, &proof);

    // After the revert, the counter is back to 0 and the balance is unchanged.
    state
        .commit_pending_state_js(
            JsValue::from(leaf_index + 1),
            JsValue::from_str(&proof.updated_commitment()),
        )
        .unwrap();
    assert_eq!(state.counter().unwrap(), 0);
    assert_eq!(state.balance(), bigint(0));

    // There is no affirmation left to revert.
    let err = state
        .receiver_revert_affirmation_proof(
            &keys(1),
            &receiver_path(),
            leg_ref(),
            &leg(),
            check(ASSET_ID, None),
        )
        .err()
        .unwrap();
    let (code, message) = dart_error(err);
    assert_eq!(code, "ProofFailed");
    assert!(
        message.starts_with("Failed to generate receiver revert proof:"),
        "{message}"
    );
    assert!(!state.has_pending_state(), "the failed proof left no state");
}

/// A leg proof builder of `AccountAssetState`, its proof dropped.
type Build = fn(
    &mut AccountAssetState,
    &AccountKeys,
    &AccountLeafPathAndRoot,
    JsValue,
    &SettlementLegEncrypted,
    JsValue,
) -> Result<(), JsValue>;

/// Fixture accounts and values of one side of a leg: the party's account, a state, path, leg and
/// leg reference to build its proofs from.
struct Side {
    account: u32,
    state: fn() -> AccountAssetState,
    path: fn() -> AccountLeafPathAndRoot,
    leg: fn() -> SettlementLegEncrypted,
    leg_ref: fn() -> JsValue,
}

const RECEIVER: Side = Side {
    account: 1,
    state: receiver_state,
    path: receiver_path,
    leg,
    leg_ref,
};

const SENDER: Side = Side {
    account: 0,
    state: sender_state,
    path: sender_path,
    leg: sender_leg,
    leg_ref: sender_leg_ref,
};

/// `build` rejects bad arguments as its twin does: the same code and message, in the same order,
/// with no proof started. The arguments are parsed before the leg is decrypted, so a bad
/// `legRef`, then a bad `check.amount`, is `InvalidInput` even with keys that can't decrypt it.
fn assert_checks_like(side: &Side, build: Build, twin: Build) {
    let good_ref = side.leg_ref;
    let bad_ref = || leg_ref_of("0x1234");
    let bad_amount = || check_js(ASSET_ID + 1, JsValue::from_str("abc"));
    let wrong_asset = || check(ASSET_ID + 1, Some(AMOUNT + 1));
    let wrong_amount = || check(ASSET_ID, Some(AMOUNT + 1));
    // The other account of the leg can't decrypt it in this side's role.
    let other = 1 - side.account;
    // (keys account, leg ref, check, expected code), each case failing one check later than the
    // one before.
    let cases = [
        (other, bad_ref(), bad_amount(), "InvalidInput"),
        (other, good_ref(), bad_amount(), "InvalidInput"),
        (other, good_ref(), wrong_asset(), "DecryptFailed"),
        (side.account, good_ref(), wrong_asset(), "AssetMismatch"),
        (side.account, good_ref(), wrong_amount(), "AmountMismatch"),
        (
            side.account,
            good_ref(),
            check_parties(2, 1),
            "PartyMismatch",
        ),
        (
            side.account,
            good_ref(),
            check_parties(0, 2),
            "PartyMismatch",
        ),
    ];
    for (account, leg_ref, check, expected) in cases {
        let mut state = (side.state)();
        let run = |build: Build, state: &mut AccountAssetState| {
            let err = build(
                state,
                &keys(account),
                &(side.path)(),
                leg_ref.clone(),
                &(side.leg)(),
                check.clone(),
            )
            .err()
            .unwrap();
            dart_error(err)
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

/// The sender and the receiver each affirm a leg whose `check` names its parties, and neither
/// affirms one whose `check` names another counterparty.
#[wasm_bindgen_test]
fn affirmations_check_the_parties() {
    let sender: Build = |s, k, p, r, l, c| s.sender_affirmation_proof(k, p, r, l, c).map(drop);
    let receiver: Build = |s, k, p, r, l, c| s.receiver_affirmation_proof(k, p, r, l, c).map(drop);
    for (side, build, other) in [
        (SENDER, sender, check_parties(0, 2)),
        (RECEIVER, receiver, check_parties(2, 1)),
    ] {
        let mut state = (side.state)();
        let mut run = |check| {
            let keys = keys(side.account);
            build(
                &mut state,
                &keys,
                &(side.path)(),
                (side.leg_ref)(),
                &(side.leg)(),
                check,
            )
        };
        let (code, _) = dart_error(run(other).unwrap_err());
        assert_eq!(code, "PartyMismatch");
        run(check_parties(0, 1)).unwrap();
    }
}

/// `receiverRevertAffirmationProof` rejects bad arguments as `receiverAffirmationProof` does.
#[wasm_bindgen_test]
fn receiver_revert_checks_like_receiver_affirm() {
    assert_checks_like(
        &RECEIVER,
        |s, k, p, r, l, c| s.receiver_revert_affirmation_proof(k, p, r, l, c).map(drop),
        |s, k, p, r, l, c| s.receiver_affirmation_proof(k, p, r, l, c).map(drop),
    );
}

/// `instantReceiverAffirmationProof` rejects bad arguments as `receiverAffirmationProof` does.
#[wasm_bindgen_test]
fn instant_receiver_checks_like_receiver_affirm() {
    assert_checks_like(
        &RECEIVER,
        |s, k, p, r, l, c| {
            s.instant_receiver_affirmation_proof(k, p, r, l, c, None)
                .map(drop)
        },
        |s, k, p, r, l, c| s.receiver_affirmation_proof(k, p, r, l, c).map(drop),
    );
}

/// `receiverClaimProof` rejects bad arguments as `receiverAffirmationProof` does.
#[wasm_bindgen_test]
fn receiver_claim_checks_like_receiver_affirm() {
    assert_checks_like(
        &RECEIVER,
        |s, k, p, r, l, c| s.receiver_claim_proof(k, p, r, l, c).map(drop),
        |s, k, p, r, l, c| s.receiver_affirmation_proof(k, p, r, l, c).map(drop),
    );
}

/// `instantSenderAffirmationProof` rejects bad arguments as `senderCounterUpdateProof` does, with
/// the same mismatch messages.
#[wasm_bindgen_test]
fn instant_sender_checks_like_sender_counter_update() {
    assert_checks_like(
        &SENDER,
        |s, k, p, r, l, c| {
            s.instant_sender_affirmation_proof(k, p, r, l, c, None)
                .map(drop)
        },
        |s, k, p, r, l, c| s.sender_counter_update_proof(k, p, r, l, c).map(drop),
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
        .instant_sender_affirmation_proof(
            &keys(0),
            &sender_path(),
            sender_leg_ref(),
            &sender_leg(),
            check(ASSET_ID, Some(AMOUNT)),
            None,
        )
        .unwrap();
    assert!(state.has_pending_state());
    assert_codec!(InstantSenderAffirmationProof, &proof);

    state
        .commit_pending_state(leaf_index + 1, &commitment(&proof.updated_commitment()))
        .unwrap();
    assert_eq!(state.balance(), bigint(1000 - AMOUNT));
    assert_eq!(state.counter().unwrap(), 0);

    // The issuer fixture, the same account right after registering, has nothing to send.
    let mut empty = issuer_state();
    let err = empty
        .instant_sender_affirmation_proof(
            &keys(0),
            &issuer_path(),
            sender_leg_ref(),
            &sender_leg(),
            check(ASSET_ID, None),
            None,
        )
        .err()
        .unwrap();
    let (code, message) = dart_error(err);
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
        .instant_receiver_affirmation_proof(
            &keys(1),
            &receiver_path(),
            leg_ref(),
            &leg(),
            check(ASSET_ID, Some(AMOUNT)),
            None,
        )
        .unwrap();
    assert!(state.has_pending_state());
    assert_codec!(InstantReceiverAffirmationProof, &proof);

    state
        .commit_pending_state(leaf_index + 1, &commitment(&proof.updated_commitment()))
        .unwrap();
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

/// A `legRef()` result: a leg proof's, which may fail, or the minting proof's `undefined`.
trait LegRefResult {
    fn value(self) -> JsValue;
}

impl LegRefResult for JsValue {
    fn value(self) -> JsValue {
        self
    }
}

impl LegRefResult for Result<JsValue, WasmError> {
    fn value(self) -> JsValue {
        self.unwrap()
    }
}

/// Calls every accessor of `$proof`.
macro_rules! accessors {
    ($proof:expr) => {{
        let proof = $proof;
        Accessors {
            nullifier: proof.nullifier(),
            updated_commitment: proof.updated_commitment(),
            root_block: proof.root_block(),
            leg_ref: proof.leg_ref().value(),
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
        block: issuer_path().root_block(),
        leg_ref: None,
        kind: "AssetMinting",
    });

    // The receiver's proofs, each from the fixture state.
    type Accessed = fn(&mut AccountAssetState) -> Accessors;
    let receiver_proofs: [(Accessed, &str); 4] = [
        (
            |state| {
                let proof: ReceiverAffirmationProof = state
                    .receiver_affirmation_proof(
                        &keys(1),
                        &receiver_path(),
                        leg_ref(),
                        &leg(),
                        check(ASSET_ID, None),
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
                        leg_ref(),
                        &leg(),
                        check(ASSET_ID, None),
                    )
                    .unwrap();
                accessors!(proof)
            },
            "ReceiverClaim",
        ),
        (
            |state| {
                let proof: ReceiverRevertAffirmationProof = state
                    .receiver_revert_affirmation_proof(
                        &keys(1),
                        &receiver_path(),
                        leg_ref(),
                        &leg(),
                        check(ASSET_ID, None),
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
                    .instant_receiver_affirmation_proof(
                        &keys(1),
                        &receiver_path(),
                        leg_ref(),
                        &leg(),
                        check(ASSET_ID, None),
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
            block: receiver_path().root_block(),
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
                    .sender_affirmation_proof(
                        &keys(0),
                        &sender_path(),
                        sender_leg_ref(),
                        &sender_leg(),
                        check(ASSET_ID, None),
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
                    .instant_sender_affirmation_proof(
                        &keys(0),
                        &sender_path(),
                        sender_leg_ref(),
                        &sender_leg(),
                        check(ASSET_ID, None),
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
            block: sender_path().root_block(),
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
                        affirmed_leg_ref(),
                        &affirmed_leg(),
                        check(ASSET_ID, None),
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
                    .sender_revert_affirmation_proof(
                        &keys(0),
                        &affirmed_path(),
                        affirmed_leg_ref(),
                        &affirmed_leg(),
                        check(ASSET_ID, None),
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
            block: affirmed_path().root_block(),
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
            .receiver_revert_affirmation_proof(
                &keys(1),
                &receiver_path(),
                leg_ref(),
                &leg(),
                check(ASSET_ID, Some(AMOUNT)),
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
            affirmed_leg_ref(),
            &affirmed_leg(),
            check(ASSET_ID, Some(AMOUNT)),
        )
        .unwrap();
    assert!(state.has_pending_state());
    assert_codec!(SenderCounterUpdateProof, &proof);

    state
        .commit_pending_state(leaf_index + 1, &commitment(&proof.updated_commitment()))
        .unwrap();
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
        .sender_revert_affirmation_proof(
            &keys(0),
            &affirmed_path(),
            affirmed_leg_ref(),
            &affirmed_leg(),
            check(ASSET_ID, Some(AMOUNT)),
        )
        .unwrap();
    assert!(state.has_pending_state());
    assert_codec!(SenderRevertAffirmationProof, &proof);

    state
        .commit_pending_state(leaf_index + 1, &commitment(&proof.updated_commitment()))
        .unwrap();
    assert_eq!(state.balance(), bigint(1000));
    assert_eq!(state.counter().unwrap(), 0);
}

/// The mediator's affirmation, accepting and rejecting: each proof decodes as DART's own
/// `MediatorAffirmationProof`, carries the leg reference (also as `legRef()`) and the decision,
/// and verifies against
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
                affirmed_leg_ref(),
                &affirmed_leg(),
                JsValue::from(accept),
                check(ASSET_ID, Some(AMOUNT)),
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
        // `legRef()` gives that leg as the account proofs' `legRef()` does, never `undefined`.
        assert_eq!(
            leg_ref_fields(&proof.leg_ref().unwrap()),
            (
                fixture!("sender_affirmed/settlement_ref.hex").to_string(),
                0.0
            )
        );
        let encryption = leg_enc.mediator_encryption(native.key_index).unwrap();
        native.verify(&encryption).expect("the proof verifies");
    }
}

/// A proof's `legRef()` is what the leg proof builders take: the receiver's affirmation's
/// `legRef()` builds its claim, and the sender's affirmation's builds its counter update and the
/// mediator's affirmation. Each new proof has the same `legRef()`.
#[wasm_bindgen_test]
fn leg_ref_output_feeds_the_builders() {
    let affirmation = receiver_state()
        .receiver_affirmation_proof(
            &keys(1),
            &receiver_path(),
            leg_ref(),
            &leg(),
            check(ASSET_ID, None),
        )
        .unwrap();
    let leg_ref = affirmation.leg_ref().unwrap();
    let claim = receiver_state()
        .receiver_claim_proof(
            &keys(1),
            &receiver_path(),
            leg_ref.clone(),
            &leg(),
            check(ASSET_ID, Some(AMOUNT)),
        )
        .unwrap();
    assert_eq!(
        leg_ref_fields(&claim.leg_ref().unwrap()),
        leg_ref_fields(&leg_ref)
    );

    let mediator = keys(2)
        .mediator_affirmation_proof(
            affirmed_leg_ref(),
            &affirmed_leg(),
            JsValue::TRUE,
            check(ASSET_ID, None),
            None,
        )
        .unwrap();
    let leg_ref = mediator.leg_ref().unwrap();
    let update = affirmed_state()
        .sender_counter_update_proof(
            &keys(0),
            &affirmed_path(),
            leg_ref.clone(),
            &affirmed_leg(),
            check(ASSET_ID, None),
        )
        .unwrap();
    assert_eq!(
        leg_ref_fields(&update.leg_ref().unwrap()),
        leg_ref_fields(&leg_ref)
    );
    let again = keys(2)
        .mediator_affirmation_proof(
            leg_ref,
            &affirmed_leg(),
            JsValue::FALSE,
            check(ASSET_ID, None),
            None,
        )
        .unwrap();
    assert_eq!(
        leg_ref_fields(&again.leg_ref().unwrap()),
        leg_ref_fields(&mediator.leg_ref().unwrap())
    );
}

fn js(expr: &str) -> JsValue {
    js_sys::eval(expr).unwrap()
}

/// `legRef` and `check` are plain objects whose fields are parsed strictly; a bad one is
/// `InvalidInput` naming the argument or field. `settlementRef` may be a `Uint8Array` too, and
/// `check.amount` `null`, `undefined` or absent.
#[wasm_bindgen_test]
fn leg_args_are_parsed_strictly() {
    let settlement_ref = fixture!("receiver/settlement_ref.hex");
    let build = |leg_ref: JsValue, check: JsValue| {
        receiver_state()
            .receiver_affirmation_proof(&keys(1), &receiver_path(), leg_ref, &leg(), check)
            .map(drop)
            .map_err(dart_error)
    };
    let good_check = || check(ASSET_ID, None);
    let invalid = |message: &str| Err(("InvalidInput".to_string(), message.to_string()));

    // The accepted forms.
    let bytes = js_sys::Uint8Array::from(&hex::decode(&settlement_ref[2..]).unwrap()[..]);
    for leg_ref in [
        leg_ref(),
        leg_ref_of(&settlement_ref.to_uppercase().replacen("0X", "0x", 1)),
        object(&[
            ("settlementRef", bytes.into()),
            ("legId", JsValue::from(0)),
        ]),
        js(&format!(
            "Object.assign(Object.create(null), {{ settlementRef: '{settlement_ref}', legId: 0, other: 1 }})"
        )),
    ] {
        assert_eq!(build(leg_ref, good_check()), Ok(()));
    }
    for check in [
        js("({ assetId: 0 })"),
        js("({ assetId: 0, amount: null })"),
        js("({ assetId: 0, amount: undefined })"),
        js("({ assetId: 0, amount: '250' })"),
        js("({ assetId: 0, amount: 250 })"),
    ] {
        assert_eq!(build(leg_ref(), check), Ok(()));
    }

    for check in [
        js("({ assetId: 0, sender: null, receiver: undefined })"),
        check_parties(0, 1),
        object(&[
            ("assetId", JsValue::from(ASSET_ID)),
            (
                "sender",
                keys(0).public_keys().encryption_public_key().into(),
            ),
        ]),
    ] {
        assert_eq!(build(leg_ref(), check), Ok(()));
    }

    // `legRef`: v0.1's positional `settlementRef` lands here, and is rejected.
    assert_eq!(
        build(JsValue::from_str(settlement_ref), good_check()),
        invalid(&format!(
            "Invalid legRef: expected an object such as {{ settlementRef, legId }}, not \"{settlement_ref}\""
        ))
    );
    assert_eq!(
        build(JsValue::UNDEFINED, good_check()),
        invalid(
            "Invalid legRef: expected an object such as { settlementRef, legId }, not undefined"
        )
    );
    assert_eq!(
        build(js("new Uint8Array(32)"), good_check()),
        invalid(
            "Invalid legRef: expected a plain object such as { settlementRef, legId }, not a \
             class instance (a key, a Uint8Array or another object)"
        )
    );
    assert_eq!(
        build(
            js(&format!("({{ settlementRef: '{settlement_ref}' }})")),
            good_check()
        ),
        invalid("Invalid legId: expected an integer from 0 to 255, not undefined")
    );
    assert_eq!(
        build(
            js(&format!(
                "({{ settlementRef: '{settlement_ref}', legId: 256 }})"
            )),
            good_check()
        ),
        invalid("Invalid legId: expected an integer from 0 to 255, not 256")
    );
    assert_eq!(
        build(js("({ legId: 0 })"), good_check()),
        invalid("Invalid settlementRef: Expected a Uint8Array or a hex string")
    );
    assert_eq!(
        build(leg_ref_of("0x1234"), good_check()),
        invalid("Invalid settlementRef: Byte array must be 32 bytes (64 hex characters)")
    );
    // Hex that doesn't decode fails at the hex decoder, before the length check.
    assert_eq!(
        build(leg_ref_of("0x123"), good_check()),
        invalid(
            "Invalid settlementRef: Failed to decode byte array from hex string: Odd number of \
             digits"
        )
    );
    assert_eq!(
        build(
            js("({ get settlementRef() { throw new Error('boom') }, legId: 0 })"),
            good_check()
        ),
        invalid("Invalid legRef: reading settlementRef threw")
    );

    // `check`: v0.1's positional `assetId` lands in `legEnc`'s place, so a call with the old
    // shape fails earlier; a number here is rejected.
    assert_eq!(
        build(leg_ref(), JsValue::from(ASSET_ID)),
        invalid("Invalid check: expected an object such as { assetId, amount?, sender?, receiver? }, not 0")
    );
    assert_eq!(
        build(leg_ref(), JsValue::UNDEFINED),
        invalid("Invalid check: expected an object such as { assetId, amount?, sender?, receiver? }, not undefined")
    );
    assert_eq!(
        build(leg_ref(), js("({ amount: 250n })")),
        invalid("Invalid assetId: expected an integer from 0 to 2^32 - 1, not undefined")
    );
    assert_eq!(
        build(leg_ref(), js("({ assetId: '0' })")),
        invalid("Invalid assetId: expected an integer from 0 to 2^32 - 1, not \"0\"")
    );
    let (code, message) = build(leg_ref(), js("({ assetId: 0, amount: -1 })")).unwrap_err();
    assert_eq!(code, "InvalidInput");
    assert!(message.starts_with("Invalid amount: "), "{message}");
    // A field `check` doesn't have is rejected, so a misspelled check is never skipped.
    for (check, field) in [
        (js("({ assetId: 0, reciever: null })"), "reciever"),
        (js("({ assetID: 0 })"), "assetID"),
    ] {
        let (code, message) = build(leg_ref(), check).unwrap_err();
        assert_eq!(code, "InvalidInput");
        assert!(message.starts_with("Invalid check: "), "{message}");
        assert!(message.contains(field), "{message}");
    }
    let (code, _) = build(leg_ref(), js("({ assetId: 0, [Symbol('receiver')]: 1 })")).unwrap_err();
    assert_eq!(code, "InvalidInput");
    let throws = "new Proxy({ assetId: 0 }, { ownKeys() { throw new Error('boom') } })";
    let (code, _) = build(leg_ref(), js(throws)).unwrap_err();
    assert_eq!(code, "InvalidInput");
    for field in ["sender", "receiver"] {
        let check = js(&format!("({{ assetId: 0, {field}: 5 }})"));
        let (code, message) = build(leg_ref(), check).unwrap_err();
        assert_eq!(code, "InvalidInput");
        assert!(
            message.starts_with(&format!("Invalid {field}: ")),
            "{message}"
        );
    }
}

/// `mediatorAffirmationProof` parses its arguments in order, before decrypting: `legRef`, then
/// `accept`, then `check`. Keys that aren't the leg's mediator are `NotMediator` only once the
/// arguments are valid.
#[wasm_bindgen_test]
fn mediator_checks_arguments_before_decrypting() {
    let run = |account: u32, leg_ref: JsValue, accept: JsValue, check: JsValue| {
        keys(account)
            .mediator_affirmation_proof(leg_ref, &affirmed_leg(), accept, check, None)
            .map(drop)
            .map_err(dart_error)
            .unwrap_err()
    };
    let bad_check = || check_js(ASSET_ID, JsValue::from_str("abc"));
    // The receiver, account 1, is not the leg's mediator.
    let (code, message) = run(1, leg_ref_of("0x12"), js("'yes'"), bad_check());
    assert_eq!(code, "InvalidInput");
    assert!(message.starts_with("Invalid settlementRef: "), "{message}");
    let (code, message) = run(1, affirmed_leg_ref(), js("'yes'"), bad_check());
    assert_eq!(code, "InvalidInput");
    assert!(message.starts_with("Invalid accept: "), "{message}");
    let (code, message) = run(1, affirmed_leg_ref(), JsValue::TRUE, bad_check());
    assert_eq!(code, "InvalidInput");
    assert!(message.starts_with("Invalid amount: "), "{message}");
    let (code, _) = run(1, affirmed_leg_ref(), JsValue::TRUE, check(ASSET_ID, None));
    assert_eq!(code, "NotMediator");
    let (code, message) = run(
        2,
        affirmed_leg_ref(),
        JsValue::TRUE,
        check(ASSET_ID, Some(AMOUNT + 1)),
    );
    assert_eq!(
        (code.as_str(), message.as_str()),
        ("AmountMismatch", "Settlement leg amount does not match")
    );
    for parties in [check_parties(2, 1), check_parties(0, 2)] {
        let (code, _) = run(2, affirmed_leg_ref(), JsValue::TRUE, parties);
        assert_eq!(code, "PartyMismatch");
    }
}
