//! Writes the fixtures in `tests/fixtures/` that the wasm tests load: wasm tests can't build curve
//! tree paths or run a ledger, so the values that need one are built here, natively, against a
//! `TestLedger`.
//!
//! To regenerate them (after a change to an encoding, or to the account state format):
//!
//! ```sh
//! cargo test --lib dump_fixtures -- --ignored
//! ```
//!
//! then commit the changed files under `tests/fixtures/`. Proofs are randomised, so every run
//! writes different bytes; the tests only need them to be valid.
//!
//! - `issuer_mnemonic.txt`: the issuer's BIP-39 mnemonic; its keys are account 0
//!   (`MasterSeed.fromMnemonic(mnemonic).deriveAccountKeys(0)`).
//! - `issuer_state.hex`: the issuer's `AccountAssetState.toBytes()` (the versioned format) right
//!   after registering for asset 0, with its registration leaf index set.
//! - `account_path.hex`: the `AccountLeafPathAndRoot` from that registration leaf to the account
//!   tree root, SCALE-encoded.
//! - `codec/{Type}.hex`: one value of each exported type that needs a ledger to build, SCALE
//!   encoded, for the codec round trips in `tests/wasm_codec.rs`.
//!
//! The receiver fixtures in `tests/fixtures/receiver/`, for `tests/wasm_settlement.rs`, are
//! written by `dump_receiver_fixtures` instead, from a seeded RNG, so they regenerate byte for
//! byte and `dump_fixtures` leaves them alone:
//!
//! ```sh
//! cargo test --lib dump_receiver_fixtures -- --ignored
//! ```
//!
//! The receiver is account 1 of `issuer_mnemonic.txt`
//! (`MasterSeed.fromMnemonic(mnemonic).deriveAccountKeys(1)`), registered for asset 0, the only
//! asset; the sender is account 0, which is not registered. One settlement leg (leg 0) of
//! `LEG_AMOUNT` (250) goes from the sender to the receiver, and the receiver has affirmed
//! it, so its counter is 1:
//! - `receiver/state.hex`: the receiver's `AccountAssetState.toBytes()` after the affirmation is
//!   committed, with its new leaf index set.
//! - `receiver/path.hex`: the `AccountLeafPathAndRoot` from that leaf to the account tree root.
//! - `receiver/leg.hex`: the leg's `SettlementLegEncrypted`, SCALE-encoded.
//! - `receiver/settlement_ref.hex`: the settlement reference, 32 bytes.
//!
//! The sender fixtures in `tests/fixtures/sender/` are written the same way, from another seed, by
//! `dump_sender_fixtures`:
//!
//! ```sh
//! cargo test --lib dump_sender_fixtures -- --ignored
//! ```
//!
//! The sender is account 0 of `issuer_mnemonic.txt`, registered for asset 0, the only asset, with
//! `SENDER_MINTED` (1000) minted; the receiver is account 1, which is not registered. One
//! settlement leg (leg 0) of `LEG_AMOUNT` (250) goes from the sender to the receiver, and nobody
//! has affirmed it, so the sender's counter is 0. The files are named as in `receiver/`:
//! `sender/state.hex` (after the mint is committed, with its leaf index set), `sender/path.hex`,
//! `sender/leg.hex` and `sender/settlement_ref.hex`.

use std::path::{Path, PathBuf};

use codec::Encode;
use polymesh_dart::{
    curve_tree::{CompressedLeafValue, CurveTreeWithBackend, FeeAccountTreeConfig},
    AccountAssetRegistrationProof as NativeAccountAssetRegistrationProof, AccountStateUpdate,
    AssetMintingProof as NativeAssetMintingProof, LegBuilder, LegConfig, LegRef, LegRole,
    LegRoleKind, MediatorAffirmationProof as NativeMediatorAffirmationProof,
    ReceiverAffirmationProof as NativeReceiverAffirmationProof,
    ReceiverClaimProof as NativeReceiverClaimProof,
    SenderAffirmationProof as NativeSenderAffirmationProof,
    SenderCounterUpdateProof as NativeSenderCounterUpdateProof,
    SenderRevertAffirmationProof as NativeSenderRevertAffirmationProof, SettlementBuilder,
    FEE_ACCOUNT_TREE_HEIGHT, FEE_ACCOUNT_TREE_L, FEE_ACCOUNT_TREE_M,
};

use rand_chacha::rand_core::SeedableRng;
use rand_chacha::ChaCha20Rng;

use super::{fixed_keys, mint, Holder, TestLedger, DID};
use crate::core::codec::hex_encode;
use crate::{AccountAssetState, MasterSeed};

/// The issuer's mnemonic: the BIP-39 test vector, so the fixture is easy to recognise.
const ISSUER_MNEMONIC: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

/// The amount of the receiver and sender fixtures' settlement legs.
const LEG_AMOUNT: u64 = 250;

/// The amount minted to the sender of the sender fixtures.
const SENDER_MINTED: u64 = 1000;

/// The seed of the RNG that `dump_receiver_fixtures` builds its proofs with.
const RECEIVER_FIXTURES_SEED: u64 = u64::from_le_bytes(*b"receiver");

/// The seed of the RNG that `dump_sender_fixtures` builds its proofs with.
const SENDER_FIXTURES_SEED: u64 = u64::from_le_bytes(*b"sender\0\0");

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn write_hex(path: &Path, bytes: &[u8]) {
    std::fs::write(path, hex_encode(bytes) + "\n").expect("write the fixture");
}

#[test]
#[ignore = "writes tests/fixtures/; run it by hand to regenerate them"]
fn dump_fixtures() {
    let mut rng = rand::rngs::OsRng;
    let dir = fixtures_dir();
    let codec_dir = dir.join("codec");
    std::fs::create_dir_all(&codec_dir).expect("create tests/fixtures/codec");
    let dump =
        |name: &str, bytes: Vec<u8>| write_hex(&codec_dir.join(format!("{name}.hex")), &bytes);

    let issuer_keys = MasterSeed::from_mnemonic(ISSUER_MNEMONIC.to_string(), None)
        .unwrap()
        .derive_account_keys_at(0)
        .unwrap()
        .inner
        .clone();
    let mediator = fixed_keys("mediator");
    let auditor = fixed_keys("auditor").public_keys();

    let mut ledger = TestLedger::new();
    let asset = ledger.create_asset(&[mediator.public_keys()], &[auditor.enc]);
    let mut issuer = Holder::register_keys(&mut ledger, issuer_keys, &asset);
    let mut investor = Holder::register(&mut ledger, "investor", &asset);

    // The issuer right after its registration.
    std::fs::write(
        dir.join("issuer_mnemonic.txt"),
        format!("{ISSUER_MNEMONIC}\n"),
    )
    .expect("write the mnemonic");
    let state = AccountAssetState {
        inner: issuer.state.clone(),
        leaf_index: Some(issuer.leaf_index),
    };
    write_hex(&dir.join("issuer_state.hex"), &state.to_bytes());
    write_hex(
        &dir.join("account_path.hex"),
        &ledger.account_path(issuer.leaf_index).encode(),
    );

    let minting = mint(&ledger, &mut issuer, 1000);
    issuer.commit(&mut ledger, &minting);

    // Leg 1: a settlement, then the mediator, sender, receiver, claim and counter update proofs.
    let settlement = SettlementBuilder::<()>::new(b"fixture")
        .leg(LegBuilder {
            sender: issuer.keys.public_keys(),
            receiver: investor.keys.public_keys(),
            asset: asset.clone(),
            amount: 400,
            config: LegConfig::default(),
            public_enc_keys: vec![],
        })
        .encrypt_and_prove(&mut rng, ledger.asset_tree())
        .expect("settlement proof");
    ledger
        .verify_settlement(&settlement)
        .expect("settlement verifies");
    let leg_ref = LegRef::new(settlement.settlement_ref(), 0);
    let leg_enc = settlement.legs[0].leg_enc().clone();
    dump("SettlementProof", settlement.encode());

    let asset_path = ledger.asset_path(asset.asset_id);
    dump("AssetLeafPathAndRoot", asset_path.encode());
    dump("AssetLeafPath", asset_path.path.encode());
    dump("AssetState", asset.encode());

    let (_, role) = leg_enc
        .try_decrypt_with_key(&mediator.enc, None, Some(&mediator.acct.public), None, None)
        .expect("the mediator decrypts the leg");
    let LegRole {
        kind: LegRoleKind::Mediator,
        index: Some(key_index),
    } = role
    else {
        panic!("not the mediator: {role:?}");
    };
    let med_enc = leg_enc
        .mediator_encryption(key_index)
        .expect("mediator encryption");
    let proof = NativeMediatorAffirmationProof::<()>::new(
        &mut rng, &leg_ref, &med_enc, &mediator, key_index, true,
    )
    .expect("mediator affirmation proof");
    dump("MediatorAffirmationProof", proof.encode());

    let path = ledger.account_path(issuer.leaf_index);
    let proof = NativeSenderAffirmationProof::<()>::new(
        &mut rng,
        &issuer.keys,
        &leg_ref,
        400,
        &leg_enc,
        &mut issuer.state,
        &path,
    )
    .expect("sender affirmation proof");
    dump("SenderAffirmationProof", proof.encode());
    issuer.commit(&mut ledger, &proof);

    let path = ledger.account_path(investor.leaf_index);
    let proof = NativeReceiverAffirmationProof::<()>::new(
        &mut rng,
        &investor.keys,
        &leg_ref,
        &leg_enc,
        400,
        &mut investor.state,
        &path,
    )
    .expect("receiver affirmation proof");
    dump("ReceiverAffirmationProof", proof.encode());
    investor.commit(&mut ledger, &proof);

    let path = ledger.account_path(investor.leaf_index);
    let proof = NativeReceiverClaimProof::<()>::new(
        &mut rng,
        &investor.keys,
        &leg_ref,
        400,
        &leg_enc,
        &mut investor.state,
        &path,
    )
    .expect("claim proof");
    dump("ReceiverClaimProof", proof.encode());
    investor.commit(&mut ledger, &proof);

    let path = ledger.account_path(issuer.leaf_index);
    let proof = NativeSenderCounterUpdateProof::<()>::new(
        &mut rng,
        &issuer.keys,
        &leg_ref,
        &leg_enc,
        400,
        &mut issuer.state,
        &path,
    )
    .expect("counter update proof");
    dump("SenderCounterUpdateProof", proof.encode());
    issuer.commit(&mut ledger, &proof);

    // Leg 2: the sender affirms, then reverts.
    let settlement = SettlementBuilder::<()>::new(b"fixture 2")
        .leg(LegBuilder {
            sender: issuer.keys.public_keys(),
            receiver: investor.keys.public_keys(),
            asset: asset.clone(),
            amount: 100,
            config: LegConfig::default(),
            public_enc_keys: vec![],
        })
        .encrypt_and_prove(&mut rng, ledger.asset_tree())
        .expect("settlement proof");
    let leg_ref = LegRef::new(settlement.settlement_ref(), 0);
    let leg_enc = settlement.legs[0].leg_enc().clone();
    let path = ledger.account_path(issuer.leaf_index);
    let proof = NativeSenderAffirmationProof::<()>::new(
        &mut rng,
        &issuer.keys,
        &leg_ref,
        100,
        &leg_enc,
        &mut issuer.state,
        &path,
    )
    .expect("sender affirmation proof");
    issuer.commit(&mut ledger, &proof);
    let path = ledger.account_path(issuer.leaf_index);
    let proof = NativeSenderRevertAffirmationProof::<()>::new(
        &mut rng,
        &issuer.keys,
        &leg_ref,
        100,
        &leg_enc,
        &mut issuer.state,
        &path,
    )
    .expect("sender revert proof");
    ledger
        .verify_sender_revert(&proof, &leg_enc)
        .expect("sender revert verifies");
    dump("SenderRevertAffirmationProof", proof.encode());

    // A one-leaf fee account tree, for `FeeAccountLeafPathAndRoot`.
    let mut fee_tree =
        CurveTreeWithBackend::<FEE_ACCOUNT_TREE_L, FEE_ACCOUNT_TREE_M, FeeAccountTreeConfig>::new(
            FEE_ACCOUNT_TREE_HEIGHT,
        )
        .expect("create the fee account tree");
    fee_tree
        .set_block_number(1)
        .expect("set the fee tree block");
    let leaf_index = fee_tree
        .insert_leaf(CompressedLeafValue::zero())
        .expect("insert a fee account leaf");
    fee_tree.store_root().expect("store the fee tree root");
    let fee_path = fee_tree
        .get_path_and_root(leaf_index, None)
        .expect("fee account path");
    dump("FeeAccountLeafPathAndRoot", fee_path.encode());
}

#[test]
#[ignore = "writes tests/fixtures/receiver/; run it by hand to regenerate them"]
fn dump_receiver_fixtures() {
    let mut rng = ChaCha20Rng::seed_from_u64(RECEIVER_FIXTURES_SEED);
    let dir = fixtures_dir().join("receiver");
    std::fs::create_dir_all(&dir).expect("create tests/fixtures/receiver");

    let seed = MasterSeed::from_mnemonic(ISSUER_MNEMONIC.to_string(), None).unwrap();
    let sender = seed.derive_account_keys_at(0).unwrap().inner.clone();
    let receiver = seed.derive_account_keys_at(1).unwrap().inner.clone();

    let mut ledger = TestLedger::new();
    let asset = ledger.create_asset(&[], &[]);

    // Register the receiver.
    let (registration, mut state) = NativeAccountAssetRegistrationProof::<()>::new(
        &mut rng,
        &receiver,
        asset.asset_id,
        0,
        &DID,
        polymesh_dart::curve_tree::get_account_curve_tree_parameters(),
        None,
    )
    .expect("registration proof");
    ledger
        .verify_registration(&registration, &DID)
        .expect("registration verifies");
    let leaf_index = ledger.insert_account_leaf(&registration.account_state_commitment);

    // One leg from the sender to the receiver, which the receiver affirms.
    let settlement = SettlementBuilder::<()>::new(b"receiver fixture")
        .leg(LegBuilder {
            sender: sender.public_keys(),
            receiver: receiver.public_keys(),
            asset: asset.clone(),
            amount: LEG_AMOUNT,
            config: LegConfig::default(),
            public_enc_keys: vec![],
        })
        .encrypt_and_prove(&mut rng, ledger.asset_tree())
        .expect("settlement proof");
    ledger
        .verify_settlement(&settlement)
        .expect("settlement verifies");
    let leg_ref = LegRef::new(settlement.settlement_ref(), 0);
    let leg_enc = settlement.legs[0].leg_enc().clone();

    let path = ledger.account_path(leaf_index);
    let affirmation = NativeReceiverAffirmationProof::<()>::new(
        &mut rng, &receiver, &leg_ref, &leg_enc, LEG_AMOUNT, &mut state, &path,
    )
    .expect("receiver affirmation proof");
    ledger
        .verify_receiver_affirmation(&affirmation, &leg_enc)
        .expect("receiver affirmation verifies");
    state
        .commit_pending_state()
        .expect("commit the affirmation");
    let leaf_index = ledger.insert_account_leaf(&affirmation.account_state_commitment());
    assert_eq!(state.current_state.counter, 1);

    let state = AccountAssetState {
        inner: state,
        leaf_index: Some(leaf_index),
    };
    let path = ledger.account_path(leaf_index);
    write_hex(&dir.join("state.hex"), &state.to_bytes());
    write_hex(&dir.join("path.hex"), &path.encode());
    write_hex(&dir.join("leg.hex"), &leg_enc.encode());
    write_hex(&dir.join("settlement_ref.hex"), &leg_ref.settlement_ref().0);

    // The fixtures are what the wasm test needs: a receiver revert built from them verifies.
    let mut state = AccountAssetState::from_bytes(&state.to_bytes()).unwrap();
    let revert = state
        .receiver_revert(
            &receiver,
            &path,
            &leg_ref,
            &leg_enc,
            asset.asset_id,
            Some(Ok(LEG_AMOUNT)),
        )
        .expect("receiver revert proof");
    ledger
        .verify_receiver_revert(&revert, &leg_enc)
        .expect("receiver revert verifies");
}

#[test]
#[ignore = "writes tests/fixtures/sender/; run it by hand to regenerate them"]
fn dump_sender_fixtures() {
    let mut rng = ChaCha20Rng::seed_from_u64(SENDER_FIXTURES_SEED);
    let dir = fixtures_dir().join("sender");
    std::fs::create_dir_all(&dir).expect("create tests/fixtures/sender");

    let seed = MasterSeed::from_mnemonic(ISSUER_MNEMONIC.to_string(), None).unwrap();
    let sender = seed.derive_account_keys_at(0).unwrap().inner.clone();
    let receiver = seed.derive_account_keys_at(1).unwrap().inner.clone();

    let mut ledger = TestLedger::new();
    let asset = ledger.create_asset(&[], &[]);

    // Register the sender, and mint to it.
    let (registration, mut state) = NativeAccountAssetRegistrationProof::<()>::new(
        &mut rng,
        &sender,
        asset.asset_id,
        0,
        &DID,
        polymesh_dart::curve_tree::get_account_curve_tree_parameters(),
        None,
    )
    .expect("registration proof");
    ledger
        .verify_registration(&registration, &DID)
        .expect("registration verifies");
    let leaf_index = ledger.insert_account_leaf(&registration.account_state_commitment);
    let path = ledger.account_path(leaf_index);
    let minting =
        NativeAssetMintingProof::new(&mut rng, &sender, &DID, &mut state, &path, SENDER_MINTED)
            .expect("minting proof");
    ledger
        .verify_minting(&minting, &DID)
        .expect("minting verifies");
    state.commit_pending_state().expect("commit the mint");
    let leaf_index = ledger.insert_account_leaf(&minting.account_state_commitment());

    // One leg from the sender to the receiver.
    let settlement = SettlementBuilder::<()>::new(b"sender fixture")
        .leg(LegBuilder {
            sender: sender.public_keys(),
            receiver: receiver.public_keys(),
            asset: asset.clone(),
            amount: LEG_AMOUNT,
            config: LegConfig::default(),
            public_enc_keys: vec![],
        })
        .encrypt_and_prove(&mut rng, ledger.asset_tree())
        .expect("settlement proof");
    ledger
        .verify_settlement(&settlement)
        .expect("settlement verifies");
    let leg_ref = LegRef::new(settlement.settlement_ref(), 0);
    let leg_enc = settlement.legs[0].leg_enc().clone();

    let state = AccountAssetState {
        inner: state,
        leaf_index: Some(leaf_index),
    };
    let path = ledger.account_path(leaf_index);
    write_hex(&dir.join("state.hex"), &state.to_bytes());
    write_hex(&dir.join("path.hex"), &path.encode());
    write_hex(&dir.join("leg.hex"), &leg_enc.encode());
    write_hex(&dir.join("settlement_ref.hex"), &leg_ref.settlement_ref().0);

    // The fixtures are what the wasm tests need: a sender affirmation and an instant sender
    // affirmation built from them verify.
    let mut restored = AccountAssetState::from_bytes(&state.to_bytes()).unwrap();
    let affirmation = NativeSenderAffirmationProof::new(
        &mut rng,
        &sender,
        &leg_ref,
        LEG_AMOUNT,
        &leg_enc,
        &mut restored.inner,
        &path,
    )
    .expect("sender affirmation proof");
    ledger
        .verify_sender_affirmation(&affirmation, &leg_enc)
        .expect("sender affirmation verifies");
    // Proof-level only: an alternative to the ordinary affirmation above, from the same state;
    // the chain would accept only one of them.
    let mut restored = AccountAssetState::from_bytes(&state.to_bytes()).unwrap();
    let instant = restored
        .instant_sender_affirm(
            &sender,
            &path,
            &leg_ref,
            &leg_enc,
            asset.asset_id,
            Some(Ok(LEG_AMOUNT)),
            &[],
        )
        .expect("instant sender affirmation proof");
    ledger
        .verify_instant_sender_affirmation(&instant, &leg_enc)
        .expect("instant sender affirmation verifies");
}
