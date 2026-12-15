//! Fee account state recovery: rebuilding a fee account state from the keys alone.
//!
//! A host that has lost its local fee state derives the initial state
//! ([`derive_initial_fee_state`]), precomputes the nullifiers its next states will publish
//! ([`upcoming_fee_nullifiers`]), and replays each observed top-up or payment with
//! [`apply_observed_fee_transition`]. Amounts are public in the updates, so no decryption is
//! involved.

use core::str::FromStr;

use polymesh_dart::{
    dart_gens, AccountKeyPair as NativeAccountKeyPair, Balance,
    FeeAccountAssetState as NativeFeeAccountAssetState, FeeAccountState as NativeFeeAccountState,
    FeeAccountStateCommitment, FeeAccountStateNullifier, PallasScalar, FEE_ASSET_ID,
};
use polymesh_dart_common::MAX_FEE_BALANCE;

use super::{decode_32_bytes, COUNT_RANGE, MAX_UPCOMING_NULLIFIERS};
use crate::core::parse::uint_error;
use crate::{IdentityId, WasmError, WasmResult};

string_enum! {
    /// The kind of an observed fee account state update: the chain's `FeeAccountStateUpdateAction`
    /// variant. `FeeAccountRegistration` isn't one: it creates the initial state.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum FeeTransitionKind {
        /// A top-up: the balance grows by the amount.
        FeeAccountTopup,
        /// A fee payment: the balance falls by the amount.
        FeePayment,
    }
    typescript FeeTransitionKind = "The kind of an observed fee account state update, as the chain's `FeeAccountStateUpdateAction` names it. `FeeAccountRegistration` isn't one: use `AccountKeys.deriveFeeAccountState`.";
}

impl FromStr for FeeTransitionKind {
    type Err = WasmError;

    /// Parses a kind name, case-sensitively. Any other name is `UnknownTransitionKind`.
    fn from_str(s: &str) -> WasmResult<Self> {
        Self::ALL
            .into_iter()
            .find(|k| k.as_str() == s)
            .ok_or_else(|| {
                let names: Vec<&str> = Self::ALL.iter().map(|k| k.as_str()).collect();
                WasmError::unknown_transition_kind(format!(
                    "Unknown transition kind {:?}; expected one of {}",
                    s,
                    names.join(", ")
                ))
            })
    }
}

/// A fee account state commitment from its hex: `0x`, `0X` or no prefix, digits in either case,
/// and exactly 32 bytes. Bad hex is `InvalidInput`; hex of another length is `DecodeFailed`.
pub fn fee_commitment_from_hex(s: &str) -> WasmResult<FeeAccountStateCommitment> {
    decode_32_bytes(s, "fee account state commitment")
}

/// The registration state of the fee account of `keys` registered by `did` with `amount`: what
/// `feeAccountRegistration` returns, without the proof.
///
/// It is DART's `AccountKeyPair::fee_account_state` for the fee asset at counter 0 (one fee
/// account per key), given the identity bytes exactly as the registration proof passes them
/// (`&did.0[..]`); the proof's `rho_randomness` scalar is returned for its caller. The state has
/// no pending state.
///
/// # Errors
/// * `InvalidInput` if `amount` is more than DART's `MAX_FEE_BALANCE`.
/// * `Internal` if DART fails to derive the state.
pub fn derive_initial_fee_state(
    keys: &NativeAccountKeyPair,
    did: &IdentityId,
    amount: Balance,
) -> WasmResult<(NativeFeeAccountAssetState, PallasScalar)> {
    if amount > MAX_FEE_BALANCE {
        return Err(WasmError::invalid_input(format!(
            "Invalid amount: expected no more than {}, not {}",
            MAX_FEE_BALANCE, amount
        )));
    }
    keys.fee_account_state(FEE_ASSET_ID, amount, 0, &did.0[..])
        .map_err(|e| WasmError::internal(format!("Failed to derive the fee account state: {}", e)))
}

/// The nullifiers of `state` and of the `count - 1` states after it: entry `i` is the nullifier
/// of the state reached after `i` more state changes, whatever they are. Entry 0 is
/// `state.nullifier()`. `count` must be from 1 to [`MAX_UPCOMING_NULLIFIERS`], else
/// `InvalidInput`.
///
/// Every fee state change multiplies `rho` by the initial `rho` and `randomness` by the initial
/// randomness (`refresh_randomness_for_state_change`), so the sequence depends only on the keys
/// and the registration.
pub fn upcoming_fee_nullifiers(
    state: &NativeFeeAccountState,
    count: usize,
) -> WasmResult<Vec<FeeAccountStateNullifier>> {
    if !(1..=MAX_UPCOMING_NULLIFIERS).contains(&count) {
        return Err(uint_error("count", COUNT_RANGE, &count.to_string()));
    }
    let corrupted = |e: polymesh_dart::Error| {
        WasmError::internal(format!("Failed to compute nullifier: {}", e))
    };
    let (mut bp_state, _commitment) = state.bp_state().map_err(corrupted)?;
    let comm_key = dart_gens().account_comm_key();
    let mut nullifiers = Vec::with_capacity(count);
    for _ in 0..count {
        let affine = bp_state.nullifier(&comm_key);
        nullifiers.push(FeeAccountStateNullifier::from_affine(affine).map_err(corrupted)?);
        bp_state.refresh_randomness_for_state_change();
    }
    Ok(nullifiers)
}

/// Applies an observed `kind` update moving `amount` to `state` if its new commitment is
/// `expected`: the result becomes the current state, and any pending state is dropped. On any
/// error `state` is unchanged (the pending state included).
///
/// # Errors
/// * `InvalidInput` if the balance would leave 0 to `MAX_FEE_BALANCE` after the change.
/// * `CommitmentMismatch` if the result's commitment isn't `expected`.
/// * `Internal` if DART fails to compute the state change or the commitment (a corrupted state).
pub fn apply_observed_fee_transition(
    state: &mut NativeFeeAccountAssetState,
    kind: FeeTransitionKind,
    amount: Balance,
    expected: &FeeAccountStateCommitment,
) -> WasmResult<()> {
    let balance = state.current_state.balance;
    let in_range = match kind {
        FeeTransitionKind::FeeAccountTopup => balance
            .checked_add(amount)
            .is_some_and(|b| b <= MAX_FEE_BALANCE),
        FeeTransitionKind::FeePayment => amount <= balance,
    };
    if !in_range {
        return Err(WasmError::invalid_input(format!(
            "{}: the amount would take the balance out of range",
            kind
        )));
    }
    let failed =
        |e: polymesh_dart::Error| WasmError::internal(format!("Failed to apply {}: {}", kind, e));
    state.rollback_pending_state_on_error(|state| {
        let change = match kind {
            FeeTransitionKind::FeeAccountTopup => state.topup(amount),
            FeeTransitionKind::FeePayment => state.get_payment_state(amount),
        }
        .map_err(&failed)?;
        if change.commitment().map_err(&failed)? != *expected {
            return Err(WasmError::commitment_mismatch(format!(
                "The observed {} doesn't follow from this state: the update, its amount or the state is wrong",
                kind
            )));
        }
        state.commit_pending_state().map_err(&failed)?;
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::fixed_keys;
    use crate::ErrorCode;
    use codec::Encode;

    fn did() -> IdentityId {
        IdentityId([8u8; 32])
    }

    #[test]
    fn derive_initial_fee_state_matches_account_key_pair() {
        let keys = fixed_keys("fee-recovery");
        let (derived, rho_randomness) = derive_initial_fee_state(&keys.acct, &did(), 1000).unwrap();
        let (direct, direct_rho_randomness) = keys
            .acct
            .fee_account_state(FEE_ASSET_ID, 1000, 0, &did().0[..])
            .unwrap();
        assert_eq!(derived.current_state, direct.current_state);
        assert_eq!(derived.pending_state, direct.pending_state);
        assert_eq!(rho_randomness, direct_rho_randomness);
    }

    #[test]
    fn derive_initial_fee_state_rejects_an_amount_over_the_maximum() {
        let keys = fixed_keys("fee-recovery");
        let e = derive_initial_fee_state(&keys.acct, &did(), MAX_FEE_BALANCE + 1).unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidInput);
    }

    #[test]
    fn first_upcoming_fee_nullifier_is_the_current_one() {
        let keys = fixed_keys("fee-recovery");
        let (state, _rho_randomness) = derive_initial_fee_state(&keys.acct, &did(), 1000).unwrap();
        let current = state.current_state.nullifier().unwrap();
        for count in [1, 2, MAX_UPCOMING_NULLIFIERS] {
            let upcoming = upcoming_fee_nullifiers(&state.current_state, count).unwrap();
            assert_eq!(upcoming.len(), count);
            assert_eq!(upcoming[0], current);
        }
        let bad = upcoming_fee_nullifiers(&state.current_state, 0).unwrap_err();
        assert_eq!(bad.code, ErrorCode::InvalidInput);
    }

    #[test]
    fn topup_then_payment_replay_to_the_owners_state() {
        let keys = fixed_keys("fee-recovery");
        let (mut owner, _rho_randomness) =
            derive_initial_fee_state(&keys.acct, &did(), 1000).unwrap();
        let (mut recovered, _rho_randomness_again) =
            derive_initial_fee_state(&keys.acct, &did(), 1000).unwrap();

        let topup = owner.topup(250).unwrap();
        let topup_commitment = topup.commitment().unwrap();
        owner.commit_pending_state().unwrap();
        apply_observed_fee_transition(
            &mut recovered,
            FeeTransitionKind::FeeAccountTopup,
            250,
            &topup_commitment,
        )
        .unwrap();
        assert_eq!(recovered.current_state, owner.current_state);

        let payment = owner.get_payment_state(400).unwrap();
        let payment_commitment = payment.commitment().unwrap();
        owner.commit_pending_state().unwrap();
        apply_observed_fee_transition(
            &mut recovered,
            FeeTransitionKind::FeePayment,
            400,
            &payment_commitment,
        )
        .unwrap();
        assert_eq!(recovered.current_state, owner.current_state);
        assert_eq!(recovered.current_state.balance, 850);
    }

    #[test]
    fn wrong_commitment_is_a_mismatch_and_changes_nothing() {
        let keys = fixed_keys("fee-recovery");
        let (mut state, _rho_randomness) =
            derive_initial_fee_state(&keys.acct, &did(), 1000).unwrap();
        let before = state.encode();
        let (other, _rho_randomness_again) =
            derive_initial_fee_state(&keys.acct, &IdentityId([3u8; 32]), 1000).unwrap();
        let e = apply_observed_fee_transition(
            &mut state,
            FeeTransitionKind::FeeAccountTopup,
            250,
            &other.current_commitment().unwrap(),
        )
        .unwrap_err();
        assert_eq!(e.code, ErrorCode::CommitmentMismatch);
        assert_eq!(state.encode(), before);
    }

    #[test]
    fn an_amount_out_of_range_is_invalid_input() {
        let keys = fixed_keys("fee-recovery");
        let (mut state, _rho_randomness) =
            derive_initial_fee_state(&keys.acct, &did(), 1000).unwrap();
        let expected = state.current_commitment().unwrap();
        let e = apply_observed_fee_transition(
            &mut state,
            FeeTransitionKind::FeeAccountTopup,
            MAX_FEE_BALANCE,
            &expected,
        )
        .unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidInput);
        let e = apply_observed_fee_transition(
            &mut state,
            FeeTransitionKind::FeePayment,
            1001,
            &expected,
        )
        .unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidInput);
    }

    #[test]
    fn fee_commitment_from_hex_reads_the_canonical_form() {
        let keys = fixed_keys("fee-recovery");
        let (state, _rho_randomness) = derive_initial_fee_state(&keys.acct, &did(), 1000).unwrap();
        let commitment = state.current_commitment().unwrap();
        let hex = crate::core::codec::hex_encode(&commitment.encode());
        assert_eq!(fee_commitment_from_hex(&hex).unwrap(), commitment);
        assert_eq!(
            fee_commitment_from_hex(hex.trim_start_matches("0x")).unwrap(),
            commitment
        );
        let e = fee_commitment_from_hex("0xzz").unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidInput);
        let e = fee_commitment_from_hex("0x07").unwrap_err();
        assert_eq!(e.code, ErrorCode::DecodeFailed);
    }

    #[test]
    fn unknown_kind_strings_are_unknown_transition_kind() {
        for bad in ["FeeAccountRegistration", "Topup", "feePayment", ""] {
            let e = bad.parse::<FeeTransitionKind>().unwrap_err();
            assert_eq!(e.code, ErrorCode::UnknownTransitionKind, "{bad}");
        }
        assert_eq!(
            "FeeAccountTopup".parse::<FeeTransitionKind>().unwrap(),
            FeeTransitionKind::FeeAccountTopup
        );
        assert_eq!(
            "FeePayment".parse::<FeeTransitionKind>().unwrap(),
            FeeTransitionKind::FeePayment
        );
    }
}
