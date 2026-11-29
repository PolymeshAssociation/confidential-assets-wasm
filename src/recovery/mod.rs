//! Account state recovery: rebuilding an account asset state from the keys alone.
//!
//! A host that has lost its local state derives the initial state ([`derive_initial_state`]),
//! precomputes the nullifiers its next states will publish ([`upcoming_nullifiers`]), looks up
//! the chain's state updates by nullifier or by nullifier prefix ([`nullifier_prefix`]), and
//! replays each transition. See the recovery design, `ACCOUNT_STATE_RECOVERY.md` sections 1.4, 2
//! and 3.
//!
//! This module is pure Rust (no `JsValue`), so native tests cover it. Its wasm-bindgen surface is
//! in [`bindings`].

pub mod bindings;
#[cfg(test)]
mod walkthrough_tests;

use core::str::FromStr;

use codec::Encode;
use polymesh_dart::{
    AccountAssetState as NativeAccountAssetState, AccountKeys as NativeAccountKeys,
    AccountState as NativeAccountState, AccountStateCommitment, AccountStateNullifier, AssetId,
    Balance, LegEncrypted as NativeLegEncrypted, LegRoleKind, PallasScalar, PendingTxnCounter,
    WrappedCanonical, MAX_BALANCE,
};

use core::ops::RangeInclusive;

use crate::core::codec::{decode_exact, hex_decode};
use crate::core::parse::uint_error;
use crate::{AccountAssetState, IdentityId, WasmError, WasmResult};

/// DART's `polymesh_dart_common::NullifierSkGenCounter`, the registration's nullifier counter.
/// `polymesh-dart` doesn't re-export it; `init_asset_state` takes it, so a change in DART's alias
/// fails to compile here.
pub type NullifierSkGenCounter = u16;

/// The registration counters a caller may give: every [`NullifierSkGenCounter`].
pub const COUNTER_RANGE: RangeInclusive<u32> = 0..=NullifierSkGenCounter::MAX as u32;

/// The account asset state that registering `keys` for `asset_id` as identity `did` with
/// nullifier counter `counter` creates: what `accountAssetRegistration` returns, without the
/// proof.
///
/// It is DART's `init_asset_state`, given the identity bytes exactly as the registration proof
/// passes them (`&did.0[..]`); the proof's randomness scalar is dropped. The state has no pending
/// state, and a host sets its leaf index once it finds the registration on chain.
pub fn derive_initial_state(
    keys: &NativeAccountKeys,
    asset_id: AssetId,
    did: &IdentityId,
    counter: NullifierSkGenCounter,
) -> WasmResult<NativeAccountAssetState> {
    let (state, _rho_randomness) = keys
        .init_asset_state(asset_id, counter, &did.0[..])
        .map_err(|e| {
            WasmError::internal(format!("Failed to derive the account asset state: {}", e))
        })?;
    Ok(state)
}

/// The most nullifiers [`upcoming_nullifiers`] computes in one call.
pub const MAX_UPCOMING_NULLIFIERS: usize = 256;

/// The nullifier counts [`upcoming_nullifiers`] takes.
pub const COUNT_RANGE: RangeInclusive<u32> = 1..=MAX_UPCOMING_NULLIFIERS as u32;

/// The length of a SCALE-encoded `AccountStateNullifier` (a compressed Pallas point).
pub const NULLIFIER_LEN: usize = 32;

/// The nullifiers of `state` and of the next `count - 1` states after it: entry `i` is the
/// nullifier of the state reached after `i` more state changes, whatever they are. Entry 0 is
/// `state.nullifier()`. `count` must be from 1 to [`MAX_UPCOMING_NULLIFIERS`], else
/// `InvalidInput`.
///
/// DART's nullifier is `current_rho_gen · current_rho`, and every state change multiplies
/// `current_rho` by `rho` (`refresh_randomness_for_state_change`), so
/// `N_i = current_rho_gen · current_rho · rho^i`. Only `rho` and `current_rho` are read: not the
/// balance, the counter or the randomness, so the list holds whatever the transitions are.
/// Each entry is computed with DART's own `AccountState::nullifier` on a copy of `state` whose
/// `current_rho` is advanced `i` times.
pub fn upcoming_nullifiers(
    state: &NativeAccountState,
    count: usize,
) -> WasmResult<Vec<AccountStateNullifier>> {
    if !(1..=MAX_UPCOMING_NULLIFIERS).contains(&count) {
        return Err(uint_error("count", COUNT_RANGE, &count.to_string()));
    }
    let corrupted = |e: polymesh_dart::Error| {
        WasmError::internal(format!("Failed to compute nullifier: {}", e))
    };
    let rho: PallasScalar = state.rho.decode().map_err(corrupted)?;
    let mut current_rho: PallasScalar = state.current_rho.decode().map_err(corrupted)?;
    let mut probe = state.clone();
    let mut nullifiers = Vec::with_capacity(count);
    for i in 0..count {
        if i > 0 {
            current_rho *= rho;
            probe.current_rho = WrappedCanonical::wrap(&current_rho).map_err(corrupted)?;
        }
        nullifiers.push(probe.nullifier().map_err(corrupted)?);
    }
    Ok(nullifiers)
}

/// The nullifier prefix: the first two bytes of the nullifier's 32-byte SCALE encoding, read as
/// a big-endian `u16`. In hex it is the first four digits after `0x`.
///
/// A host looking nullifiers up in an untrusted indexer or RPC node fetches the whole bucket of
/// updates with this prefix (1/65536 of them) instead of asking for the exact nullifier
/// (`ACCOUNT_STATE_RECOVERY.md`, section 3.3, "Privacy of lookups").
pub fn nullifier_prefix(n: &AccountStateNullifier) -> u16 {
    n.using_encoded(|bytes| match bytes {
        [b0, b1, ..] => u16::from_be_bytes([*b0, *b1]),
        // A nullifier always encodes to 32 bytes.
        _ => 0,
    })
}

/// A nullifier from its hex: `0x`, `0X` or no prefix, digits in either case, and exactly 32
/// bytes. Bad hex is `InvalidInput`; hex of another length is `DecodeFailed`.
pub fn nullifier_from_hex(s: &str) -> WasmResult<AccountStateNullifier> {
    let bytes = hex_decode(s)?;
    if bytes.len() != NULLIFIER_LEN {
        return Err(WasmError::decode_failed(format!(
            "Failed to decode nullifier: expected {} bytes, got {}",
            NULLIFIER_LEN,
            bytes.len()
        )));
    }
    decode_exact(&bytes, "nullifier")
}

/// The length of a SCALE-encoded `AccountStateCommitment` (a compressed Pallas point).
pub const COMMITMENT_LEN: usize = 32;

/// An account state commitment from its hex, as [`nullifier_from_hex`] reads a nullifier: `0x`,
/// `0X` or no prefix, digits in either case, and exactly 32 bytes. Bad hex is `InvalidInput`; hex
/// of another length is `DecodeFailed`.
pub fn commitment_from_hex(s: &str) -> WasmResult<AccountStateCommitment> {
    let bytes = hex_decode(s)?;
    if bytes.len() != COMMITMENT_LEN {
        return Err(WasmError::decode_failed(format!(
            "Failed to decode commitment: expected {} bytes, got {}",
            COMMITMENT_LEN,
            bytes.len()
        )));
    }
    decode_exact(&bytes, "commitment")
}

string_enum! {
    /// The kind of an observed account state update: the chain's `AccountStateUpdateAction`
    /// variant, named as SubQuery's `ConfidentialAccountStateUpdateKind` names it, in SubQuery's
    /// order. `AccountAssetRegistration` isn't one: it creates the initial state
    /// ([`derive_initial_state`]) rather than changing one.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum TransitionKind {
        /// A mint to the issuer's account: the balance grows by the amount.
        AssetMinting,
        /// A sender affirms a leg: the balance falls by the amount, one more leg pending.
        SenderAffirmation,
        /// A receiver affirms a leg: one more leg pending.
        ReceiverAffirmation,
        /// A sender clears a finished leg: one less leg pending.
        SenderUpdateCounter,
        /// A receiver claims a leg: the balance grows by the amount, one less leg pending.
        ReceiverClaim,
        /// A sender reverts its affirmation: the balance grows by the amount, one less leg pending.
        SenderRevertAffirmation,
        /// A receiver reverts its affirmation: one less leg pending.
        ReceiverRevertAffirmation,
        /// A sender affirms a leg of an instant settlement: the balance falls by the amount.
        InstantSenderAffirmation,
        /// A receiver affirms a leg of an instant settlement: the balance grows by the amount.
        InstantReceiverAffirmation,
    }
    typescript TransitionKind = "The kind of an observed account state update, as the indexer's `ConfidentialAccountStateUpdateKind` names it (case-sensitive). `AccountAssetRegistration` isn't one: use `AccountKeys.deriveAccountAssetState`.";
}

/// The kind name of an account asset registration, which [`TransitionKind::from_str`] rejects.
const REGISTRATION_KIND: &str = "AccountAssetRegistration";

impl TransitionKind {
    /// How the kind changes the balance (by the amount) and the pending-transaction counter (by
    /// one): each -1, 0 or +1. The table of `ACCOUNT_STATE_RECOVERY.md`, section 1.3.
    fn effect(self) -> (i8, i8) {
        match self {
            Self::AssetMinting => (1, 0),
            Self::SenderAffirmation => (-1, 1),
            Self::ReceiverAffirmation => (0, 1),
            Self::SenderUpdateCounter => (0, -1),
            Self::ReceiverClaim => (1, -1),
            Self::SenderRevertAffirmation => (1, -1),
            Self::ReceiverRevertAffirmation => (0, -1),
            Self::InstantSenderAffirmation => (-1, 0),
            Self::InstantReceiverAffirmation => (1, 0),
        }
    }

    /// Whether the kind moves an amount, which replaying it then needs: the minted amount, or
    /// the decrypted leg amount. The other kinds only change the counter, and take no amount.
    pub fn takes_amount(self) -> bool {
        self.effect().0 != 0
    }
}

impl FromStr for TransitionKind {
    type Err = WasmError;

    /// Parses a kind name, case-sensitively. `AccountAssetRegistration` is `InvalidInput`;
    /// any other name that isn't a kind is `UnknownTransitionKind`.
    fn from_str(s: &str) -> WasmResult<Self> {
        if let Some(kind) = Self::ALL.into_iter().find(|k| k.as_str() == s) {
            return Ok(kind);
        }
        if s == REGISTRATION_KIND {
            return Err(WasmError::invalid_input(
                "AccountAssetRegistration creates the initial state; it isn't a transition: use deriveAccountAssetState",
            ));
        }
        let names: Vec<&str> = Self::ALL.iter().map(|k| k.as_str()).collect();
        Err(WasmError::unknown_transition_kind(format!(
            "Unknown transition kind {:?}; expected one of {}",
            s,
            names.join(", ")
        )))
    }
}

/// Whether a `kind` update moving `amount` can follow `state` at all: whether the balance stays
/// from 0 to `MAX_BALANCE` and the counter from 0 to `u64::MAX`. Checked before DART runs the
/// state change, so nothing over- or underflows, even for a corrupted state.
fn can_follow(state: &NativeAccountState, kind: TransitionKind, amount: Balance) -> bool {
    let (balance, counter) = kind.effect();
    let balance_ok = match balance {
        1 => state
            .balance
            .checked_add(amount)
            .is_some_and(|b| b <= MAX_BALANCE),
        -1 => amount <= state.balance,
        _ => true,
    };
    let counter_ok = match counter {
        1 => state.counter < PendingTxnCounter::MAX,
        -1 => state.counter > 0,
        _ => true,
    };
    balance_ok && counter_ok
}

/// Replays one observed account state update on `state`: applies the `kind` state change, moving
/// `amount`, to the current state, and accepts the result only if its commitment is exactly
/// `expected`, the leaf the chain inserted. Then the result becomes the current state and any
/// pending state is dropped: the chain's update is what happened, whether or not the pending
/// state was the same transaction.
///
/// The state changes are DART's (`ACCOUNT_STATE_RECOVERY.md`, section 1.3): `AssetMinting` is
/// `mint`, `SenderAffirmation` `get_sender_affirm_state`, `ReceiverAffirmation`
/// `get_receiver_affirm_state`, `SenderUpdateCounter` and `ReceiverRevertAffirmation`
/// `get_state_for_decreasing_counter`, `ReceiverClaim` `get_state_for_claiming_received`,
/// `SenderRevertAffirmation` `get_state_for_reversing_send`, `InstantSenderAffirmation`
/// `get_instant_sender_affirm_state` and `InstantReceiverAffirmation`
/// `get_instant_receiver_affirm_state`.
///
/// It is atomic: on any error, `state` is unchanged.
///
/// # Errors
/// * `InvalidInput` if `amount` is missing for a kind that moves one
///   ([`TransitionKind::takes_amount`]), present for a kind that doesn't, or more than
///   `MAX_BALANCE`.
/// * `CommitmentMismatch` if the result's commitment isn't `expected`, or if the update can't
///   follow this state at all (it would take the balance below 0 or above `MAX_BALANCE`, or the
///   counter below 0): the update, its amount or this state is wrong.
/// * `Internal` if DART fails to compute the state change or the commitment (a corrupted state).
pub fn apply_observed_transition(
    state: &mut NativeAccountAssetState,
    kind: TransitionKind,
    amount: Option<Balance>,
    expected: &AccountStateCommitment,
) -> WasmResult<()> {
    let amount = match (kind.takes_amount(), amount) {
        (true, Some(a)) if a > MAX_BALANCE => {
            return Err(WasmError::invalid_input(format!(
                "{}: the amount is more than the maximum balance",
                kind
            )))
        }
        (true, Some(a)) => a,
        (true, None) => {
            return Err(WasmError::invalid_input(format!(
                "{} needs the amount it moved",
                kind
            )))
        }
        (false, None) => 0,
        (false, Some(_)) => {
            return Err(WasmError::invalid_input(format!(
                "{} takes no amount; leave it out",
                kind
            )))
        }
    };
    let mismatch = || {
        WasmError::commitment_mismatch(format!(
            "The observed {} doesn't follow from this state: the update, its amount or the state is wrong",
            kind
        ))
    };
    if !can_follow(&state.current_state, kind, amount) {
        return Err(mismatch());
    }
    let mut next = NativeAccountAssetState {
        current_state: state.current_state.clone(),
        pending_state: None,
    };
    let changed = match kind {
        TransitionKind::AssetMinting => next.mint(amount),
        TransitionKind::SenderAffirmation => next.get_sender_affirm_state(amount),
        TransitionKind::ReceiverAffirmation => next.get_receiver_affirm_state(),
        TransitionKind::SenderUpdateCounter | TransitionKind::ReceiverRevertAffirmation => {
            next.get_state_for_decreasing_counter()
        }
        TransitionKind::ReceiverClaim => next.get_state_for_claiming_received(amount),
        TransitionKind::SenderRevertAffirmation => next.get_state_for_reversing_send(amount),
        TransitionKind::InstantSenderAffirmation => next.get_instant_sender_affirm_state(amount),
        TransitionKind::InstantReceiverAffirmation => {
            next.get_instant_receiver_affirm_state(amount)
        }
    };
    let failed =
        |e: polymesh_dart::Error| WasmError::internal(format!("Failed to apply {}: {}", kind, e));
    changed.map_err(failed)?;
    let new_state = next
        .pending_state
        .take()
        .ok_or_else(|| WasmError::internal(format!("Failed to apply {}: no new state", kind)))?;
    if new_state.commitment().map_err(failed)? != *expected {
        return Err(mismatch());
    }
    state.current_state = new_state;
    state.pending_state = None;
    Ok(())
}

impl AccountAssetState {
    /// JavaScript's `applyObservedTransition`, after its argument is parsed: replays the update
    /// with [`apply_observed_transition`] and, if it is accepted, sets the leaf index to
    /// `leaf_index`. On any error nothing changes, the leaf index included.
    pub(crate) fn apply_observed(
        &mut self,
        kind: TransitionKind,
        amount: Option<Balance>,
        expected: &AccountStateCommitment,
        leaf_index: u64,
    ) -> WasmResult<()> {
        apply_observed_transition(&mut self.inner, kind, amount, expected)?;
        self.leaf_index = Some(leaf_index);
        Ok(())
    }
}

string_enum! {
    /// A party's role in a settlement leg: `SettlementLeg.role`, and the result of
    /// [`identify_role`] (only `Sender` or `Receiver` there). It is DART's `LegRoleKind`, named
    /// for JavaScript, where its type is `LegRole`. DART's own `LegRole` is another type: a
    /// `LegRoleKind` with an optional key index.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Role {
        /// The leg's sender.
        Sender,
        /// The leg's receiver.
        Receiver,
        /// One of the leg's mediators, which affirms or rejects it.
        Mediator,
        /// An auditor, or a mediator that decrypted without its affirmation key.
        Auditor,
    }
    typescript LegRole = "A party's role in a settlement leg, as `SettlementLeg.role` names it.";
}

impl From<LegRoleKind> for Role {
    fn from(kind: LegRoleKind) -> Self {
        match kind {
            LegRoleKind::Sender => Role::Sender,
            LegRoleKind::Receiver => Role::Receiver,
            LegRoleKind::Mediator => Role::Mediator,
            LegRoleKind::Auditor => Role::Auditor,
        }
    }
}

/// Whether `keys` are the sender ([`Role::Sender`]) or the receiver ([`Role::Receiver`]) of `leg`,
/// or neither (`None`), without decrypting the leg's amount or asset ID
/// (`ACCOUNT_STATE_RECOVERY.md`, section 2 step 6 and section 3.2).
///
/// It is DART's `LegEncrypted::is_party(&keys.enc, true, None, None)`: the investor check only,
/// which decrypts the leg's sender and receiver public-key ciphertexts with the encryption secret
/// key and compares them with `keys`' encryption public key. That costs one scalar inversion and
/// two scalar multiplications, whatever the amount; `try_decrypt` adds a discrete-log search for
/// the amount (up to `MAX_BALANCE`) and the asset ID. A mediator or auditor of the leg is
/// neither. Errors are mapped by [`is_party_error`].
///
/// If `keys` are the leg's sender and also its receiver (a self-transfer) or one of its
/// mediators, it returns [`Role::Sender`], because DART checks the sender first. A host shouldn't
/// conclude from that alone that no receiver action is owed on a self-transfer.
pub fn identify_role(
    leg: &NativeLegEncrypted,
    keys: &NativeAccountKeys,
) -> WasmResult<Option<Role>> {
    let role = leg
        .is_party::<fn(&AssetId) -> Option<Balance>>(&keys.enc, true, None, None)
        .map_err(is_party_error)?;
    match role.map(|r| r.kind) {
        None => Ok(None),
        Some(LegRoleKind::Sender) => Ok(Some(Role::Sender)),
        Some(LegRoleKind::Receiver) => Ok(Some(Role::Receiver)),
        // Without an auditor check, `is_party` reports only the sender or the receiver.
        Some(kind) => Err(WasmError::internal(format!(
            "Unexpected leg role {:?} from the investor check",
            kind
        ))),
    }
}

/// The error of a failed [`identify_role`]. DART's `is_party` (investor check) fails only when:
///
/// - the leg's payload does not deserialize as a `LegEncryption` (an Arkworks serialization
///   error): `DecodeFailed`. Decoding the key's encryption public key fails the same way, but an
///   `AccountKeys` always holds a valid point, so this error means a malformed leg;
/// - the encryption secret key is zero and can't be inverted, or any other DART error, which an
///   `AccountKeys` can't cause: `Internal`.
pub fn is_party_error(e: polymesh_dart::Error) -> WasmError {
    match e {
        polymesh_dart::Error::ArkworksSerializationError(e) => {
            WasmError::decode_failed(format!("Failed to decode encrypted leg: {}", e))
        }
        e => WasmError::internal(format!("Failed to identify the leg role: {}", e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::codec::{hex_decode, hex_encode};
    use crate::test_support::fixed_keys;
    use crate::{AccountAssetState, ErrorCode, MasterSeed};
    use codec::Encode;
    use polymesh_dart::{
        curve_tree::get_account_curve_tree_parameters,
        AccountAssetRegistrationProof as NativeAccountAssetRegistrationProof,
    };

    const VECTORS: &str = include_str!("../../tests/vectors/derivation-v1.json");

    /// An `initialState` entry of `derivation-v1.json`.
    struct InitialState {
        mnemonic: String,
        account: u32,
        did: IdentityId,
        asset_id: AssetId,
        counter: NullifierSkGenCounter,
        commitment: String,
        nullifier: String,
    }

    fn initial_states() -> Vec<InitialState> {
        let all: Vec<serde_json::Value> = serde_json::from_str(VECTORS).unwrap();
        all.into_iter()
            .filter(|e| e["kind"] == "initialState")
            .map(|e| InitialState {
                mnemonic: e["mnemonic"].as_str().unwrap().to_string(),
                account: e["account"].as_u64().unwrap() as u32,
                did: IdentityId(
                    hex_decode(e["did"].as_str().unwrap())
                        .unwrap()
                        .try_into()
                        .unwrap(),
                ),
                asset_id: e["assetId"].as_u64().unwrap() as AssetId,
                counter: e["counter"].as_u64().unwrap() as NullifierSkGenCounter,
                commitment: e["commitment"].as_str().unwrap().to_string(),
                nullifier: e["nullifier"].as_str().unwrap().to_string(),
            })
            .collect()
    }

    fn keys_of(mnemonic: &str, account: u32) -> NativeAccountKeys {
        MasterSeed::from_mnemonic(mnemonic.to_string(), Some(String::new()))
            .unwrap()
            .derive_account_keys_at(account)
            .unwrap()
            .inner
            .clone()
    }

    /// `(commitment(), nullifier())` of `state`, as the JS getters return them.
    fn hexes(state: NativeAccountAssetState) -> (String, String) {
        let state = AccountAssetState::new(state);
        (
            state.commitment_hex().unwrap(),
            state.nullifier_hex().unwrap(),
        )
    }

    #[test]
    fn derived_state_matches_vectors() {
        let vectors = initial_states();
        assert_eq!(vectors.len(), 5);
        for v in vectors {
            let keys = keys_of(&v.mnemonic, v.account);
            let state = derive_initial_state(&keys, v.asset_id, &v.did, v.counter).unwrap();
            assert_eq!(
                hexes(state),
                (v.commitment.clone(), v.nullifier.clone()),
                "asset {} counter {} did {}",
                v.asset_id,
                v.counter,
                hex_encode(&v.did.0)
            );
        }
    }

    #[test]
    fn derived_state_with_wrong_did_differs() {
        let keys = fixed_keys("recovery");
        let right = IdentityId([7; 32]);
        let mut wrong = right;
        wrong.0[31] ^= 1;
        let (c1, n1) = hexes(derive_initial_state(&keys, 1, &right, 0).unwrap());
        let (c2, n2) = hexes(derive_initial_state(&keys, 1, &wrong, 0).unwrap());
        assert_ne!(c1, c2);
        assert_ne!(n1, n2);
        // Deterministic: the same inputs give the same state.
        let (c3, n3) = hexes(derive_initial_state(&keys, 1, &right, 0).unwrap());
        assert_eq!((c1, n1), (c3, n3));
    }

    #[test]
    fn derived_state_has_no_pending_state_and_counter_zero() {
        let keys = fixed_keys("recovery");
        let state = derive_initial_state(&keys, 3, &IdentityId([1; 32]), 65535).unwrap();
        assert!(state.pending_state.is_none());
        let state = AccountAssetState::new(state);
        assert_eq!(state.leaf_index(), None);
        assert!(!state.has_pending_state());
        // The pending-transaction counter, not the registration counter (65535 here).
        assert_eq!(state.counter_value(), Ok(0));
    }

    /// A real registration with counter `c` creates exactly the derived state for `c`.
    #[test]
    fn derived_state_equals_registration_state() {
        let keys = fixed_keys("recovery");
        let did = IdentityId([9; 32]);
        for counter in [0, 1] {
            let (proof, registered): (NativeAccountAssetRegistrationProof, _) =
                NativeAccountAssetRegistrationProof::new(
                    &mut rand::rngs::OsRng,
                    &keys,
                    5,
                    counter,
                    &did.0[..],
                    get_account_curve_tree_parameters(),
                    None,
                )
                .unwrap();
            let derived = derive_initial_state(&keys, 5, &did, counter).unwrap();
            assert_eq!(
                hex_encode(&proof.account_state_commitment.encode()),
                hexes(derived.clone()).0
            );
            assert_eq!(hexes(registered), hexes(derived));
        }
    }

    #[test]
    fn counters_are_u16_integers() {
        use crate::core::parse::uint_from_f64;
        let counter = |n: f64| uint_from_f64(n, "counter", COUNTER_RANGE);
        assert_eq!(counter(0.0), Ok(0));
        assert_eq!(counter(-0.0), Ok(0));
        assert_eq!(counter(65535.0), Ok(65535));
        for bad in [-1.0, 0.5, 65535.5, 65536.0, f64::NAN, f64::INFINITY] {
            let e = counter(bad).unwrap_err();
            assert_eq!(e.code, ErrorCode::InvalidInput, "{}", bad);
            assert_eq!(
                e.message,
                format!(
                    "Invalid counter: expected an integer from 0 to 65535, not {}",
                    bad
                )
            );
        }
    }

    // Nullifier lookahead and prefix.

    const RECOVERY_VECTORS: &str = include_str!("../../tests/vectors/recovery-v1.json");

    fn hex_of(n: &AccountStateNullifier) -> String {
        hex_encode(&n.encode())
    }

    #[test]
    fn first_upcoming_is_current_nullifier() {
        let keys = fixed_keys("recovery");
        let state = derive_initial_state(&keys, 1, &IdentityId([7; 32]), 0).unwrap();
        let current = AccountAssetState::new(state.clone())
            .nullifier_hex()
            .unwrap();
        for count in [1, 2, MAX_UPCOMING_NULLIFIERS] {
            let upcoming = upcoming_nullifiers(&state.current_state, count).unwrap();
            assert_eq!(upcoming.len(), count);
            assert_eq!(hex_of(&upcoming[0]), current);
        }
        // The nullifiers don't repeat.
        let upcoming = upcoming_nullifiers(&state.current_state, MAX_UPCOMING_NULLIFIERS).unwrap();
        let distinct: std::collections::BTreeSet<_> = upcoming.iter().collect();
        assert_eq!(distinct.len(), MAX_UPCOMING_NULLIFIERS);
        // A longer list starts with the shorter one.
        assert_eq!(
            upcoming_nullifiers(&state.current_state, 5).unwrap(),
            upcoming[..5].to_vec()
        );
    }

    #[test]
    fn upcoming_nullifier_count_is_1_to_256() {
        let keys = fixed_keys("recovery");
        let state = derive_initial_state(&keys, 1, &IdentityId([7; 32]), 0).unwrap();
        for bad in [0, MAX_UPCOMING_NULLIFIERS + 1, usize::MAX] {
            let e = upcoming_nullifiers(&state.current_state, bad).unwrap_err();
            assert_eq!(e.code, ErrorCode::InvalidInput, "{}", bad);
            assert_eq!(
                e.message,
                format!(
                    "Invalid count: expected an integer from 1 to 256, not {}",
                    bad
                )
            );
        }
    }

    /// The nullifiers computed from the registration state are the ones real transitions spend,
    /// in order: after the k-th commit, `nullifier()` is entry k, and the k-th proof publishes
    /// entry k - 1 (the nullifier of the state it spends).
    #[test]
    fn upcoming_nullifiers_match_real_transitions() {
        use crate::test_support::{mint, settle, setup, Holder, DID};
        use polymesh_dart::{
            AccountStateUpdate, ReceiverAffirmationProof, ReceiverClaimProof,
            SenderAffirmationProof, SenderCounterUpdateProof,
        };

        let mut rng = rand::rngs::OsRng;
        let (mut ledger, asset, mut issuer, mut investor) = setup("issuer", "investor");
        // Computed once, from the states the registrations created.
        let issuer_list = upcoming_nullifiers(&issuer.state.current_state, 8).unwrap();
        let investor_list = upcoming_nullifiers(&investor.state.current_state, 8).unwrap();
        let current = |h: &Holder| h.state.current_state.nullifier().unwrap();
        assert_eq!(current(&issuer), issuer_list[0]);
        assert_eq!(current(&investor), investor_list[0]);

        // 1. Mint (the issuer's 1st transition).
        let proof = mint(&ledger, &mut issuer, 1000);
        ledger.verify_minting(&proof, &DID).unwrap();
        assert_eq!(proof.nullifier(), issuer_list[0]);
        issuer.commit(&mut ledger, &proof);
        assert_eq!(current(&issuer), issuer_list[1]);

        // 2. Send: the issuer affirms a leg as sender (its 2nd).
        let (leg_ref, leg_enc) = settle(&ledger, &issuer, &investor, &asset, 400);
        let path = ledger.account_path(issuer.leaf_index);
        let proof = SenderAffirmationProof::new(
            &mut rng,
            &issuer.keys,
            &leg_ref,
            400,
            &leg_enc,
            &mut issuer.state,
            &path,
        )
        .unwrap();
        ledger.verify_sender_affirmation(&proof, &leg_enc).unwrap();
        assert_eq!(proof.nullifier(), issuer_list[1]);
        issuer.commit(&mut ledger, &proof);
        assert_eq!(current(&issuer), issuer_list[2]);

        // 3. Receive: the investor affirms as receiver (its 1st).
        let path = ledger.account_path(investor.leaf_index);
        let proof = ReceiverAffirmationProof::new(
            &mut rng,
            &investor.keys,
            &leg_ref,
            &leg_enc,
            400,
            &mut investor.state,
            &path,
        )
        .unwrap();
        ledger
            .verify_receiver_affirmation(&proof, &leg_enc)
            .unwrap();
        assert_eq!(proof.nullifier(), investor_list[0]);
        investor.commit(&mut ledger, &proof);
        assert_eq!(current(&investor), investor_list[1]);

        // 4. Claim (the investor's 2nd).
        let path = ledger.account_path(investor.leaf_index);
        let proof = ReceiverClaimProof::new(
            &mut rng,
            &investor.keys,
            &leg_ref,
            400,
            &leg_enc,
            &mut investor.state,
            &path,
        )
        .unwrap();
        ledger.verify_claim(&proof, &leg_enc).unwrap();
        assert_eq!(proof.nullifier(), investor_list[1]);
        investor.commit(&mut ledger, &proof);
        assert_eq!(current(&investor), investor_list[2]);

        // 5. Counter update (the issuer's 3rd).
        let path = ledger.account_path(issuer.leaf_index);
        let proof = SenderCounterUpdateProof::new(
            &mut rng,
            &issuer.keys,
            &leg_ref,
            &leg_enc,
            400,
            &mut issuer.state,
            &path,
        )
        .unwrap();
        ledger.verify_counter_update(&proof, &leg_enc).unwrap();
        assert_eq!(proof.nullifier(), issuer_list[2]);
        issuer.commit(&mut ledger, &proof);
        assert_eq!(current(&issuer), issuer_list[3]);

        // The balances and counters changed; the nullifier sequence doesn't depend on them.
        assert_eq!(issuer.state.current_state.balance, 600);
        assert_eq!(investor.state.current_state.balance, 400);
        // The list from the latest state is the tail of the list from the initial state.
        assert_eq!(
            upcoming_nullifiers(&issuer.state.current_state, 5).unwrap(),
            issuer_list[3..8].to_vec()
        );
        assert_eq!(
            upcoming_nullifiers(&investor.state.current_state, 6).unwrap(),
            investor_list[2..8].to_vec()
        );
    }

    #[test]
    fn nullifier_prefix_is_big_endian_first_two_bytes() {
        // DART's nullifier encodes to exactly NULLIFIER_LEN bytes.
        assert_eq!(
            <AccountStateNullifier as codec::MaxEncodedLen>::max_encoded_len(),
            NULLIFIER_LEN
        );
        let mut bytes = [0u8; 32];
        bytes[0] = 0xab;
        bytes[1] = 0xcd;
        bytes[2] = 0xff;
        let n = nullifier_from_hex(&hex_encode(&bytes)).unwrap();
        assert_eq!(nullifier_prefix(&n), 0xabcd);
        let n = nullifier_from_hex(&hex_encode(&[0xffu8; 32])).unwrap();
        assert_eq!(nullifier_prefix(&n), 0xffff);
        let n = nullifier_from_hex(&hex_encode(&[0u8; 32])).unwrap();
        assert_eq!(nullifier_prefix(&n), 0);
    }

    #[test]
    fn nullifier_from_hex_accepts_prefix_and_case() {
        let hex = "0x27f4167151c43b748e7416d8e88287b9ddca8041c412fa4d7eec2b55727c5020";
        let n = nullifier_from_hex(hex).unwrap();
        assert_eq!(hex_of(&n), hex);
        for form in [
            hex.to_string(),
            format!("0X{}", &hex[2..]),
            hex[2..].to_string(),
            format!("0x{}", hex[2..].to_uppercase()),
            hex.to_uppercase(),
            hex[2..].to_uppercase(),
        ] {
            assert_eq!(nullifier_from_hex(&form), Ok(n), "{}", form);
        }
    }

    #[test]
    fn nullifier_from_hex_rejects_bad_input() {
        // Not hex: InvalidInput.
        for bad in ["zz", "0x0", "0xg0", "0x0x00", " 0x00"] {
            let e = nullifier_from_hex(bad).unwrap_err();
            assert_eq!(e.code, ErrorCode::InvalidInput, "{}", bad);
        }
        // Hex of the wrong length: DecodeFailed, short or long.
        for len in [0usize, 1, 2, 31, 33, 64] {
            let e = nullifier_from_hex(&hex_encode(&vec![0u8; len])).unwrap_err();
            assert_eq!(e.code, ErrorCode::DecodeFailed, "{} bytes", len);
            assert_eq!(
                e.message,
                format!(
                    "Failed to decode nullifier: expected {} bytes, got {}",
                    NULLIFIER_LEN, len
                )
            );
        }
    }

    /// `recovery-v1.json`: each derived initial state's commitment, its first nullifiers and their
    /// prefixes.
    #[test]
    fn nullifier_prefix_vectors() {
        let file: serde_json::Value = serde_json::from_str(RECOVERY_VECTORS).unwrap();
        assert_eq!(file["version"], 1);
        assert_eq!(file["description"], RECOVERY_VECTORS_DESCRIPTION);
        let states = file["states"].as_array().unwrap();
        assert_eq!(states.len(), 5);
        let mut checked = 0;
        for s in states {
            let keys = keys_of(
                s["mnemonic"].as_str().unwrap(),
                s["account"].as_u64().unwrap() as u32,
            );
            let did = IdentityId(
                hex_decode(s["did"].as_str().unwrap())
                    .unwrap()
                    .try_into()
                    .unwrap(),
            );
            let state = derive_initial_state(
                &keys,
                s["assetId"].as_u64().unwrap() as AssetId,
                &did,
                s["counter"].as_u64().unwrap() as NullifierSkGenCounter,
            )
            .unwrap();
            assert_eq!(hexes(state.clone()).0, s["commitmentHex"].as_str().unwrap());
            let entries = s["nullifiers"].as_array().unwrap();
            assert_eq!(entries.len(), 4);
            let upcoming = upcoming_nullifiers(&state.current_state, entries.len()).unwrap();
            for (i, (e, n)) in entries.iter().zip(&upcoming).enumerate() {
                assert_eq!(e["index"], i);
                let hex = e["nullifierHex"].as_str().unwrap();
                assert_eq!(hex_of(n), hex);
                let prefix = e["prefix"].as_u64().unwrap();
                assert_eq!(u64::from(nullifier_prefix(n)), prefix);
                let parsed = nullifier_from_hex(hex).unwrap();
                assert_eq!(u64::from(nullifier_prefix(&parsed)), prefix);
                // The prefix is the first four hex digits.
                assert_eq!(format!("{:04x}", prefix), hex[2..6]);
                checked += 1;
            }
        }
        assert_eq!(checked, 20);
    }

    /// The `description` of `recovery-v1.json`.
    const RECOVERY_VECTORS_DESCRIPTION: &str = "Polymesh DART account state recovery test vectors (polymesh-dart-wasm, DART dart-v1.0.1). Each entry of `states` is the initial account asset state that registering an account for an asset creates: the account keys are derived from `mnemonic` (BIP-39, empty passphrase) at path m/44'/595'/{account}'/0/0 and registered as identity `did` for asset `assetId` with nullifier counter `counter`. `commitmentHex` is that state's commitment, the account curve tree leaf the registration inserts. `nullifiers[i].nullifierHex` is the nullifier of the account's state after `index` state changes: index 0 is the initial state's own nullifier, which the account's first state-changing transaction publishes, and each later state change publishes the next one, whatever its type, amount or balance. Commitments and nullifiers are `0x` + the lowercase hex of their 32-byte SCALE encoding (a compressed Pallas point), as the chain and the indexer store them. `prefix` is the nullifier prefix used for bucketed lookups: the first two bytes of that encoding read as a big-endian unsigned 16-bit integer (0 to 65535), so `prefix` written as four hex digits is the first four hex digits after `0x`.";

    /// Prints `tests/vectors/recovery-v1.json`, from the `initialState` entries of
    /// `derivation-v1.json`:
    /// `cargo test --lib generate_recovery_vectors -- --ignored --nocapture --quiet`.
    #[test]
    #[ignore]
    fn generate_recovery_vectors() {
        let states: Vec<serde_json::Value> = initial_states()
            .into_iter()
            .map(|v| {
                let keys = keys_of(&v.mnemonic, v.account);
                let state = derive_initial_state(&keys, v.asset_id, &v.did, v.counter).unwrap();
                let nullifiers: Vec<serde_json::Value> =
                    upcoming_nullifiers(&state.current_state, 4)
                        .unwrap()
                        .iter()
                        .enumerate()
                        .map(|(i, n)| {
                            serde_json::json!({
                                "index": i,
                                "nullifierHex": hex_of(n),
                                "prefix": nullifier_prefix(n),
                            })
                        })
                        .collect();
                serde_json::json!({
                    "mnemonic": v.mnemonic,
                    "account": v.account,
                    "did": hex_encode(&v.did.0),
                    "assetId": v.asset_id,
                    "counter": v.counter,
                    "commitmentHex": hexes(state).0,
                    "nullifiers": nullifiers,
                })
            })
            .collect();
        let file = serde_json::json!({
            "description": RECOVERY_VECTORS_DESCRIPTION,
            "version": 1,
            "states": states,
        });
        println!("{}", serde_json::to_string_pretty(&file).unwrap());
    }
}

#[cfg(test)]
mod transition_tests {
    use super::*;
    use crate::core::codec::hex_encode;
    use crate::test_support::{fixed_keys, mint, settle, setup, Holder, TestLedger, DID};
    use crate::{AccountAssetState, ErrorCode, MasterSeed};
    use polymesh_dart::{
        AccountStateUpdate, Balance, ReceiverAffirmationProof, SenderAffirmationProof, MAX_BALANCE,
    };
    use std::collections::BTreeSet;
    use std::str::FromStr;
    use TransitionKind::*;

    /// SubQuery's `ConfidentialAccountStateUpdateKind`, in its order, without
    /// `AccountAssetRegistration`.
    const SUBQUERY_KINDS: [&str; 9] = [
        "AssetMinting",
        "SenderAffirmation",
        "ReceiverAffirmation",
        "SenderUpdateCounter",
        "ReceiverClaim",
        "SenderRevertAffirmation",
        "ReceiverRevertAffirmation",
        "InstantSenderAffirmation",
        "InstantReceiverAffirmation",
    ];

    /// Runs one DART state change, by the design's table (`ACCOUNT_STATE_RECOVERY.md`, section
    /// 1.3), on `state` and commits it, the way the chain's proof for `kind` changes the state.
    /// Written out here, independently of `apply_observed_transition`.
    fn dart_step(state: &mut NativeAccountAssetState, kind: TransitionKind, a: Balance) {
        match kind {
            AssetMinting => state.mint(a),
            SenderAffirmation => state.get_sender_affirm_state(a),
            ReceiverAffirmation => state.get_receiver_affirm_state(),
            SenderUpdateCounter => state.get_state_for_decreasing_counter(),
            ReceiverClaim => state.get_state_for_claiming_received(a),
            SenderRevertAffirmation => state.get_state_for_reversing_send(a),
            ReceiverRevertAffirmation => state.get_state_for_decreasing_counter(),
            InstantSenderAffirmation => state.get_instant_sender_affirm_state(a),
            InstantReceiverAffirmation => state.get_instant_receiver_affirm_state(a),
        }
        .unwrap();
        assert!(state.commit_pending_state().unwrap());
    }

    /// The commitment of the state `kind` with amount `a` takes `state` to.
    fn next_commitment(
        state: &NativeAccountAssetState,
        kind: TransitionKind,
        a: Balance,
    ) -> AccountStateCommitment {
        let mut next = state.clone();
        dart_step(&mut next, kind, a);
        next.current_state.commitment().unwrap()
    }

    fn s0() -> NativeAccountAssetState {
        derive_initial_state(&fixed_keys("recovery"), 1, &IdentityId([7; 32]), 0).unwrap()
    }

    /// Every kind, replayed from a freshly derived S0 against the leaves a ledger inserted, ends in
    /// the ledger's state. Each step spends the next entry of `upcoming_nullifiers`.
    #[test]
    fn replay_all_kinds_matches_ledger() {
        let mut ledger = TestLedger::new();
        let asset = ledger.create_asset(&[], &[]);
        let holder = Holder::register(&mut ledger, "replay", &asset);
        let registration_commitment = holder.state.current_state.commitment().unwrap();

        // (kind, the amount the host decrypts, the balance and counter after the step). The
        // balances and counters are the design's table, so the mapping is checked against it
        // rather than against itself.
        let script: [(TransitionKind, Option<Balance>, Balance, u64); 13] = [
            (AssetMinting, Some(1000), 1000, 0),
            (SenderAffirmation, Some(300), 700, 1),
            (SenderUpdateCounter, None, 700, 0),
            (SenderAffirmation, Some(200), 500, 1),
            (SenderRevertAffirmation, Some(200), 700, 0),
            (ReceiverAffirmation, None, 700, 1),
            (ReceiverClaim, Some(150), 850, 0),
            (ReceiverAffirmation, None, 850, 1),
            (ReceiverRevertAffirmation, None, 850, 0),
            (InstantSenderAffirmation, Some(100), 750, 0),
            (InstantReceiverAffirmation, Some(40), 790, 0),
            (ReceiverAffirmation, None, 790, 1),
            (SenderAffirmation, Some(90), 700, 2),
        ];
        let kinds: BTreeSet<TransitionKind> = script.iter().map(|s| s.0).collect();
        assert_eq!(kinds.len(), 9, "the script covers every kind");

        // The ledger: each step through DART's native state methods, its leaf inserted.
        let upcoming = upcoming_nullifiers(&holder.state.current_state, script.len() + 1).unwrap();
        let mut live = holder.state.clone();
        let mut observed = Vec::new();
        for (i, &(kind, amount, balance, counter)) in script.iter().enumerate() {
            assert_eq!(
                live.current_state.nullifier().unwrap(),
                upcoming[i],
                "step {} ({}) spends upcoming[{}]",
                i,
                kind,
                i
            );
            dart_step(&mut live, kind, amount.unwrap_or(0));
            assert_eq!(
                (live.current_state.balance, live.current_state.counter),
                (balance, counter),
                "after step {} ({})",
                i,
                kind
            );
            let commitment = live.current_state.commitment().unwrap();
            let leaf = ledger.insert_account_leaf(&commitment);
            observed.push((kind, amount, commitment, leaf));
        }

        // Recovery: S0 from the keys alone, then every observed update in order.
        let s0 = derive_initial_state(&holder.keys, asset.asset_id, &IdentityId(DID), 0).unwrap();
        assert_eq!(
            s0.current_state.commitment().unwrap(),
            registration_commitment
        );
        let mut recovered = AccountAssetState::new(s0);
        recovered.set_leaf_index(holder.leaf_index);
        for (i, (kind, amount, commitment, leaf)) in observed.iter().enumerate() {
            assert_eq!(
                recovered.inner.current_state.nullifier().unwrap(),
                upcoming[i],
                "replayed step {} ({}) spends upcoming[{}]",
                i,
                kind,
                i
            );
            recovered
                .apply_observed(*kind, *amount, commitment, *leaf)
                .unwrap();
            assert_eq!(
                recovered.inner.current_state.commitment().unwrap(),
                *commitment
            );
            assert_eq!(recovered.leaf_index(), Some(*leaf));
            assert!(!recovered.has_pending_state());
        }
        assert_eq!(recovered.inner.current_state, live.current_state);
        assert_eq!(
            recovered.commitment_hex().unwrap(),
            hex_encode(&live.current_state.commitment().unwrap().encode())
        );
        assert_eq!(recovered.inner.current_state.balance, 700);
        assert_eq!(recovered.counter_value(), Ok(2));
        assert_eq!(
            recovered.inner.current_state.nullifier().unwrap(),
            upcoming[script.len()]
        );
    }

    /// Review Focus 1: the tab closed after the transaction was submitted and before
    /// `commitPendingState`. Replaying the chain's update adopts it and clears the pending state.
    #[test]
    fn apply_clears_matching_pending_state() {
        let mut rng = rand::rngs::OsRng;
        let (mut ledger, asset, mut issuer, mut investor) = setup("issuer", "investor");
        let proof = mint(&ledger, &mut issuer, 1000);
        ledger.verify_minting(&proof, &DID).unwrap();
        issuer.commit(&mut ledger, &proof);

        // A real send proof, verified and landed, but never committed locally.
        let (leg_ref, leg_enc) = settle(&ledger, &issuer, &investor, &asset, 400);
        let path = ledger.account_path(issuer.leaf_index);
        let proof = SenderAffirmationProof::new(
            &mut rng,
            &issuer.keys,
            &leg_ref,
            400,
            &leg_enc,
            &mut issuer.state,
            &path,
        )
        .unwrap();
        ledger.verify_sender_affirmation(&proof, &leg_enc).unwrap();
        let landed = proof.account_state_commitment();
        let leaf = ledger.insert_account_leaf(&landed);

        let mut state = AccountAssetState::new(issuer.state.clone());
        state.set_leaf_index(issuer.leaf_index);
        assert!(state.has_pending_state());
        let landed_hex = hex_encode(&landed.encode());
        assert_eq!(
            state.pending_commitment_hex().unwrap(),
            Some(landed_hex.clone())
        );
        state
            .apply_observed(SenderAffirmation, Some(400), &landed, leaf)
            .unwrap();
        assert!(!state.has_pending_state());
        assert_eq!(state.inner.current_state.balance, 600);
        assert_eq!(state.counter_value(), Ok(1));
        assert_eq!(state.leaf_index(), Some(leaf));
        assert_eq!(state.commitment_hex().unwrap(), landed_hex);
        // The same state committing the pending state gives.
        let mut committed = issuer.state.clone();
        assert!(committed.commit_pending_state().unwrap());
        assert_eq!(state.inner.current_state, committed.current_state);

        // A pending state for a transaction that never landed is dropped too: the chain's update
        // is what happened.
        let path = ledger.account_path(investor.leaf_index);
        ReceiverAffirmationProof::<()>::new(
            &mut rng,
            &investor.keys,
            &leg_ref,
            &leg_enc,
            400,
            &mut investor.state,
            &path,
        )
        .unwrap();
        let mut state = AccountAssetState::new(investor.state.clone());
        assert!(state.has_pending_state());
        let observed = next_commitment(&state.inner, InstantReceiverAffirmation, 50);
        state
            .apply_observed(InstantReceiverAffirmation, Some(50), &observed, 99)
            .unwrap();
        assert!(!state.has_pending_state());
        assert_eq!(state.inner.current_state.balance, 50);
        assert_eq!(state.counter_value(), Ok(0));
        assert_eq!(state.leaf_index(), Some(99));
    }

    #[test]
    fn apply_mismatch_leaves_state_unchanged() {
        let s0 = s0();
        let minted = next_commitment(&s0, AssetMinting, 1000);
        let mut state = AccountAssetState::new(s0.clone());
        state.set_leaf_index(3);
        let expect_unchanged = |state: &mut AccountAssetState,
                                kind: TransitionKind,
                                amount: Option<Balance>,
                                code: ErrorCode| {
            let before = state.to_bytes();
            let e = state.apply_observed(kind, amount, &minted, 4).unwrap_err();
            assert_eq!(e.code, code, "{} {:?}: {}", kind, amount, e.message);
            assert_eq!(state.to_bytes(), before, "{} {:?}", kind, amount);
        };

        // The wrong amount, or the wrong kind: the commitment doesn't match. (An instant receive
        // of 1000 would match: it changes the state exactly as minting 1000 does, so the state it
        // gives is the right one.)
        for (kind, amount) in [
            (AssetMinting, Some(999)),
            (AssetMinting, Some(1001)),
            (AssetMinting, Some(0)),
            (InstantReceiverAffirmation, Some(999)),
            (SenderAffirmation, Some(0)),
            (ReceiverAffirmation, None),
        ] {
            expect_unchanged(&mut state, kind, amount, ErrorCode::CommitmentMismatch);
        }
        // Updates that can't follow this state at all (balance 0, counter 0) are mismatches too.
        for (kind, amount) in [
            (SenderAffirmation, Some(1)),
            (InstantSenderAffirmation, Some(1)),
            (SenderUpdateCounter, None),
            (ReceiverRevertAffirmation, None),
            (ReceiverClaim, Some(5)),
            (SenderRevertAffirmation, Some(5)),
        ] {
            expect_unchanged(&mut state, kind, amount, ErrorCode::CommitmentMismatch);
        }
        // No balance reaches more than MAX_BALANCE: InvalidInput, whatever the state.
        for amount in [MAX_BALANCE + 1, u64::MAX] {
            expect_unchanged(
                &mut state,
                AssetMinting,
                Some(amount),
                ErrorCode::InvalidInput,
            );
            expect_unchanged(
                &mut state,
                SenderAffirmation,
                Some(amount),
                ErrorCode::InvalidInput,
            );
        }

        // A pending state survives a mismatch.
        state.inner.get_receiver_affirm_state().unwrap();
        assert!(state.has_pending_state());
        expect_unchanged(
            &mut state,
            AssetMinting,
            Some(1),
            ErrorCode::CommitmentMismatch,
        );
        assert!(state.has_pending_state());

        // The right update still applies, replacing the pending state.
        state
            .apply_observed(AssetMinting, Some(1000), &minted, 4)
            .unwrap();
        assert!(!state.has_pending_state());
        assert_eq!(state.leaf_index(), Some(4));
        assert_eq!(state.inner.current_state.balance, 1000);

        // Overflows are refused, not computed: a balance at MAX_BALANCE, a corrupted balance or
        // counter at the top of their range.
        let mut full = s0.clone();
        full.current_state.balance = MAX_BALANCE;
        full.current_state.counter = u64::MAX;
        let mut full = AccountAssetState::new(full);
        expect_unchanged(
            &mut full,
            AssetMinting,
            Some(1),
            ErrorCode::CommitmentMismatch,
        );
        expect_unchanged(
            &mut full,
            ReceiverAffirmation,
            None,
            ErrorCode::CommitmentMismatch,
        );
        expect_unchanged(
            &mut full,
            SenderAffirmation,
            Some(1),
            ErrorCode::CommitmentMismatch,
        );
        full.inner.current_state.balance = u64::MAX;
        expect_unchanged(
            &mut full,
            ReceiverClaim,
            Some(1),
            ErrorCode::CommitmentMismatch,
        );
        expect_unchanged(
            &mut full,
            InstantReceiverAffirmation,
            Some(MAX_BALANCE),
            ErrorCode::CommitmentMismatch,
        );
    }

    #[test]
    fn amount_required_and_forbidden() {
        let with_amount: BTreeSet<&str> = TransitionKind::ALL
            .iter()
            .filter(|k| k.takes_amount())
            .map(|k| k.as_str())
            .collect();
        assert_eq!(
            with_amount,
            BTreeSet::from([
                "AssetMinting",
                "SenderAffirmation",
                "ReceiverClaim",
                "SenderRevertAffirmation",
                "InstantSenderAffirmation",
                "InstantReceiverAffirmation",
            ])
        );
        let s0 = s0();
        let expected = s0.current_state.commitment().unwrap();
        for kind in TransitionKind::ALL {
            let bad: &[Option<Balance>] = if kind.takes_amount() {
                &[None]
            } else {
                &[Some(0), Some(5)]
            };
            for &amount in bad {
                let mut state = AccountAssetState::new(s0.clone());
                let before = state.to_bytes();
                let e = state
                    .apply_observed(kind, amount, &expected, 1)
                    .unwrap_err();
                assert_eq!(e.code, ErrorCode::InvalidInput, "{} {:?}", kind, amount);
                assert!(e.message.contains(kind.as_str()), "{}", e.message);
                assert_eq!(state.to_bytes(), before);
                assert_eq!(state.leaf_index(), None);
            }
        }
    }

    #[test]
    fn registration_kind_rejected() {
        let e = TransitionKind::from_str("AccountAssetRegistration").unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidInput);
        assert!(
            e.message.contains("deriveAccountAssetState"),
            "{}",
            e.message
        );
    }

    #[test]
    fn unknown_kind_rejected() {
        // The nine names parse, case-sensitively, to the kinds in SubQuery's order.
        let names: Vec<&str> = TransitionKind::ALL.iter().map(|k| k.as_str()).collect();
        assert_eq!(names, SUBQUERY_KINDS);
        for kind in TransitionKind::ALL {
            assert_eq!(TransitionKind::from_str(kind.as_str()), Ok(kind));
            assert_eq!(kind.to_string(), kind.as_str());
        }
        for bad in [
            "",
            "assetMinting",
            "ASSETMINTING",
            " AssetMinting",
            "AssetMinting ",
            "accountAssetRegistration",
            "Mint",
            "FeeAccountTopup",
        ] {
            let e = TransitionKind::from_str(bad).unwrap_err();
            assert_eq!(e.code, ErrorCode::UnknownTransitionKind, "{:?}", bad);
        }
    }

    #[test]
    fn commitment_from_hex_is_strict() {
        let commitment = s0().current_state.commitment().unwrap();
        let hex = hex_encode(&commitment.encode());
        for form in [
            hex.clone(),
            format!("0X{}", &hex[2..]),
            hex[2..].to_uppercase(),
        ] {
            assert_eq!(commitment_from_hex(&form), Ok(commitment), "{}", form);
        }
        assert_eq!(
            commitment_from_hex("zz").unwrap_err().code,
            ErrorCode::InvalidInput
        );
        for len in [0usize, 31, 33] {
            let e = commitment_from_hex(&hex_encode(&vec![0u8; len])).unwrap_err();
            assert_eq!(e.code, ErrorCode::DecodeFailed, "{} bytes", len);
        }
    }

    /// The commitments `tests/wasm_recovery.rs` replays (`apply_observed_transition_js_shape`):
    /// `ABANDON_ABOUT` account 0, registered for asset 1 as `0x07…07` with counter 0, then minted
    /// 1000, then a receiver affirmation.
    #[test]
    fn js_shape_commitments_are_dart() {
        let keys = MasterSeed::from_mnemonic(ABANDON_ABOUT.to_string(), Some(String::new()))
            .unwrap()
            .derive_account_keys_at(0)
            .unwrap()
            .inner
            .clone();
        let mut state = derive_initial_state(&keys, 1, &IdentityId([7; 32]), 0).unwrap();
        dart_step(&mut state, AssetMinting, 1000);
        assert_eq!(
            hex_encode(&state.current_state.commitment().unwrap().encode()),
            JS_MINTED_1000
        );
        dart_step(&mut state, ReceiverAffirmation, 0);
        assert_eq!(
            hex_encode(&state.current_state.commitment().unwrap().encode()),
            JS_THEN_RECEIVED
        );
    }

    const ABANDON_ABOUT: &str =
        "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
    /// Kept equal to `MINTED_1000` in `tests/wasm_recovery.rs`.
    const JS_MINTED_1000: &str =
        "0xa91f4eaa04c70712a9aa3dcbb83883ea47c8851ad4e5928d162892f9b915c190";
    /// Kept equal to `THEN_RECEIVED` in `tests/wasm_recovery.rs`.
    const JS_THEN_RECEIVED: &str =
        "0xe14f45efd846ee283959653b5c99d6a619757fa85d64ccf1b551f5fc691d923f";
}

#[cfg(test)]
mod role_tests {
    use super::*;
    use crate::test_support::fixed_keys;
    use crate::ErrorCode;
    use codec::Decode;
    use polymesh_dart::{AssetState as NativeAssetState, LegBuilder, PolymeshLimits};

    /// A leg of `amount` of asset 7 from `sender` to `receiver`, with no mediators or auditors.
    fn leg(
        sender: &NativeAccountKeys,
        receiver: &NativeAccountKeys,
        amount: Balance,
    ) -> NativeLegEncrypted {
        let asset = NativeAssetState::new::<PolymeshLimits>(7, &[], &[]).unwrap();
        LegBuilder::new(
            sender.public_keys(),
            receiver.public_keys(),
            asset,
            amount,
            vec![],
        )
        .encrypt::<_, PolymeshLimits>(&mut rand::rngs::OsRng)
        .unwrap()
        .leg_enc()
        .unwrap()
    }

    /// One role vocabulary: each DART role kind has the `Role` of its name, and the `.d.ts`
    /// declares exactly those names as `LegRole`.
    #[test]
    fn role_names_dart_role_kinds() {
        let kinds = [
            (LegRoleKind::Sender, "Sender"),
            (LegRoleKind::Receiver, "Receiver"),
            (LegRoleKind::Mediator, "Mediator"),
            (LegRoleKind::Auditor, "Auditor"),
        ];
        for (kind, name) in kinds {
            assert_eq!(Role::from(kind).as_str(), name);
        }
        assert_eq!(Role::ALL.len(), kinds.len());
        assert!(Role::TYPESCRIPT
            .ends_with("export type LegRole = 'Sender' | 'Receiver' | 'Mediator' | 'Auditor';\n"));
    }

    #[test]
    fn identifies_sender_receiver_and_none() {
        let (sender, receiver) = (fixed_keys("sender"), fixed_keys("receiver"));
        let leg = leg(&sender, &receiver, 1000);
        assert_eq!(identify_role(&leg, &sender).unwrap(), Some(Role::Sender));
        assert_eq!(
            identify_role(&leg, &receiver).unwrap(),
            Some(Role::Receiver)
        );
        assert_eq!(identify_role(&leg, &fixed_keys("other")).unwrap(), None);
    }

    #[test]
    fn identifies_the_role_of_a_maximum_amount_leg() {
        let (sender, receiver) = (fixed_keys("sender"), fixed_keys("receiver"));
        let leg = leg(&sender, &receiver, MAX_BALANCE);
        assert_eq!(identify_role(&leg, &sender).unwrap(), Some(Role::Sender));
        assert_eq!(
            identify_role(&leg, &receiver).unwrap(),
            Some(Role::Receiver)
        );
    }

    #[test]
    fn malformed_leg_is_decode_failed() {
        // A SCALE byte vector whose payload is not a compressed `LegEncryption`.
        let bytes = vec![0xffu8; 40].encode();
        let leg = <NativeLegEncrypted as Decode>::decode(&mut &bytes[..]).unwrap();
        let err = identify_role(&leg, &fixed_keys("sender")).unwrap_err();
        assert_eq!(err.code, ErrorCode::DecodeFailed);
    }

    #[test]
    fn dart_errors_map_by_kind() {
        let decode = polymesh_dart::Error::ArkworksSerializationError(
            ark_serialize::SerializationError::InvalidData,
        );
        assert_eq!(is_party_error(decode).code, ErrorCode::DecodeFailed);
        let other = polymesh_dart::Error::LegDecryptionError("Inverse failed".into());
        assert_eq!(is_party_error(other).code, ErrorCode::Internal);
    }
}
