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

use std::path::{Path, PathBuf};

use codec::Encode;
use polymesh_dart::{
    curve_tree::{CompressedLeafValue, CurveTreeWithBackend, FeeAccountTreeConfig},
    LegBuilder, LegConfig, LegRef, LegRole, LegRoleKind,
    MediatorAffirmationProof as NativeMediatorAffirmationProof,
    ReceiverAffirmationProof as NativeReceiverAffirmationProof,
    ReceiverClaimProof as NativeReceiverClaimProof,
    SenderAffirmationProof as NativeSenderAffirmationProof,
    SenderCounterUpdateProof as NativeSenderCounterUpdateProof,
    SenderRevertAffirmationProof as NativeSenderRevertAffirmationProof, SettlementBuilder,
    FEE_ACCOUNT_TREE_HEIGHT, FEE_ACCOUNT_TREE_L, FEE_ACCOUNT_TREE_M,
};

use super::{fixed_keys, mint, Holder, TestLedger};
use crate::core::codec::hex_encode;
use crate::{AccountAssetState, MasterSeed};

/// The issuer's mnemonic: the BIP-39 test vector, so the fixture is easy to recognise.
const ISSUER_MNEMONIC: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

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
