//! Key-sharing bindings: `EncryptionKeyRegistrationProof` for `registerEncryptionKeys` and
//! `KeyDistributionProof` for `distributeEncryptionKey`.

mod common;

use common::code;
use polymesh_dart_wasm::*;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_test::*;

const ABANDON_ABOUT: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

const VALID_DID: &str = "0x0707070707070707070707070707070707070707070707070707070707070707";

fn keys(account: f64) -> AccountKeys {
    MasterSeed::from_mnemonic(ABANDON_ABOUT.to_string(), None)
        .unwrap()
        .derive_account_keys(JsValue::from(account))
        .unwrap()
}

fn did() -> DidLike {
    JsValue::from_str(VALID_DID).unchecked_into()
}

#[wasm_bindgen_test]
fn encryption_key_registration_round_trip() {
    let account_keys = keys(0.0);
    let proof: EncryptionKeyRegistrationProof = account_keys
        .encryption_key_registration_proof(did())
        .unwrap();
    let registered = proof.keys();
    assert_eq!(registered.len(), 1);
    assert_eq!(
        registered[0].to_hex(),
        account_keys.public_keys().encryption_public_key().to_hex()
    );
    let decoded = EncryptionKeyRegistrationProof::from_hex(&proof.to_hex()).unwrap();
    assert_eq!(decoded.to_hex(), proof.to_hex());
    let decoded_bytes = EncryptionKeyRegistrationProof::from_bytes(&proof.to_bytes()).unwrap();
    assert_eq!(decoded_bytes.to_bytes(), proof.to_bytes());
}

#[wasm_bindgen_test]
fn key_distribution_round_trip() {
    let account_keys = keys(0.0);
    let recipient_keys = keys(1.0);
    let recipient = recipient_keys.public_keys().encryption_public_key();
    let pair: EncryptionKeyPair = account_keys.encryption_key_pair();
    let proof: KeyDistributionProof = pair
        .distribute_encryption_key(JsValue::from(vec![recipient]), did())
        .unwrap();
    assert_eq!(
        proof.public_key().to_hex(),
        account_keys.public_keys().encryption_public_key().to_hex()
    );
    let recipients = proof.recipients();
    assert_eq!(recipients.len(), 1);
    assert_eq!(recipients[0].to_hex(), recipient.to_hex());
    let decoded = KeyDistributionProof::from_hex(&proof.to_hex()).unwrap();
    assert_eq!(decoded.to_hex(), proof.to_hex());
    let decoded_bytes = KeyDistributionProof::from_bytes(&proof.to_bytes()).unwrap();
    assert_eq!(decoded_bytes.to_bytes(), proof.to_bytes());

    let bad = pair.distribute_encryption_key(JsValue::from(vec![JsValue::from(42)]), did());
    assert_eq!(code(bad.err().unwrap()), "InvalidInput");

    // The recipient recovers the distributed key pair.
    let shared = proof
        .decrypt(&recipient_keys.encryption_key_pair())
        .unwrap();
    let distribution_proof = shared
        .distribute_encryption_key(JsValue::from(vec![recipient]), did())
        .unwrap();
    assert_eq!(
        distribution_proof.public_key().to_hex(),
        account_keys.public_keys().encryption_public_key().to_hex()
    );
    // A non-recipient cannot decrypt.
    let not_recipient = proof.decrypt(&pair);
    assert_eq!(code(not_recipient.err().unwrap()), "InvalidInput");

    // More than the recipient limit is rejected before proving.
    let five = (1..=5)
        .map(|i| keys(f64::from(i)).public_keys().encryption_public_key())
        .collect::<Vec<_>>();
    let too_many = pair.distribute_encryption_key(JsValue::from(five), did());
    assert_eq!(code(too_many.err().unwrap()), "InvalidInput");
}
