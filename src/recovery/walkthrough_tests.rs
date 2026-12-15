//! The loop of `docs/RECOVERY.md` (the recovery design's section 2, `ACCOUNT_STATE_RECOVERY.md`),
//! with the guide's step numbers, end to end, over real ledger proofs that the test ledger
//! verifies: derive the initial state, compare it with the registration leaf, compute upcoming
//! nullifiers in batches, look the updates up by nullifier prefix bucket, replay them with
//! `apply_observed`, check the final nullifier is unspent and the chain leaf at the recovered leaf
//! index, and find an untouched incoming leg with `identify_role`.

use std::collections::{BTreeMap, BTreeSet};

use polymesh_dart::{
    curve_tree::get_account_curve_tree_parameters,
    AccountAssetRegistrationProof as NativeAccountAssetRegistrationProof, AccountStateUpdate,
    EncryptionKeyPair as NativeEncryptionKeyPair, ReceiverAffirmationProof, ReceiverClaimProof,
    SenderAffirmationProof, SenderCounterUpdateProof, SenderRevertAffirmationProof,
};

use super::*;
use crate::core::codec::hex_encode;
use crate::core::decrypt::decrypt_as_mediator_or_auditor;
use crate::test_support::{fixed_keys, mint, settle, setup, Holder, TestLedger, DID};

/// One indexer row, a `ConfidentialAccountStateUpdate`. Hex values are stored in the canonical
/// form, `0x` and lowercase hex, which the host's lookups compare as plain strings.
#[derive(Clone)]
struct Row {
    kind: TransitionKind,
    nullifier_hex: String,
    leaf_value: String,
    leaf_index: u64,
    mint_amount: Option<Balance>,
    leg: Option<NativeLegEncrypted>,
}

fn row(
    kind: TransitionKind,
    update: &impl AccountStateUpdate,
    leaf_index: u64,
    mint_amount: Option<Balance>,
    leg: Option<&NativeLegEncrypted>,
) -> Row {
    Row {
        kind,
        nullifier_hex: hex_encode(&update.nullifier().encode()),
        leaf_value: hex_encode(&update.account_state_commitment().encode()),
        leaf_index,
        mint_amount,
        leg: leg.cloned(),
    }
}

/// The host's loop (steps 1 and 2), computing `batch` upcoming nullifiers at a time and fetching
/// whole prefix buckets from the "indexer" `rows`. Returns the recovered state and the number of
/// updates applied.
fn recover(
    keys: &NativeAccountKeys,
    asset_id: AssetId,
    registration_leaf: (String, u64),
    rows: &[Row],
    batch: usize,
) -> (AccountAssetState, usize) {
    // Step 1: the derived initial state is the registration leaf.
    let s0 = derive_initial_state(keys, asset_id, &IdentityId(DID), 0).unwrap();
    let mut state = AccountAssetState::new(s0);
    assert_eq!(state.commitment().unwrap(), registration_leaf.0);
    state.set_leaf_index(registration_leaf.1);

    // Step 2: replay the updates found under the upcoming nullifiers, in order.
    let mut applied = 0;
    'outer: loop {
        let upcoming = upcoming_nullifiers(&state.inner.current_state, batch).unwrap();
        let prefixes: BTreeSet<u16> = upcoming.iter().map(nullifier_prefix).collect();
        let bucket: BTreeMap<String, Row> = rows
            .iter()
            .filter(|r| {
                prefixes.contains(&nullifier_prefix(
                    &nullifier_from_hex(&r.nullifier_hex).unwrap(),
                ))
            })
            .map(|r| (r.nullifier_hex.clone(), r.clone()))
            .collect();
        for n in &upcoming {
            let Some(u) = bucket.get(&hex_encode(&n.encode())) else {
                break 'outer;
            };
            let amount = if u.kind == TransitionKind::AssetMinting {
                u.mint_amount
            } else if u.kind.takes_amount() {
                let (leg, _role) = u
                    .leg
                    .as_ref()
                    .unwrap()
                    .try_decrypt_partial(keys)
                    .unwrap()
                    .unwrap();
                Some(leg.amount)
            } else {
                None
            };
            let c = commitment_from_hex(&u.leaf_value).unwrap();
            state
                .apply_observed(u.kind, amount, &c, u.leaf_index)
                .unwrap();
            applied += 1;
        }
    }
    (state, applied)
}

#[test]
fn section_2_loop_over_real_proofs() {
    use TransitionKind::*;
    let mut rng = rand::rngs::OsRng;
    let (mut ledger, asset, mut issuer, mut investor) = setup("issuer", "investor");
    let registration = |h: &Holder| {
        (
            hex_encode(&h.state.current_state.commitment().unwrap().encode()),
            h.leaf_index,
        )
    };
    let issuer_reg = registration(&issuer);
    let investor_reg = registration(&investor);
    let mut rows = Vec::new();

    // Issuer: mint 1000.
    let p = mint(&ledger, &mut issuer, 1000);
    ledger.verify_minting(&p, &DID).unwrap();
    issuer.commit(&mut ledger, &p);
    rows.push(row(AssetMinting, &p, issuer.leaf_index, Some(1000), None));

    // Leg 1, 400 from the issuer to the investor: affirm, affirm, claim, counter update.
    let (leg_ref, leg) = settle(&ledger, &issuer, &investor, &asset, 400);
    let path = ledger.account_path(issuer.leaf_index);
    let p = SenderAffirmationProof::new(
        &mut rng,
        &issuer.keys,
        &leg_ref,
        400,
        &leg,
        &mut issuer.state,
        &path,
    )
    .unwrap();
    ledger.verify_sender_affirmation(&p, &leg).unwrap();
    issuer.commit(&mut ledger, &p);
    rows.push(row(
        SenderAffirmation,
        &p,
        issuer.leaf_index,
        None,
        Some(&leg),
    ));

    let path = ledger.account_path(investor.leaf_index);
    let p = ReceiverAffirmationProof::new(
        &mut rng,
        &investor.keys,
        &leg_ref,
        &leg,
        400,
        &mut investor.state,
        &path,
    )
    .unwrap();
    ledger.verify_receiver_affirmation(&p, &leg).unwrap();
    investor.commit(&mut ledger, &p);
    rows.push(row(
        ReceiverAffirmation,
        &p,
        investor.leaf_index,
        None,
        Some(&leg),
    ));

    let path = ledger.account_path(investor.leaf_index);
    let p = ReceiverClaimProof::new(
        &mut rng,
        &investor.keys,
        &leg_ref,
        400,
        &leg,
        &mut investor.state,
        &path,
    )
    .unwrap();
    ledger.verify_claim(&p, &leg).unwrap();
    investor.commit(&mut ledger, &p);
    rows.push(row(
        ReceiverClaim,
        &p,
        investor.leaf_index,
        None,
        Some(&leg),
    ));

    let path = ledger.account_path(issuer.leaf_index);
    let p = SenderCounterUpdateProof::new(
        &mut rng,
        &issuer.keys,
        &leg_ref,
        &leg,
        400,
        &mut issuer.state,
        &path,
    )
    .unwrap();
    ledger.verify_counter_update(&p, &leg).unwrap();
    issuer.commit(&mut ledger, &p);
    rows.push(row(
        SenderUpdateCounter,
        &p,
        issuer.leaf_index,
        None,
        Some(&leg),
    ));

    // Leg 2, 100: the issuer affirms, then reverts.
    let (leg_ref, leg) = settle(&ledger, &issuer, &investor, &asset, 100);
    let path = ledger.account_path(issuer.leaf_index);
    let p = SenderAffirmationProof::new(
        &mut rng,
        &issuer.keys,
        &leg_ref,
        100,
        &leg,
        &mut issuer.state,
        &path,
    )
    .unwrap();
    ledger.verify_sender_affirmation(&p, &leg).unwrap();
    issuer.commit(&mut ledger, &p);
    rows.push(row(
        SenderAffirmation,
        &p,
        issuer.leaf_index,
        None,
        Some(&leg),
    ));

    let path = ledger.account_path(issuer.leaf_index);
    let p = SenderRevertAffirmationProof::new(
        &mut rng,
        &issuer.keys,
        &leg_ref,
        100,
        &leg,
        &mut issuer.state,
        &path,
    )
    .unwrap();
    ledger.verify_sender_revert(&p, &leg).unwrap();
    issuer.commit(&mut ledger, &p);
    rows.push(row(
        SenderRevertAffirmation,
        &p,
        issuer.leaf_index,
        None,
        Some(&leg),
    ));

    // Leg 3, 7: the investor receives it but hasn't affirmed, so no update carries it. Step 4
    // finds it with `identify_role`.
    let (leg3_ref, leg3) = settle(&ledger, &issuer, &investor, &asset, 7);
    assert_eq!(
        identify_role(&leg3, &investor.keys).unwrap(),
        Some(Role::Receiver)
    );
    assert_eq!(
        identify_role(&leg3, &issuer.keys).unwrap(),
        Some(Role::Sender)
    );

    // The chain's account leaves by index, and its spent nullifiers.
    let mut chain_leaves: BTreeMap<u64, String> = rows
        .iter()
        .map(|r| (r.leaf_index, r.leaf_value.clone()))
        .collect();
    chain_leaves.insert(issuer_reg.1, issuer_reg.0.clone());
    chain_leaves.insert(investor_reg.1, investor_reg.0.clone());
    let spent: BTreeSet<String> = rows.iter().map(|r| r.nullifier_hex.clone()).collect();

    // Step 3 for a recovered state: its next nullifier is unspent, and the chain leaf at its leaf
    // index is its commitment.
    let check_step_3 = |s: &AccountAssetState| {
        assert!(!spent.contains(&s.nullifier().unwrap()));
        let leaf_index = s.leaf_index().unwrap();
        assert_eq!(chain_leaves[&leaf_index], s.commitment().unwrap());
    };

    for batch in [1usize, 2, 3, 32] {
        let (s, n) = recover(
            &issuer.keys,
            asset.asset_id,
            issuer_reg.clone(),
            &rows,
            batch,
        );
        assert_eq!(n, 5, "issuer, batch {}", batch);
        assert_eq!(s.inner.current_state, issuer.state.current_state);
        assert_eq!(s.leaf_index(), Some(issuer.leaf_index));
        assert_eq!(s.inner.current_state.balance, 600);
        check_step_3(&s);

        let (s, n) = recover(
            &investor.keys,
            asset.asset_id,
            investor_reg.clone(),
            &rows,
            batch,
        );
        assert_eq!(n, 2, "investor, batch {}", batch);
        assert_eq!(s.inner.current_state, investor.state.current_state);
        assert_eq!(s.leaf_index(), Some(investor.leaf_index));
        assert_eq!(s.inner.current_state.balance, 400);
        check_step_3(&s);
    }

    // The recovered state keeps transacting: a proof built from it verifies.
    let (mut s, _) = recover(&investor.keys, asset.asset_id, investor_reg, &rows, 32);
    let path = ledger.account_path(s.leaf_index().unwrap());
    let p = ReceiverAffirmationProof::new(
        &mut rng,
        &investor.keys,
        &leg3_ref,
        &leg3,
        7,
        &mut s.inner,
        &path,
    )
    .unwrap();
    ledger.verify_receiver_affirmation(&p, &leg3).unwrap();
}

#[test]
fn trustee_replays_a_mint_and_a_sender_affirmation() {
    use TransitionKind::*;

    let mut rng = rand::rngs::OsRng;
    let mut ledger = TestLedger::new();
    let auditor_keys = fixed_keys("auditor");
    let asset = ledger.create_asset(&[], &[auditor_keys.public_keys().enc]);
    let trustee = NativeEncryptionKeyPair::rand(&mut rng).unwrap();

    // The issuer registers with an escrow to the trustee.
    let issuer_keys = fixed_keys("issuer");
    let (reg_proof, issuer_state) = NativeAccountAssetRegistrationProof::new(
        &mut rng,
        &issuer_keys,
        asset.asset_id,
        0,
        &DID,
        get_account_curve_tree_parameters(),
        Some(trustee.public),
    )
    .unwrap();
    let mut lookup = polymesh_dart::AssetPkTLookup::new();
    lookup.add(asset.asset_id, trustee.public);
    ledger
        .verify_registration(&reg_proof, &DID, &lookup)
        .unwrap();
    let issuer_leaf = ledger.insert_account_leaf(&reg_proof.account_state_commitment);
    let mut issuer = Holder {
        keys: issuer_keys,
        state: issuer_state,
        leaf_index: issuer_leaf,
    };
    let investor = Holder::register(&mut ledger, "investor", &asset);

    // The issuer mints 1000, then affirms a leg of 400 as sender.
    let mint_proof = mint(&ledger, &mut issuer, 1000);
    ledger.verify_minting(&mint_proof, &DID).unwrap();
    issuer.commit(&mut ledger, &mint_proof);

    let (leg_ref, leg) = settle(&ledger, &issuer, &investor, &asset, 400);
    let path = ledger.account_path(issuer.leaf_index);
    let affirm = SenderAffirmationProof::new(
        &mut rng,
        &issuer.keys,
        &leg_ref,
        400,
        &leg,
        &mut issuer.state,
        &path,
    )
    .unwrap();
    ledger.verify_sender_affirmation(&affirm, &leg).unwrap();
    issuer.commit(&mut ledger, &affirm);

    // The trustee recovers the registration state and replays both updates: the mint amount is
    // public, the leg amount comes from the asset's auditor.
    let mut recovered = reg_proof
        .recover_registration_state(&trustee.secret, &DID)
        .unwrap();
    apply_observed_transition(
        &mut recovered,
        AssetMinting,
        Some(1000),
        &mint_proof.account_state_commitment(),
    )
    .unwrap();
    let (decrypted, _role) =
        decrypt_as_mediator_or_auditor(&leg, &auditor_keys.enc, None, None, None)
            .unwrap()
            .expect("the asset's auditor decrypts the leg");
    apply_observed_transition(
        &mut recovered,
        SenderAffirmation,
        Some(decrypted.amount),
        &affirm.account_state_commitment(),
    )
    .unwrap();

    assert_eq!(recovered.current_state, issuer.state.current_state);
    assert_eq!(
        recovered.current_state.commitment().unwrap(),
        issuer.state.current_state.commitment().unwrap()
    );
}
