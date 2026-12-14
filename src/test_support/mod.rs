//! An in-memory DART ledger for native tests.
//!
//! `TestLedger` holds an account curve tree and an asset curve tree in memory, and verifies proofs
//! against them the way the chain does, so native tests can build real proofs against real tree
//! roots and check that they verify.
//!
//! Ported, cut down to what the tests need, from `DartChainState` and `DartProverAccountTree` in
//! `tests/common/mod.rs` of polymesh-dart (tag `dart-v1.0.1`, commit 022cee3), GPL-3.0 like this
//! crate. The signer, owner, nullifier and settlement-status bookkeeping is left out: `verify_*`
//! only checks the proof, and the test decides what goes into the account tree.
//!
//! One leaf insertion (or asset creation) is one block. As in DART's `DartChainState::end_block`,
//! the ledger moves both trees to the new block *before* changing them, then stores both roots
//! under it. So a path taken afterwards is against a root the verifier can find, and the roots of
//! earlier blocks are never overwritten: proofs built against them keep verifying.

use std::collections::BTreeMap;

use polymesh_dart::{
    curve_tree::{
        AccountTreeConfig, AssetCurveTree, AssetTreeConfig, CurveTreeWithBackend,
        FeeAccountTreeConfig,
    },
    AccountAssetRegistrationProof as NativeAccountAssetRegistrationProof,
    AccountAssetState as NativeAccountAssetState, AccountKeys as NativeAccountKeys,
    AccountPublicKeys as NativeAccountPublicKeys, AccountStateCommitment, AccountStateUpdate,
    AssetId, AssetMintingProof as NativeAssetMintingProof, AssetPkTLookup,
    AssetState as NativeAssetState,
    BatchedFeeAccountTopupProof as NativeBatchedFeeAccountTopupProof, BlockNumber,
    EncryptedAccountState, EncryptionPublicKey as NativeEncryptionPublicKey, Error,
    FeeAccountStateCommitment, FeePaymentWithBatchedProofs as NativeFeePaymentWithBatchedProofs,
    InstantReceiverAffirmationProof as NativeInstantReceiverAffirmationProof,
    InstantSenderAffirmationProof as NativeInstantSenderAffirmationProof,
    InstantSettlementProof as NativeInstantSettlementProof, LeafIndex, LegBuilder, LegConfig,
    LegEncrypted as NativeLegEncrypted, LegRef, MasterSeed as NativeMasterSeed,
    ReceiverAffirmationProof as NativeReceiverAffirmationProof,
    ReceiverClaimProof as NativeReceiverClaimProof,
    ReceiverRevertAffirmationProof as NativeReceiverRevertAffirmationProof,
    SenderAffirmationProof as NativeSenderAffirmationProof,
    SenderCounterUpdateProof as NativeSenderCounterUpdateProof,
    SenderRevertAffirmationProof as NativeSenderRevertAffirmationProof, SettlementBuilder,
    SettlementProof as NativeSettlementProof, ACCOUNT_TREE_HEIGHT, ACCOUNT_TREE_L, ACCOUNT_TREE_M,
    ASSET_TREE_L, ASSET_TREE_M, FEE_ACCOUNT_TREE_HEIGHT, FEE_ACCOUNT_TREE_L, FEE_ACCOUNT_TREE_M,
};
use sha2::{Digest, Sha256};

use crate::{
    NativeAccountLeafPathAndRoot, NativeAssetLeafPathAndRoot, NativeFeeAccountLeafPathAndRoot,
};

#[cfg(test)]
mod fixtures;

/// A plain object with the properties `fields`.
pub(crate) fn object(fields: &[(&str, wasm_bindgen::JsValue)]) -> wasm_bindgen::JsValue {
    let object = js_sys::Object::new();
    for (name, value) in fields {
        js_sys::Reflect::set(&object, &(*name).into(), value).unwrap();
    }
    object.into()
}

/// The `code` and `message` of a thrown `DartWasmError`, after checking that it is one.
pub(crate) fn dart_error(err: wasm_bindgen::JsValue) -> (String, String) {
    use wasm_bindgen::JsCast;
    let err: js_sys::Error = err.dyn_into().expect("errors are Error objects");
    assert_eq!(String::from(err.name()), "DartWasmError");
    let code = js_sys::Reflect::get(&err, &"code".into())
        .unwrap()
        .as_string()
        .expect("code is a string");
    (code, String::from(err.message()))
}

/// The identity (DID bytes) that `Holder::register` and `mint` build proofs with.
pub(crate) const DID: [u8; 32] = [7u8; 32];

/// The derivation path `fixed_keys` derives at: account 0 of `m/44'/595'/{account}'/0/0`.
const FIXED_KEYS_PATH: &str = "m/44'/595'/0'/0/0";

/// Deterministic account keys for `label`: the master seed is `"0x"` + the hex of
/// SHA-256(`label`), and the keys are derived at `m/44'/595'/0'/0/0`.
pub fn fixed_keys(label: &str) -> NativeAccountKeys {
    let seed = format!("0x{}", hex::encode(Sha256::digest(label.as_bytes())));
    NativeMasterSeed::from_seed(&seed)
        .expect("a 32-byte hex seed is valid")
        .derive_account_keys(FIXED_KEYS_PATH)
        .expect("the fixed path is valid")
}

/// An in-memory account tree, asset tree and fee account tree that proofs are built against and
/// verified with.
pub struct TestLedger {
    block_number: BlockNumber,
    account_tree: CurveTreeWithBackend<ACCOUNT_TREE_L, ACCOUNT_TREE_M, AccountTreeConfig>,
    asset_tree: AssetCurveTree,
    fee_tree: CurveTreeWithBackend<FEE_ACCOUNT_TREE_L, FEE_ACCOUNT_TREE_M, FeeAccountTreeConfig>,
    asset_leaves: BTreeMap<AssetId, LeafIndex>,
    next_asset_id: AssetId,
}

impl Default for TestLedger {
    fn default() -> Self {
        Self::new()
    }
}

impl TestLedger {
    /// An empty ledger at block 0, with both trees' empty roots stored.
    pub fn new() -> TestLedger {
        let mut ledger = TestLedger {
            block_number: 0,
            account_tree: CurveTreeWithBackend::new(ACCOUNT_TREE_HEIGHT)
                .expect("create the account tree"),
            asset_tree: AssetCurveTree::new().expect("create the asset tree"),
            fee_tree: CurveTreeWithBackend::new(FEE_ACCOUNT_TREE_HEIGHT)
                .expect("create the fee account tree"),
            asset_leaves: BTreeMap::new(),
            next_asset_id: 0,
        };
        ledger.set_block_numbers();
        ledger.store_roots();
        ledger
    }

    /// The current block number: the block of the newest stored roots.
    pub fn block_number(&self) -> BlockNumber {
        self.block_number
    }

    /// Moves both trees to the next block without storing roots. Trees must only be changed after
    /// this: the backend stores a changed tree's root under its current block, which would
    /// otherwise overwrite the root of a block that paths were already taken from.
    fn next_block(&mut self) {
        self.block_number += 1;
        self.set_block_numbers();
    }

    fn set_block_numbers(&mut self) {
        self.account_tree
            .set_block_number(self.block_number)
            .expect("set the account tree block");
        self.asset_tree
            .set_block_number(self.block_number)
            .expect("set the asset tree block");
        self.fee_tree
            .set_block_number(self.block_number)
            .expect("set the fee account tree block");
    }

    /// Stores all trees' current roots under the current block.
    fn store_roots(&mut self) {
        self.account_tree
            .store_root()
            .expect("store the account tree root");
        self.asset_tree
            .store_root()
            .expect("store the asset tree root");
        self.fee_tree
            .store_root()
            .expect("store the fee account tree root");
    }

    /// Creates an asset with the next asset ID (0, 1, ...) and adds it to the asset tree in a new
    /// block.
    pub fn create_asset(
        &mut self,
        mediators: &[NativeAccountPublicKeys],
        auditors: &[NativeEncryptionPublicKey],
    ) -> NativeAssetState {
        let asset_id = self.next_asset_id;
        self.next_asset_id += 1;
        let mediators = mediators
            .iter()
            .map(|keys| (keys.acct, keys.enc))
            .collect::<Vec<_>>();
        let state = NativeAssetState::new::<()>(asset_id, &mediators, auditors)
            .expect("build the asset state");
        self.next_block();
        let leaf_index = self
            .asset_tree
            .set_asset_state(state.clone())
            .expect("add the asset to the asset tree");
        self.asset_leaves.insert(asset_id, leaf_index);
        self.store_roots();
        state
    }

    /// Adds an account state commitment to the account tree in a new block and returns the leaf
    /// index.
    pub fn insert_account_leaf(&mut self, c: &AccountStateCommitment) -> u64 {
        let leaf = c.as_leaf_value().expect("commitment is a valid leaf");
        self.next_block();
        let leaf_index = self
            .account_tree
            .insert_leaf(leaf)
            .expect("insert the account leaf");
        self.store_roots();
        leaf_index
    }

    /// The path from account leaf `leaf_index` to the current root.
    pub fn account_path(&self, leaf_index: u64) -> NativeAccountLeafPathAndRoot {
        self.account_tree
            .get_path_and_root(leaf_index, None)
            .expect("account leaf exists")
    }

    /// Adds a fee account state commitment to the fee account tree in a new block and returns the
    /// leaf index.
    pub fn insert_fee_leaf(&mut self, c: &FeeAccountStateCommitment) -> u64 {
        let leaf = c.as_leaf_value().expect("commitment is a valid leaf");
        self.next_block();
        let leaf_index = self
            .fee_tree
            .insert_leaf(leaf)
            .expect("insert the fee leaf");
        self.store_roots();
        leaf_index
    }

    /// The path from fee account leaf `leaf_index` to the current root.
    pub fn fee_path(&self, leaf_index: u64) -> NativeFeeAccountLeafPathAndRoot {
        self.fee_tree
            .get_path_and_root(leaf_index, None)
            .expect("fee leaf exists")
    }

    /// The path from asset `asset_id`'s leaf to the current root.
    pub fn asset_path(&self, asset_id: AssetId) -> NativeAssetLeafPathAndRoot {
        let leaf_index = *self
            .asset_leaves
            .get(&asset_id)
            .expect("asset was created by this ledger");
        self.asset_tree
            .tree
            .get_path_and_root(leaf_index, None)
            .expect("asset leaf exists")
    }

    /// The asset tree, for building settlement proofs (`SettlementBuilder::encrypt_and_prove`).
    pub fn asset_tree(&self) -> &CurveTreeWithBackend<ASSET_TREE_L, ASSET_TREE_M, AssetTreeConfig> {
        &self.asset_tree.tree
    }

    /// Verifies an account asset registration proof made by `identity` (the DID bytes the proof
    /// was built with) against the asset trustee keys in `trustee_keys`. Returns the proof's
    /// escrow when `trustee_keys` has a key for its asset.
    ///
    /// Unlike the other `verify_*` methods, it checks no tree root: a registration proves no
    /// account tree membership (it makes the account's first leaf), so only the tree's parameters
    /// are used.
    pub fn verify_registration(
        &self,
        proof: &NativeAccountAssetRegistrationProof,
        identity: &[u8],
        trustee_keys: &AssetPkTLookup,
    ) -> Result<Option<EncryptedAccountState>, Error> {
        proof.verify(
            identity,
            self.account_tree.parameters(),
            &mut rand::rngs::OsRng,
            trustee_keys,
        )
    }

    /// Verifies a minting proof made by `identity` against the account tree's stored roots.
    pub fn verify_minting(
        &self,
        proof: &NativeAssetMintingProof,
        identity: &[u8],
    ) -> Result<(), Error> {
        proof.verify(identity, &self.account_tree, &mut rand::rngs::OsRng)
    }

    /// Verifies a batched fee account top-up proof made with context `ctx` against the fee
    /// tree's stored roots.
    pub fn verify_fee_topup(
        &self,
        batch: &NativeBatchedFeeAccountTopupProof,
        ctx: &[u8],
    ) -> Result<(), Error> {
        batch.verify(&mut rand::rngs::OsRng, ctx, &self.fee_tree)
    }

    /// Verifies a fee payment (and its batch context) for `identity` against the fee tree's
    /// stored roots.
    pub fn verify_fee_payment(
        &self,
        payment: &NativeFeePaymentWithBatchedProofs,
        identity: Option<&[u8]>,
    ) -> Result<(), Error> {
        payment.verify_fee_payment(&mut rand::rngs::OsRng, identity, &self.fee_tree)
    }

    /// Verifies a sender affirmation proof for the leg encrypted as `leg_enc` made with proof
    /// context `ctx`, against the account tree's stored roots.
    pub fn verify_sender_affirmation_with_context(
        &self,
        proof: &NativeSenderAffirmationProof,
        leg_enc: &NativeLegEncrypted,
        ctx: &[u8],
    ) -> Result<(), Error> {
        proof.verify_with_context(ctx, leg_enc, &self.account_tree, &mut rand::rngs::OsRng)
    }

    /// Verifies a settlement proof against the asset tree's stored roots.
    pub fn verify_settlement(&self, proof: &NativeSettlementProof) -> Result<(), Error> {
        proof.verify(
            &self.asset_tree.tree,
            self.asset_tree.get_key_lookup(),
            &mut rand::rngs::OsRng,
        )
    }

    /// Verifies a sender affirmation proof for the leg encrypted as `leg_enc`.
    pub fn verify_sender_affirmation(
        &self,
        proof: &NativeSenderAffirmationProof,
        leg_enc: &NativeLegEncrypted,
    ) -> Result<(), Error> {
        proof.verify(leg_enc, &self.account_tree, &mut rand::rngs::OsRng)
    }

    /// Verifies a receiver affirmation proof for the leg encrypted as `leg_enc`.
    pub fn verify_receiver_affirmation(
        &self,
        proof: &NativeReceiverAffirmationProof,
        leg_enc: &NativeLegEncrypted,
    ) -> Result<(), Error> {
        proof.verify(leg_enc, &self.account_tree, &mut rand::rngs::OsRng)
    }

    /// Verifies a receiver claim proof for the leg encrypted as `leg_enc`.
    pub fn verify_claim(
        &self,
        proof: &NativeReceiverClaimProof,
        leg_enc: &NativeLegEncrypted,
    ) -> Result<(), Error> {
        proof.verify(leg_enc, &self.account_tree, &mut rand::rngs::OsRng)
    }

    /// Verifies a sender counter update proof for the leg encrypted as `leg_enc`.
    pub fn verify_counter_update(
        &self,
        proof: &NativeSenderCounterUpdateProof,
        leg_enc: &NativeLegEncrypted,
    ) -> Result<(), Error> {
        proof.verify(leg_enc, &self.account_tree, &mut rand::rngs::OsRng)
    }

    /// Verifies a sender revert proof for the leg encrypted as `leg_enc`.
    pub fn verify_sender_revert(
        &self,
        proof: &NativeSenderRevertAffirmationProof,
        leg_enc: &NativeLegEncrypted,
    ) -> Result<(), Error> {
        proof.verify(leg_enc, &self.account_tree, &mut rand::rngs::OsRng)
    }

    /// Verifies a receiver revert proof for the leg encrypted as `leg_enc`.
    pub fn verify_receiver_revert(
        &self,
        proof: &NativeReceiverRevertAffirmationProof,
        leg_enc: &NativeLegEncrypted,
    ) -> Result<(), Error> {
        proof.verify(leg_enc, &self.account_tree, &mut rand::rngs::OsRng)
    }

    /// Verifies an instant sender affirmation proof for the leg encrypted as `leg_enc`.
    pub fn verify_instant_sender_affirmation(
        &self,
        proof: &NativeInstantSenderAffirmationProof,
        leg_enc: &NativeLegEncrypted,
    ) -> Result<(), Error> {
        proof.verify(leg_enc, &self.account_tree, &mut rand::rngs::OsRng)
    }

    /// Verifies an instant receiver affirmation proof for the leg encrypted as `leg_enc`.
    pub fn verify_instant_receiver_affirmation(
        &self,
        proof: &NativeInstantReceiverAffirmationProof,
        leg_enc: &NativeLegEncrypted,
    ) -> Result<(), Error> {
        proof.verify(leg_enc, &self.account_tree, &mut rand::rngs::OsRng)
    }

    /// Verifies an instant settlement proof as the chain's `executeInstantSettlement` does, with
    /// the submission context `ctx`, with DART's whole-bundle verifier. The settlement and leg
    /// status bookkeeping is left out.
    pub fn verify_instant_settlement(
        &self,
        proof: &NativeInstantSettlementProof,
        ctx: &[u8],
    ) -> Result<(), Error> {
        proof.verify_with_context(
            ctx,
            &self.asset_tree.tree,
            &self.account_tree,
            self.asset_tree.get_key_lookup(),
            &mut rand::rngs::OsRng,
        )
    }
}

/// An account registered for an asset: its keys, its asset state and its current account tree leaf.
pub(crate) struct Holder {
    pub(crate) keys: NativeAccountKeys,
    pub(crate) state: NativeAccountAssetState,
    pub(crate) leaf_index: u64,
}

impl Holder {
    /// Registers `fixed_keys(label)` for `asset` as `DID`, checks the registration verifies, and
    /// adds the account state commitment to the ledger.
    pub(crate) fn register(
        ledger: &mut TestLedger,
        label: &str,
        asset: &NativeAssetState,
    ) -> Holder {
        Holder::register_keys(ledger, fixed_keys(label), asset)
    }

    /// [`Holder::register`] with the given keys.
    pub(crate) fn register_keys(
        ledger: &mut TestLedger,
        keys: NativeAccountKeys,
        asset: &NativeAssetState,
    ) -> Holder {
        let (proof, state) = NativeAccountAssetRegistrationProof::new(
            &mut rand::rngs::OsRng,
            &keys,
            asset.asset_id,
            0,
            &DID,
            polymesh_dart::curve_tree::get_account_curve_tree_parameters(),
            None,
        )
        .expect("registration proof");
        ledger
            .verify_registration(&proof, &DID, &AssetPkTLookup::default())
            .expect("registration verifies");
        let leaf_index = ledger.insert_account_leaf(&proof.account_state_commitment);
        Holder {
            keys,
            state,
            leaf_index,
        }
    }

    /// Commits the pending state that `update` (the last proof) made and adds its new commitment
    /// to the ledger.
    pub(crate) fn commit(&mut self, ledger: &mut TestLedger, update: &impl AccountStateUpdate) {
        self.state.commit_pending_state().expect("commit");
        self.leaf_index = ledger.insert_account_leaf(&update.account_state_commitment());
    }
}

/// Builds a one-leg settlement of `amount` from `sender` to `receiver`, checks it verifies, and
/// returns the leg's reference and encryption.
pub(crate) fn settle(
    ledger: &TestLedger,
    sender: &Holder,
    receiver: &Holder,
    asset: &NativeAssetState,
    amount: u64,
) -> (LegRef, NativeLegEncrypted) {
    let proof = settlement_proof(ledger, sender, receiver, asset, amount);
    let leg_enc = proof.legs[0].leg_enc().clone();
    (LegRef::new(proof.settlement_ref(), 0), leg_enc)
}

/// The settlement proof [`settle`] builds and checks.
pub(crate) fn settlement_proof(
    ledger: &TestLedger,
    sender: &Holder,
    receiver: &Holder,
    asset: &NativeAssetState,
    amount: u64,
) -> NativeSettlementProof {
    let proof = SettlementBuilder::<()>::new(b"test")
        .leg(LegBuilder {
            sender: sender.keys.public_keys(),
            receiver: receiver.keys.public_keys(),
            asset: asset.clone(),
            amount,
            config: LegConfig::default(),
            public_enc_keys: vec![],
        })
        .encrypt_and_prove(&mut rand::rngs::OsRng, ledger.asset_tree())
        .expect("settlement proof");
    ledger
        .verify_settlement(&proof)
        .expect("settlement verifies");
    proof
}

/// A ledger with one asset, audited by `fixed_keys("auditor")`, and two accounts registered for
/// it, labelled `sender` and `receiver`.
pub(crate) fn setup(
    sender: &str,
    receiver: &str,
) -> (TestLedger, NativeAssetState, Holder, Holder) {
    let mut ledger = TestLedger::new();
    let auditor = fixed_keys("auditor").public_keys();
    let asset = ledger.create_asset(&[], &[auditor.enc]);
    let sender = Holder::register(&mut ledger, sender, &asset);
    let receiver = Holder::register(&mut ledger, receiver, &asset);
    (ledger, asset, sender, receiver)
}

/// [`setup`], but the asset also has `fixed_keys(mediator)` as its mediator, whose keys are
/// returned last.
pub(crate) fn setup_with_mediator(
    sender: &str,
    receiver: &str,
    mediator: &str,
) -> (
    TestLedger,
    NativeAssetState,
    Holder,
    Holder,
    NativeAccountKeys,
) {
    let mut ledger = TestLedger::new();
    let auditor = fixed_keys("auditor").public_keys();
    let mediator = fixed_keys(mediator);
    let asset = ledger.create_asset(&[mediator.public_keys()], &[auditor.enc]);
    let sender = Holder::register(&mut ledger, sender, &asset);
    let receiver = Holder::register(&mut ledger, receiver, &asset);
    (ledger, asset, sender, receiver, mediator)
}

/// A minting proof of `amount` for `holder` as `DID`, against the ledger's current root. It is
/// neither verified nor committed.
pub(crate) fn mint(
    ledger: &TestLedger,
    holder: &mut Holder,
    amount: u64,
) -> NativeAssetMintingProof {
    let path = ledger.account_path(holder.leaf_index);
    NativeAssetMintingProof::new(
        &mut rand::rngs::OsRng,
        &holder.keys,
        &DID,
        &mut holder.state,
        &path,
        amount,
    )
    .expect("minting proof")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn register_mint_and_verify() {
        let mut rng = rand::rngs::OsRng;
        let mut ledger = TestLedger::new();
        let issuer = fixed_keys("issuer");
        let asset = ledger.create_asset(&[], &[]);

        let (registration, mut state) = NativeAccountAssetRegistrationProof::new(
            &mut rng,
            &issuer,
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
            NativeAssetMintingProof::new(&mut rng, &issuer, &DID, &mut state, &path, 1000)
                .expect("minting proof");
        let result = ledger.verify_minting(&minting, &DID);
        assert!(result.is_ok(), "minting proof should verify: {result:?}");
        assert!(
            ledger.verify_minting(&minting, &[8u8; 32]).is_err(),
            "a minting proof must not verify for another identity"
        );
    }

    #[test]
    fn fixed_keys_are_deterministic_per_label() {
        let a = fixed_keys("issuer").public_keys();
        assert_eq!(a, fixed_keys("issuer").public_keys());
        assert_ne!(a, fixed_keys("investor").public_keys());
    }

    #[test]
    fn old_proofs_still_verify_after_later_blocks() {
        let (mut ledger, asset, mut issuer, investor) = setup("issuer", "investor");
        let minting = mint(&ledger, &mut issuer, 1000);
        let settlement = SettlementBuilder::<()>::new(b"test")
            .leg(LegBuilder {
                sender: issuer.keys.public_keys(),
                receiver: investor.keys.public_keys(),
                asset: asset.clone(),
                amount: 10,
                config: LegConfig::default(),
                public_enc_keys: vec![],
            })
            .encrypt_and_prove(&mut rand::rngs::OsRng, ledger.asset_tree())
            .expect("settlement proof");
        ledger
            .verify_minting(&minting, &DID)
            .expect("mint verifies");
        ledger
            .verify_settlement(&settlement)
            .expect("settlement verifies");

        // Later blocks change both trees: a new account leaf, then a new asset.
        Holder::register(&mut ledger, "latecomer", &asset);
        ledger.create_asset(&[], &[]);

        let result = ledger.verify_minting(&minting, &DID);
        assert!(
            result.is_ok(),
            "old minting proof should verify: {result:?}"
        );
        let result = ledger.verify_settlement(&settlement);
        assert!(
            result.is_ok(),
            "old settlement proof should verify: {result:?}"
        );
    }

    #[test]
    fn proofs_do_not_verify_against_other_roots() {
        let (ledger, _, mut issuer, _) = setup("issuer", "investor");
        let minting = mint(&ledger, &mut issuer, 1000);
        ledger
            .verify_minting(&minting, &DID)
            .expect("mint verifies");

        // The same steps with other accounts: same block numbers, different account roots.
        let (other, ..) = setup("other issuer", "other investor");
        assert_eq!(other.block_number(), ledger.block_number());
        assert!(
            other.verify_minting(&minting, &DID).is_err(),
            "a minting proof must not verify against another tree's root"
        );
        // A fresh ledger has no root stored for the proof's block.
        assert!(TestLedger::new().verify_minting(&minting, &DID).is_err());
    }

    #[test]
    fn affirmation_does_not_verify_for_another_leg() {
        let (mut ledger, asset, mut issuer, investor) = setup("issuer", "investor");
        let minting = mint(&ledger, &mut issuer, 1000);
        issuer.commit(&mut ledger, &minting);
        let (leg_ref, leg_enc) = settle(&ledger, &issuer, &investor, &asset, 400);
        // The same leg encrypted again: same parties, asset and amount, different ciphertext.
        let (_, other_enc) = settle(&ledger, &issuer, &investor, &asset, 400);

        let path = ledger.account_path(issuer.leaf_index);
        let proof = NativeSenderAffirmationProof::new(
            &mut rand::rngs::OsRng,
            &issuer.keys,
            &leg_ref,
            400,
            &leg_enc,
            &mut issuer.state,
            &path,
        )
        .expect("sender affirmation proof");
        ledger
            .verify_sender_affirmation(&proof, &leg_enc)
            .expect("sender affirmation verifies");
        assert!(
            ledger
                .verify_sender_affirmation(&proof, &other_enc)
                .is_err(),
            "a sender affirmation must not verify against another leg encryption"
        );
    }

    #[test]
    fn settlement_transitions_verify() {
        let mut rng = rand::rngs::OsRng;
        let (mut ledger, asset, mut issuer, mut investor) = setup("issuer", "investor");

        let minting = mint(&ledger, &mut issuer, 1000);
        ledger
            .verify_minting(&minting, &DID)
            .expect("mint verifies");
        issuer.commit(&mut ledger, &minting);

        // Leg 1: affirm, claim and update the sender counter.
        let (leg_ref, leg_enc) = settle(&ledger, &issuer, &investor, &asset, 400);

        let path = ledger.account_path(issuer.leaf_index);
        let proof = NativeSenderAffirmationProof::new(
            &mut rng,
            &issuer.keys,
            &leg_ref,
            400,
            &leg_enc,
            &mut issuer.state,
            &path,
        )
        .expect("sender affirmation proof");
        ledger
            .verify_sender_affirmation(&proof, &leg_enc)
            .expect("sender affirmation verifies");
        issuer.commit(&mut ledger, &proof);

        let path = ledger.account_path(investor.leaf_index);
        let proof = NativeReceiverAffirmationProof::new(
            &mut rng,
            &investor.keys,
            &leg_ref,
            &leg_enc,
            400,
            &mut investor.state,
            &path,
        )
        .expect("receiver affirmation proof");
        ledger
            .verify_receiver_affirmation(&proof, &leg_enc)
            .expect("receiver affirmation verifies");
        investor.commit(&mut ledger, &proof);

        let path = ledger.account_path(investor.leaf_index);
        let proof = NativeReceiverClaimProof::new(
            &mut rng,
            &investor.keys,
            &leg_ref,
            400,
            &leg_enc,
            &mut investor.state,
            &path,
        )
        .expect("claim proof");
        ledger
            .verify_claim(&proof, &leg_enc)
            .expect("claim verifies");
        investor.commit(&mut ledger, &proof);

        let path = ledger.account_path(issuer.leaf_index);
        let proof = NativeSenderCounterUpdateProof::new(
            &mut rng,
            &issuer.keys,
            &leg_ref,
            &leg_enc,
            400,
            &mut issuer.state,
            &path,
        )
        .expect("counter update proof");
        ledger
            .verify_counter_update(&proof, &leg_enc)
            .expect("counter update verifies");
        issuer.commit(&mut ledger, &proof);

        // Leg 2: the sender affirms, then reverts.
        let (leg_ref, leg_enc) = settle(&ledger, &issuer, &investor, &asset, 100);

        let path = ledger.account_path(issuer.leaf_index);
        let proof = NativeSenderAffirmationProof::new(
            &mut rng,
            &issuer.keys,
            &leg_ref,
            100,
            &leg_enc,
            &mut issuer.state,
            &path,
        )
        .expect("sender affirmation proof");
        ledger
            .verify_sender_affirmation(&proof, &leg_enc)
            .expect("sender affirmation verifies");
        issuer.commit(&mut ledger, &proof);

        let path = ledger.account_path(issuer.leaf_index);
        let proof = NativeSenderRevertAffirmationProof::new(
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
        issuer.commit(&mut ledger, &proof);

        assert_eq!(issuer.state.current_state.balance, 600);
        assert_eq!(investor.state.current_state.balance, 400);
    }
}
