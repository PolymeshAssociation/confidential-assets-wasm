//! Trustee recovery: rebuilding an account asset state from its escrowed registration proof.

use ark_serialize::CanonicalSerialize;
use polymesh_dart::{AccountAssetState as NativeAccountAssetState, Error as DartError};
use wasm_bindgen::prelude::*;

use crate::convert::parse_did;
use crate::core::codec::hex_encode;
use crate::{
    AccountAssetRegistrationProof, AccountAssetState, DidLike, EncryptionKeyPair, WasmError,
};

/// What a trustee recovers from an escrowed account asset registration.
#[wasm_bindgen]
pub struct TrusteeRecovery {
    state: NativeAccountAssetState,
}

#[wasm_bindgen]
impl EncryptionKeyPair {
    /// Recovers the account asset state that `proof` registered, as the asset's trustee.
    /// Decrypts the escrowed `rho` and `randomness` with this key pair's secret key and checks
    /// that, with `did` as the registering identity, they open the proof's state commitment.
    /// Doesn't verify `proof`: take it from a registration the chain accepted.
    ///
    /// The first call in a fresh instance blocks for about a second building the decryption
    /// table. Later calls reuse it and block for about a quarter of a second. In a browser,
    /// run it in a Web Worker.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if `did` isn't 32 bytes as a `Uint8Array` or hex, or `proof` has
    ///   no trustee escrow.
    /// * Throws `DecryptFailed` if the escrow isn't to this key pair.
    /// * Throws `CommitmentMismatch` if the recovered state doesn't open the proof's commitment,
    ///   as with a wrong `did`.
    /// * Throws `DecodeFailed` if the proof's escrow or account keys don't decode.
    #[wasm_bindgen(js_name = recoverAccountAssetState)]
    pub fn recover_account_asset_state(
        &self,
        proof: &AccountAssetRegistrationProof,
        did: DidLike,
    ) -> Result<TrusteeRecovery, JsValue> {
        let did = parse_did(&did)?;
        let state = proof
            .inner
            .recover_registration_state(&self.inner.secret, &did.0[..])
            .map_err(trustee_error)?;
        Ok(TrusteeRecovery { state })
    }
}

#[wasm_bindgen]
impl TrusteeRecovery {
    /// The account's `rho`: `0x` and the lowercase hex of its 32-byte little-endian canonical
    /// encoding.
    pub fn rho(&self) -> Result<String, JsValue> {
        scalar_hex(&self.state.current_state.rho)
    }

    /// The account's `randomness`, encoded as `rho()` is.
    pub fn randomness(&self) -> Result<String, JsValue> {
        scalar_hex(&self.state.current_state.randomness)
    }

    /// The account asset state at registration, with no leaf index.
    #[wasm_bindgen(js_name = accountAssetState)]
    pub fn account_asset_state(&self) -> AccountAssetState {
        AccountAssetState::new(self.state.clone())
    }
}

/// `value` as `rho()` and `randomness()` encode it.
fn scalar_hex(
    value: &polymesh_dart::WrappedCanonical<polymesh_dart::PallasScalar>,
) -> Result<String, JsValue> {
    let internal = |e: String| -> JsValue { WasmError::internal(e).into() };
    let scalar = value
        .decode()
        .map_err(|e| internal(format!("Failed to decode the recovered scalar: {e}")))?;
    let mut bytes = Vec::new();
    scalar
        .serialize_compressed(&mut bytes)
        .map_err(|e| internal(format!("Failed to encode the recovered scalar: {e}")))?;
    Ok(hex_encode(&bytes))
}

/// The code of a trustee recovery failure.
fn trustee_error(e: DartError) -> WasmError {
    match e {
        DartError::NoTrusteeEscrow => WasmError::invalid_input(
            "The registration proof has no trustee escrow; check hasTrusteeEscrow()",
        ),
        DartError::EscrowChunkNotInRange(_) => {
            WasmError::decrypt_failed("The registration proof's escrow isn't to this trustee key")
        }
        DartError::EscrowCommitmentMismatch => WasmError::commitment_mismatch(
            "The recovered state doesn't open the registration commitment; check the DID",
        ),
        e => WasmError::decode_failed(format!(
            "The registration proof's escrow or account keys don't decode: {e}"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use codec::Encode as _;
    use polymesh_dart::{
        curve_tree::get_account_curve_tree_parameters, EncryptionKeyPair as NativeEncryptionKeyPair,
    };

    use crate::core::codec::hex_encode;
    use crate::recovery::upcoming_nullifiers;
    use crate::test_support::{fixed_keys, TestLedger, DID};
    use crate::ErrorCode;

    const ASSET_ID: u32 = 1;

    /// A registration proof escrowed to `trustee`, and the owner's state.
    fn escrowed_registration(
        trustee: &NativeEncryptionKeyPair,
    ) -> (
        polymesh_dart::AccountAssetRegistrationProof,
        polymesh_dart::AccountAssetState,
    ) {
        polymesh_dart::AccountAssetRegistrationProof::new(
            &mut rand::rngs::OsRng,
            &fixed_keys("issuer"),
            ASSET_ID,
            0,
            &DID,
            get_account_curve_tree_parameters(),
            Some(trustee.public),
        )
        .expect("escrowed registration proof")
    }

    fn trustee_pair() -> NativeEncryptionKeyPair {
        NativeEncryptionKeyPair::rand(&mut rand::rngs::OsRng).expect("trustee key pair")
    }

    #[test]
    fn escrowed_registration_verifies_only_with_its_trustee_key() {
        let ledger = TestLedger::new();
        let trustee = trustee_pair();
        let (proof, owner) = escrowed_registration(&trustee);

        let mut lookup = polymesh_dart::AssetPkTLookup::new();
        lookup.add(ASSET_ID, trustee.public);
        let escrow = ledger
            .verify_registration(&proof, &DID, &lookup)
            .expect("verifies with its trustee key")
            .expect("verify returns the escrow");
        let recovered = escrow
            .recover_registration_state(
                &trustee.secret,
                &proof.account,
                ASSET_ID,
                &DID,
                &proof.account_state_commitment,
            )
            .expect("trustee recovers the state from the returned escrow");
        assert_eq!(recovered.current_state, owner.current_state);
        assert!(
            ledger
                .verify_registration(&proof, &DID, &polymesh_dart::AssetPkTLookup::default())
                .is_err(),
            "no escrow key must not verify"
        );
        let mut wrong = polymesh_dart::AssetPkTLookup::new();
        wrong.add(ASSET_ID, trustee_pair().public);
        assert!(
            ledger.verify_registration(&proof, &DID, &wrong).is_err(),
            "another trustee key must not verify"
        );
    }

    #[test]
    fn recovered_state_is_the_owners() {
        let trustee = trustee_pair();
        let (proof, owner) = escrowed_registration(&trustee);
        let state = proof
            .recover_registration_state(&trustee.secret, &DID)
            .expect("trustee recovers the state");
        let recovery = TrusteeRecovery { state };
        let recovered = recovery.account_asset_state();
        assert_eq!(recovered.inner.current_state, owner.current_state);
        assert_eq!(
            upcoming_nullifiers(&recovered.inner.current_state, 3).unwrap(),
            upcoming_nullifiers(&owner.current_state, 3).unwrap()
        );
        assert_eq!(
            hex_encode(
                &recovered
                    .inner
                    .current_state
                    .commitment()
                    .expect("commitment")
                    .encode()
            ),
            hex_encode(&proof.account_state_commitment.encode())
        );
    }

    #[test]
    fn rho_and_randomness_are_the_states() {
        let trustee = trustee_pair();
        let (proof, owner) = escrowed_registration(&trustee);
        let state = proof
            .recover_registration_state(&trustee.secret, &DID)
            .expect("trustee recovers the state");
        let recovery = TrusteeRecovery { state };

        let encode = |value: &polymesh_dart::WrappedCanonical<polymesh_dart::PallasScalar>| {
            let mut bytes = Vec::new();
            value
                .decode()
                .expect("state scalar decodes")
                .serialize_compressed(&mut bytes)
                .expect("state scalar encodes");
            hex_encode(&bytes)
        };
        assert_eq!(
            recovery.rho().expect("rho"),
            encode(&owner.current_state.rho)
        );
        assert_eq!(
            recovery.randomness().expect("randomness"),
            encode(&owner.current_state.randomness)
        );
    }

    #[test]
    fn recover_without_escrow_is_invalid_input() {
        let (proof, _owner) = polymesh_dart::AccountAssetRegistrationProof::<()>::new(
            &mut rand::rngs::OsRng,
            &fixed_keys("issuer"),
            ASSET_ID,
            0,
            &DID,
            get_account_curve_tree_parameters(),
            None,
        )
        .expect("registration proof without escrow");
        let err = proof
            .recover_registration_state(&trustee_pair().secret, &DID)
            .expect_err("no escrow must fail");
        assert_eq!(trustee_error(err).code, ErrorCode::InvalidInput);
    }

    #[test]
    fn recover_with_another_key_is_decrypt_failed() {
        let trustee = trustee_pair();
        let (proof, _owner) = escrowed_registration(&trustee);
        let err = proof
            .recover_registration_state(&trustee_pair().secret, &DID)
            .expect_err("another trustee key must fail");
        assert_eq!(trustee_error(err).code, ErrorCode::DecryptFailed);
    }

    #[test]
    fn recover_with_another_did_is_commitment_mismatch() {
        let trustee = trustee_pair();
        let (proof, _owner) = escrowed_registration(&trustee);
        let err = proof
            .recover_registration_state(&trustee.secret, &[9u8; 32])
            .expect_err("another DID must fail");
        assert_eq!(trustee_error(err).code, ErrorCode::CommitmentMismatch);
    }
}
