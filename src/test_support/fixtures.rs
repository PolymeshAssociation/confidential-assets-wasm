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
//!
//! The affirmed sender fixtures in `tests/fixtures/sender_affirmed/` are written the same way,
//! from a third seed, by `dump_sender_affirmed_fixtures`:
//!
//! ```sh
//! cargo test --lib dump_sender_affirmed_fixtures -- --ignored
//! ```
//!
//! The sender is account 0 of `issuer_mnemonic.txt`, registered for asset 0, the only asset, with
//! `SENDER_MINTED` (1000) minted; the asset has one mediator, account 2; the receiver is account
//! 1, which is not registered. One settlement leg (leg 0) of `LEG_AMOUNT` (250) goes from the
//! sender to the receiver, and the sender has affirmed it, so its balance is 750 and its counter
//! is 1. The files are named as in `receiver/`: `sender_affirmed/state.hex` (after the affirmation
//! is committed, with its new leaf index set), `sender_affirmed/path.hex`,
//! `sender_affirmed/leg.hex` and `sender_affirmed/settlement_ref.hex`. They build the sender's
//! counter update and revert, and account 2's mediator affirmation.
//!
//! The leaf path fixtures in `tests/fixtures/leaf_path/`, for the `AssetLeafPathBuilder` and
//! `AccountLeafPathBuilder` tests in `tests/wasm_codec.rs`, are written by
//! `dump_leaf_path_fixtures`, from a fourth seed:
//!
//! ```sh
//! cargo test --lib dump_leaf_path_fixtures -- --ignored
//! ```
//!
//! `asset.json` is asset 1's leaf in an asset tree of three assets with no keys, and
//! `account.json` the second of three account registrations' leaves (accounts 0, 1 and 2 of
//! `issuer_mnemonic.txt`, for asset 0). Each holds what a host reads from the chain to build that
//! leaf's path with the builder: `leafIndex`, the tree's `height`, the `blockNumber`, the
//! builder's `leafIndices` and the `leaves` at them, one `nodes` entry per builder node location
//! (in the builder's order; `null` where the tree has none), the `root`, all as SCALE hex; and the
//! tree's own path for the leaf: `pathAndRoot` (and, for the asset tree, `path`, the path alone).

use std::path::{Path, PathBuf};

use crate::LegCheck;
use codec::Encode;
use polymesh_dart::{
    curve_tree::{
        CompressedLeafValue, CurveTreeBackend, CurveTreeConfig, CurveTreeWithBackend,
        FeeAccountTreeConfig,
    },
    AccountAssetRegistrationProof as NativeAccountAssetRegistrationProof, AccountStateUpdate,
    AssetMintingProof as NativeAssetMintingProof, AssetPkTLookup,
    InstantReceiverAffirmationProof as NativeInstantReceiverAffirmationProof,
    InstantSenderAffirmationProof as NativeInstantSenderAffirmationProof,
    InstantSettlementProofBuilder as NativeInstantSettlementProofBuilder, LegBuilder, LegConfig,
    LegRef, LegRole, LegRoleKind, MediatorAffirmationProof as NativeMediatorAffirmationProof,
    ReceiverAffirmationProof as NativeReceiverAffirmationProof,
    ReceiverClaimProof as NativeReceiverClaimProof,
    SenderAffirmationProof as NativeSenderAffirmationProof,
    SenderCounterUpdateProof as NativeSenderCounterUpdateProof,
    SenderRevertAffirmationProof as NativeSenderRevertAffirmationProof, SettlementBuilder,
    FEE_ACCOUNT_TREE_HEIGHT, FEE_ACCOUNT_TREE_L, FEE_ACCOUNT_TREE_M,
};

use rand_chacha::rand_core::SeedableRng;
use rand_chacha::ChaCha20Rng;

use super::{fixed_keys, mint, settlement_proof, Holder, TestLedger, DID};
use crate::core::codec::hex_encode;
use crate::curve_tree::LeafPathBuilder;
use crate::recovery::fee::derive_initial_fee_state;
use crate::{AccountAssetState, FeeAccountState, IdentityId, MasterSeed};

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

/// The seed of the RNG that `dump_sender_affirmed_fixtures` builds its proofs with.
const SENDER_AFFIRMED_FIXTURES_SEED: u64 = u64::from_le_bytes(*b"affirmed");

/// The seed of the RNG that `dump_leaf_path_fixtures` builds its registrations with.
const LEAF_PATH_FIXTURES_SEED: u64 = u64::from_le_bytes(*b"leafpath");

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
    let proof = NativeMediatorAffirmationProof::<()>::new(
        &mut rng, &leg_ref, &leg_enc, &mediator, key_index, true,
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
        .verify_registration(&registration, &DID, &AssetPkTLookup::default())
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
        .receiver_revert_affirmation(
            &receiver,
            &path,
            &leg_ref,
            &leg_enc,
            LegCheck {
                asset_id: asset.asset_id,
                amount: Some(LEG_AMOUNT),
            },
            &[],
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
        .verify_registration(&registration, &DID, &AssetPkTLookup::default())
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
        .instant_sender_affirmation(
            &sender,
            &path,
            &leg_ref,
            &leg_enc,
            LegCheck {
                asset_id: asset.asset_id,
                amount: Some(LEG_AMOUNT),
            },
            &[],
        )
        .expect("instant sender affirmation proof");
    ledger
        .verify_instant_sender_affirmation(&instant, &leg_enc)
        .expect("instant sender affirmation verifies");
}

#[test]
#[ignore = "writes tests/fixtures/sender_affirmed/; run it by hand to regenerate them"]
fn dump_sender_affirmed_fixtures() {
    let mut rng = ChaCha20Rng::seed_from_u64(SENDER_AFFIRMED_FIXTURES_SEED);
    let dir = fixtures_dir().join("sender_affirmed");
    std::fs::create_dir_all(&dir).expect("create tests/fixtures/sender_affirmed");

    let seed = MasterSeed::from_mnemonic(ISSUER_MNEMONIC.to_string(), None).unwrap();
    let sender = seed.derive_account_keys_at(0).unwrap().inner.clone();
    let receiver = seed.derive_account_keys_at(1).unwrap().inner.clone();
    let mediator = seed.derive_account_keys_at(2).unwrap().inner.clone();

    let mut ledger = TestLedger::new();
    let asset = ledger.create_asset(&[mediator.public_keys()], &[]);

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
        .verify_registration(&registration, &DID, &AssetPkTLookup::default())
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

    // One leg from the sender to the receiver, which the sender affirms.
    let settlement = SettlementBuilder::<()>::new(b"sender affirmed fixture")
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
    let affirmation = NativeSenderAffirmationProof::new(
        &mut rng, &sender, &leg_ref, LEG_AMOUNT, &leg_enc, &mut state, &path,
    )
    .expect("sender affirmation proof");
    ledger
        .verify_sender_affirmation(&affirmation, &leg_enc)
        .expect("sender affirmation verifies");
    state
        .commit_pending_state()
        .expect("commit the affirmation");
    let leaf_index = ledger.insert_account_leaf(&affirmation.account_state_commitment());
    assert_eq!(state.current_state.counter, 1);
    assert_eq!(state.current_state.balance, SENDER_MINTED - LEG_AMOUNT);

    let state = AccountAssetState {
        inner: state,
        leaf_index: Some(leaf_index),
    };
    let path = ledger.account_path(leaf_index);
    write_hex(&dir.join("state.hex"), &state.to_bytes());
    write_hex(&dir.join("path.hex"), &path.encode());
    write_hex(&dir.join("leg.hex"), &leg_enc.encode());
    write_hex(&dir.join("settlement_ref.hex"), &leg_ref.settlement_ref().0);

    // The fixtures are what the wasm tests need: a counter update, a sender revert (each an
    // alternative to the other, from the same state) and a mediator affirmation built from them
    // verify.
    let mut restored = AccountAssetState::from_bytes(&state.to_bytes()).unwrap();
    let update = NativeSenderCounterUpdateProof::<()>::new(
        &mut rng,
        &sender,
        &leg_ref,
        &leg_enc,
        LEG_AMOUNT,
        &mut restored.inner,
        &path,
    )
    .expect("counter update proof");
    ledger
        .verify_counter_update(&update, &leg_enc)
        .expect("counter update verifies");
    let mut restored = AccountAssetState::from_bytes(&state.to_bytes()).unwrap();
    let revert = NativeSenderRevertAffirmationProof::<()>::new(
        &mut rng,
        &sender,
        &leg_ref,
        LEG_AMOUNT,
        &leg_enc,
        &mut restored.inner,
        &path,
    )
    .expect("sender revert proof");
    ledger
        .verify_sender_revert(&revert, &leg_enc)
        .expect("sender revert verifies");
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
    NativeMediatorAffirmationProof::<()>::new(
        &mut rng, &leg_ref, &leg_enc, &mediator, key_index, true,
    )
    .expect("mediator affirmation proof")
    .verify(&leg_enc, |_, _| Ok(mediator.acct.public))
    .expect("mediator affirmation verifies");
}

/// `bytes` as a JSON string of `0x` hex, or `null`.
fn json_hex(bytes: Option<Vec<u8>>) -> String {
    match bytes {
        Some(bytes) => format!("\"{}\"", hex_encode(&bytes)),
        None => "null".to_string(),
    }
}

/// The leaf path fixture of leaf `leaf_index` of `tree` at its current block, as JSON members
/// (without the braces), and the path a builder filled from them builds, which must be the tree's
/// own. `extra` adds members built from that builder's tree.
fn leaf_path_fixture<const L: usize, const M: usize, C: CurveTreeConfig>(
    tree: &CurveTreeWithBackend<L, M, C>,
    leaf_index: u64,
    height: u8,
    extra: impl Fn(
        &CurveTreeWithBackend<L, M, C, LeafPathBuilder<L, M, C>, crate::WasmError>,
    ) -> Vec<String>,
) -> String {
    let block_number = tree.get_block_number().expect("the tree's block");
    let mut builder =
        LeafPathBuilder::<L, M, C>::new(leaf_index, height, block_number).expect("a builder");
    let leaves: Vec<Option<Vec<u8>>> = builder
        .get_leaf_indices()
        .iter()
        .map(|&index| {
            tree.backend
                .get_leaf(index, None)
                .expect("read a leaf")
                .map(|leaf| leaf.encode())
        })
        .collect();
    let nodes: Vec<Option<Vec<u8>>> = builder
        .get_locations()
        .iter()
        .map(|&location| {
            tree.backend
                .get_inner_node(location, None)
                .expect("read a node")
                .map(|node| node.encode())
        })
        .collect();
    let root = tree.fetch_root(None).expect("the tree's root").encode();

    // A builder filled with them builds the tree's own path.
    for (index, leaf) in builder.get_leaf_indices().into_iter().zip(&leaves) {
        builder
            .set_leaf(index, leaf.as_deref())
            .expect("set a leaf");
    }
    for (k, node) in nodes.iter().enumerate() {
        builder
            .set_node_at_index(k, node.as_deref())
            .expect("set a node");
    }
    builder.set_root(&root).expect("set the root");
    let indices = builder.get_leaf_indices();
    let built =
        CurveTreeWithBackend::<L, M, C, LeafPathBuilder<L, M, C>, crate::WasmError>::new_with_backend(
            builder,
        )
        .expect("a builder tree");
    let path = built
        .get_path_and_root(leaf_index, None)
        .expect("the builder builds the path")
        .encode();
    let expected = tree
        .get_path_and_root(leaf_index, None)
        .expect("the tree's path")
        .encode();
    assert_eq!(path, expected, "the builder's path is the tree's");

    let list = |items: Vec<String>| format!("[{}]", items.join(", "));
    let mut members = vec![
        format!("\"leafIndex\": {leaf_index}"),
        format!("\"height\": {height}"),
        format!("\"blockNumber\": {block_number}"),
        format!(
            "\"leafIndices\": {}",
            list(indices.iter().map(|i| i.to_string()).collect())
        ),
        format!(
            "\"leaves\": {}",
            list(leaves.into_iter().map(json_hex).collect())
        ),
        format!(
            "\"nodes\": {}",
            list(nodes.into_iter().map(json_hex).collect())
        ),
        format!("\"root\": {}", json_hex(Some(root))),
        format!("\"pathAndRoot\": {}", json_hex(Some(path))),
    ];
    members.extend(extra(&built));
    members.join(",\n  ")
}

#[test]
#[ignore = "writes tests/fixtures/leaf_path/; run it by hand to regenerate them"]
fn dump_leaf_path_fixtures() {
    let mut rng = ChaCha20Rng::seed_from_u64(LEAF_PATH_FIXTURES_SEED);
    let dir = fixtures_dir().join("leaf_path");
    std::fs::create_dir_all(&dir).expect("create tests/fixtures/leaf_path");
    let write_json = |name: &str, members: String| {
        std::fs::write(dir.join(name), format!("{{\n  {members}\n}}\n")).expect("write the fixture")
    };

    let seed = MasterSeed::from_mnemonic(ISSUER_MNEMONIC.to_string(), None).unwrap();
    let mut ledger = TestLedger::new();
    for _ in 0..3 {
        ledger.create_asset(&[], &[]);
    }
    let asset_leaf = *ledger.asset_leaves.get(&1).expect("asset 1");
    let members = leaf_path_fixture(
        &ledger.asset_tree.tree,
        asset_leaf,
        polymesh_dart::ASSET_TREE_HEIGHT,
        |built| {
            let path = built
                .get_path_to_leaf(asset_leaf, 0, None)
                .expect("the builder builds the path alone");
            let path = polymesh_dart::WrappedCanonical::wrap(&path).expect("wrap the path");
            vec![format!("\"path\": {}", json_hex(Some(path.encode())))]
        },
    );
    write_json("asset.json", members);

    let mut leaf_indices = vec![];
    for account in 0..3 {
        let keys = seed.derive_account_keys_at(account).unwrap().inner.clone();
        let (registration, _) = NativeAccountAssetRegistrationProof::<()>::new(
            &mut rng,
            &keys,
            0,
            0,
            &DID,
            polymesh_dart::curve_tree::get_account_curve_tree_parameters(),
            None,
        )
        .expect("registration proof");
        leaf_indices.push(ledger.insert_account_leaf(&registration.account_state_commitment));
    }
    let members = leaf_path_fixture(
        &ledger.account_tree,
        leaf_indices[1],
        polymesh_dart::ACCOUNT_TREE_HEIGHT,
        |_| vec![],
    );
    write_json("account.json", members);
}

#[test]
#[ignore = "writes tests/fixtures/fee/; run it by hand to regenerate them"]
fn dump_fee_fixtures() {
    let mut rng = rand::rngs::OsRng;
    let dir = fixtures_dir().join("fee");
    std::fs::create_dir_all(&dir).expect("create tests/fixtures/fee");

    let mut ledger = TestLedger::new();
    let issuer_keys = MasterSeed::from_mnemonic(ISSUER_MNEMONIC.to_string(), None)
        .expect("valid mnemonic")
        .derive_account_keys_at(0)
        .expect("valid account");
    let issuer = issuer_keys.inner.clone();
    let did = IdentityId(DID);
    let (state, _rho_randomness) =
        derive_initial_fee_state(&issuer.acct, &did, 1000).expect("initial fee state");
    let leaf = ledger.insert_fee_leaf(&state.current_commitment().expect("commitment"));
    let path = ledger.fee_path(leaf);
    write_hex(&dir.join("path.hex"), &path.encode());

    let mut fee_state = FeeAccountState::new(state);
    fee_state.set_leaf_index(leaf);
    write_hex(&dir.join("state.hex"), &fee_state.to_bytes());

    // A path to the same leaf at a later root block, after another fee leaf is inserted.
    let (other, _rho_randomness_other) =
        derive_initial_fee_state(&issuer.acct, &IdentityId([9u8; 32]), 5).expect("other fee state");
    ledger.insert_fee_leaf(&other.current_commitment().expect("commitment"));
    let later_path = ledger.fee_path(leaf);
    write_hex(&dir.join("path_later.hex"), &later_path.encode());

    // An instant settlement bundle, for `BatchedProofsBuilder.addInstantSettlement`.
    let auditor = fixed_keys("auditor").public_keys();
    let asset = ledger.create_asset(&[], &[auditor.enc]);
    let mut sender = Holder::register_keys(&mut ledger, issuer, &asset);
    let mut receiver = Holder::register(&mut ledger, "fee-fixture-receiver", &asset);
    let mint_proof = mint(&ledger, &mut sender, 1000);
    sender.commit(&mut ledger, &mint_proof);
    let settlement = settlement_proof(&ledger, &sender, &receiver, &asset, 250);
    let leg_ref = LegRef::new(settlement.settlement_ref(), 0);
    let leg_enc = settlement.legs[0].leg_enc().clone();
    let ctx = polymesh_dart::non_relayer_batch_proof_context(&[5u8; 32]);
    let sender_path = ledger.account_path(sender.leaf_index);
    let sender_proof = NativeInstantSenderAffirmationProof::new_with_context(
        &mut rng,
        &sender.keys,
        &leg_ref,
        &ctx,
        250,
        &leg_enc,
        &mut sender.state,
        &sender_path,
    )
    .expect("instant sender affirmation");
    let receiver_path = ledger.account_path(receiver.leaf_index);
    let receiver_proof = NativeInstantReceiverAffirmationProof::new_with_context(
        &mut rng,
        &receiver.keys,
        &leg_ref,
        &ctx,
        250,
        &leg_enc,
        &mut receiver.state,
        &receiver_path,
    )
    .expect("instant receiver affirmation");
    write_hex(
        &dir.join("instant_sender_proof.hex"),
        &sender_proof.encode(),
    );
    write_hex(
        &dir.join("instant_receiver_proof.hex"),
        &receiver_proof.encode(),
    );
    let mut builder = NativeInstantSettlementProofBuilder::new(settlement);
    builder
        .add_leg(sender_proof, receiver_proof)
        .expect("add leg");
    let bundle = builder.build().expect("instant settlement bundle");
    write_hex(&dir.join("instant_settlement_proof.hex"), &bundle.encode());
}

#[test]
#[ignore = "writes tests/vectors/fee-recovery-v1.json; run it by hand to regenerate them"]
fn dump_fee_recovery_vectors() {
    let keys_wrapper = MasterSeed::from_mnemonic(ISSUER_MNEMONIC.to_string(), None)
        .expect("valid mnemonic")
        .derive_account_keys_at(0)
        .expect("valid account");
    let keys = keys_wrapper.inner.clone();
    let did = IdentityId(DID);
    let (mut state, _rho_randomness) =
        derive_initial_fee_state(&keys.acct, &did, 1000).expect("initial fee state");
    let snapshot = |label: &str, state: &polymesh_dart::FeeAccountAssetState| {
        serde_json::json!({
            "label": label,
            "commitmentHex": hex_encode(
                &state.current_commitment().expect("commitment").encode()),
            "nullifierHex": hex_encode(
                &state.current_state.nullifier().expect("nullifier").encode()),
        })
    };
    let mut states = vec![snapshot("registration", &state)];
    state.topup(250).expect("top-up");
    state.commit_pending_state().expect("commit top-up");
    states.push(snapshot("topup", &state));
    state.get_payment_state(400).expect("payment");
    state.commit_pending_state().expect("commit payment");
    states.push(snapshot("payment", &state));

    let file = serde_json::json!({
        "version": 1,
        "description": "Polymesh DART fee account state recovery test vectors (polymesh-dart-wasm). The account keys are derived from `mnemonic` (BIP-39, empty passphrase) at path m/44'/595'/{account}'/0/0. `deriveFeeAccountState(amount, did)` gives the initial fee state: `states[0]` is its commitment and nullifier. A top-up of `topupAmount` leaves `states[1]`, a payment of `paymentAmount` leaves `states[2]`; each state's nullifier is the one the next update publishes. Commitments and nullifiers are `0x` + the lowercase hex of their 32-byte SCALE encoding.",
        "mnemonic": ISSUER_MNEMONIC,
        "account": 0,
        "did": hex_encode(&DID),
        "amount": 1000,
        "topupAmount": 250,
        "paymentAmount": 400,
        "states": states,
    });
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vectors/fee-recovery-v1.json");
    std::fs::write(
        &path,
        serde_json::to_string_pretty(&file).expect("json") + "\n",
    )
    .expect("write the fee recovery vectors");
}
