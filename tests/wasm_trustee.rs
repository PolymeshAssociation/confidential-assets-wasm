//! Trustee escrow at registration and recovery with `recoverAccountAssetState`.

mod common;

use common::code;
use polymesh_dart_wasm::*;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_test::*;

const ABANDON_ABOUT: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

const VALID_DID: &str = "0x0707070707070707070707070707070707070707070707070707070707070707";

fn keys_at(account: f64) -> AccountKeys {
    MasterSeed::from_mnemonic(ABANDON_ABOUT.to_string(), None)
        .unwrap()
        .derive_account_keys(JsValue::from(account))
        .unwrap()
}

fn did() -> DidLike {
    JsValue::from_str(VALID_DID).unchecked_into()
}

/// The trustee account's key pair and public key, as registration and recovery take them.
fn trustee() -> (EncryptionKeyPair, EncryptionPublicKey) {
    let account = keys_at(1.0);
    let pair = account.encryption_key_pair();
    let public = account.public_keys().encryption_public_key();
    (pair, public)
}

fn register(trustee_key: Option<JsValue>) -> Result<AccountAssetRegistration, JsValue> {
    keys_at(0.0).account_asset_registration(JsValue::from(1), did(), None, trustee_key)
}

#[wasm_bindgen_test]
fn account_asset_registration_escrows_to_a_trustee_key() {
    let (_pair, public) = trustee();
    let escrowed = register(Some(public.into())).unwrap();
    let escrowed_proof: AccountAssetRegistrationProof = escrowed.proof();
    assert!(escrowed_proof.has_trustee_escrow().unwrap());

    let plain = register(None).unwrap();
    let plain_proof: AccountAssetRegistrationProof = plain.proof();
    assert!(!plain_proof.has_trustee_escrow().unwrap());

    let null_key = register(Some(JsValue::NULL)).unwrap();
    let null_proof: AccountAssetRegistrationProof = null_key.proof();
    assert!(!null_proof.has_trustee_escrow().unwrap());

    let undefined_key = register(Some(JsValue::UNDEFINED)).unwrap();
    let undefined_proof: AccountAssetRegistrationProof = undefined_key.proof();
    assert!(!undefined_proof.has_trustee_escrow().unwrap());
}

#[wasm_bindgen_test]
fn trustee_key_must_be_an_encryption_public_key() {
    let number = register(Some(JsValue::from(42)))
        .err()
        .expect("a number must fail");
    assert_eq!(code(number), "InvalidInput");

    let account_key = keys_at(0.0).public_keys().account_public_key();
    let wrong_class = register(Some(account_key.into()))
        .err()
        .expect("an account public key must fail");
    assert_eq!(code(wrong_class), "InvalidInput");

    let short = js_sys::Uint8Array::from(&[7u8; 31][..]).into();
    let wrong_len = register(Some(short)).err().expect("31 bytes must fail");
    assert_eq!(code(wrong_len), "DecodeFailed");
}

#[wasm_bindgen_test]
fn recover_account_asset_state_round_trip() {
    let (pair, public) = trustee();
    let registration = register(Some(public.into())).unwrap();
    let recovery: TrusteeRecovery = pair
        .recover_account_asset_state(&registration.proof(), did())
        .unwrap();
    assert_eq!(
        recovery.account_asset_state().commitment().unwrap(),
        registration.account_asset_state().commitment().unwrap()
    );
    let rho = recovery.rho().unwrap();
    assert!(rho.starts_with("0x") && rho.len() == 66, "{rho}");
    let randomness = recovery.randomness().unwrap();
    assert!(
        randomness.starts_with("0x") && randomness.len() == 66,
        "{randomness}"
    );
}

#[wasm_bindgen_test]
fn recover_without_escrow_is_invalid_input() {
    let (pair, _public) = trustee();
    let registration = register(None).unwrap();
    let err = pair
        .recover_account_asset_state(&registration.proof(), did())
        .err()
        .expect("no escrow must fail");
    assert_eq!(code(err), "InvalidInput");
}

#[wasm_bindgen_test]
fn recover_with_another_key_is_decrypt_failed() {
    let (_pair, public) = trustee();
    let registration = register(Some(public.into())).unwrap();
    let other = keys_at(2.0).encryption_key_pair();
    let err = other
        .recover_account_asset_state(&registration.proof(), did())
        .err()
        .expect("another trustee key must fail");
    assert_eq!(code(err), "DecryptFailed");
}

#[wasm_bindgen_test]
fn recover_with_another_did_is_commitment_mismatch() {
    let (pair, public) = trustee();
    let registration = register(Some(public.into())).unwrap();
    let err = pair
        .recover_account_asset_state(
            &registration.proof(),
            JsValue::from_str(&format!("0x{}", "09".repeat(32))).unchecked_into(),
        )
        .err()
        .expect("another DID must fail");
    assert_eq!(code(err), "CommitmentMismatch");
}

#[wasm_bindgen_test]
fn batched_proofs_lists_the_proofs() {
    let registration = register(None).unwrap();
    let batched: BatchedAccountAssetRegistrationProof = registration.batched_proof();
    let proofs = batched.proofs();
    assert_eq!(proofs.len(), 1);
    assert_eq!(proofs[0].to_hex(), registration.proof().to_hex());
}
