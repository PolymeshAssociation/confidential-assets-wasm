//! The wasm-bindgen surface of [`crate::recovery`].

use wasm_bindgen::prelude::*;

use codec::Encode;

use polymesh_dart::{AccountStateCommitment, Balance};

use super::{
    commitment_from_hex, derive_initial_state, nullifier_from_hex, upcoming_nullifiers,
    NullifierSkGenCounter, TransitionKind, COUNTER_RANGE, COUNT_RANGE,
};
use crate::convert::{
    describe, parse_balance, parse_did, parse_string, parse_u32, parse_u64, parse_uint,
    OptionsObject,
};
use crate::core::codec::hex_encode;
use crate::{AccountAssetState, AccountKeys, DidLike, WasmError, WasmResult};

/// A registration counter argument: `undefined` (0) or a number that is an integer from 0 to
/// 65535. Nothing is coerced: `null`, `"1"`, `1n` and `1.5` are rejected with `InvalidInput`
/// `Invalid counter: expected an integer from 0 to 65535, not …`.
pub(crate) fn parse_counter(counter: &JsValue) -> WasmResult<NullifierSkGenCounter> {
    if counter.is_undefined() {
        return Ok(0);
    }
    // At most 65535, so the cast is exact.
    Ok(parse_uint(counter, "counter", COUNTER_RANGE)? as NullifierSkGenCounter)
}

#[wasm_bindgen]
impl AccountKeys {
    /// Derives the account asset state that registering this account for an asset created,
    /// from the keys alone: the first step of recovering a lost state.
    ///
    /// The result is the state `accountAssetRegistration(assetId, did, counter)` returns, without
    /// generating a proof. It has no pending state and no leaf index: find the registration on
    /// chain (its account tree leaf is `commitment()`), then call `setLeafIndex`.
    ///
    /// # Arguments
    /// * `assetId` - The numeric identifier of the confidential asset.
    /// * `did` - The identity ID (DID) the account was registered with: a `0x` hex string or a
    ///   32-byte `Uint8Array`.
    /// * `counter` - The nullifier counter the registration used, an integer from 0 to 65535.
    ///   Defaults to 0 (the counter `accountAssetRegistration` uses by default) when omitted.
    ///
    /// # Errors
    /// * Throws an `InvalidInput` error if the DID is invalid, or if `counter` isn't `undefined`
    ///   or a number that is an integer from 0 to 65535. Nothing is coerced.
    ///
    /// # Example
    /// ```javascript
    /// const state = keys.deriveAccountAssetState(assetId, myDid);
    /// // Look up state.commitment() on chain to find the registration's leaf index.
    /// state.setLeafIndex(leafIndex);
    /// ```
    #[wasm_bindgen(js_name = deriveAccountAssetState)]
    pub fn derive_account_asset_state(
        &self,
        #[wasm_bindgen(js_name = assetId, unchecked_param_type = "number")] asset_id: JsValue,
        did: DidLike,
        #[wasm_bindgen(unchecked_optional_param_type = "number")] counter: JsValue,
    ) -> Result<AccountAssetState, JsValue> {
        let asset_id = parse_u32(&asset_id, "assetId")?;
        let did = parse_did(&did)?;
        let counter = parse_counter(&counter)?;
        let state = derive_initial_state(&self.inner, asset_id, &did, counter)?;
        Ok(AccountAssetState::new(state))
    }
}

/// A nullifier count argument: a number that is an integer from 1 to 256. Nothing is coerced:
/// `undefined`, `null`, `true`, `"5"`, `5n` and `5.5` are rejected with `InvalidInput`
/// `Invalid count: expected an integer from 1 to 256, not …`.
fn parse_count(count: &JsValue) -> WasmResult<usize> {
    Ok(parse_uint(count, "count", COUNT_RANGE)? as usize)
}

#[wasm_bindgen]
impl AccountAssetState {
    /// Computes the nullifiers of this state and of the states after it: entry `i` is the
    /// nullifier of the state after `i` more state changes, which the `(i+1)`-th change publishes
    /// (entry 0 is `nullifier()`, which the next change publishes).
    ///
    /// The sequence depends only on the keys and the registration, not on the transactions'
    /// types, amounts or the balance, so a recovering host computes it from
    /// `deriveAccountAssetState`, looks the chain's state updates up by nullifier (or by
    /// `nullifierPrefix`, for privacy), and replays them in order. A pending state is ignored:
    /// the list starts at the current state.
    ///
    /// Looking nullifiers up exactly in an indexer or RPC node you don't run links them, and the
    /// account's future transactions, to you; see `nullifierPrefix`.
    ///
    /// # Arguments
    /// * `count` - How many nullifiers to compute: a number that is an integer from 1 to 256.
    ///
    /// # Returns
    /// The nullifiers, each `0x` + the lowercase hex of its 32-byte SCALE encoding, as
    /// `nullifier()` returns it.
    ///
    /// # Errors
    /// * Throws an `InvalidInput` error if `count` isn't a number that is an integer from 1 to
    ///   256. Nothing is coerced: `"5"`, `null`, `true` and `5.5` are rejected.
    ///
    /// # Example
    /// ```javascript
    /// const state = keys.deriveAccountAssetState(assetId, myDid);
    /// const upcoming = state.upcomingNullifiers(32); // upcoming[0] === state.nullifier()
    /// ```
    #[wasm_bindgen(js_name = upcomingNullifiers)]
    pub fn upcoming_nullifiers(
        &self,
        #[wasm_bindgen(unchecked_param_type = "number")] count: JsValue,
    ) -> Result<Vec<String>, JsValue> {
        let count = parse_count(&count)?;
        let nullifiers = upcoming_nullifiers(&self.inner.current_state, count)?;
        Ok(nullifiers.iter().map(|n| hex_encode(&n.encode())).collect())
    }

    /// Replays one account state update observed on chain (or in an indexer), and accepts it only
    /// if it reproduces the leaf the chain inserted.
    ///
    /// It applies the transition `kind`, moving `amount`, to this state, and compares the new
    /// state's commitment with `newCommitment`. Only an exact match is accepted: then the new
    /// state becomes the current state, any pending state is dropped (the chain's update is what
    /// happened, whether or not the pending state was the same transaction), and the leaf index
    /// is set to `leafIndex`. On any error, nothing changes.
    ///
    /// What this verifies is the cryptographic state: the balance, the counter and the randomness
    /// are accepted only if they reproduce `newCommitment`, so a wrong or malicious indexer can't
    /// make the host adopt a wrong state, only stop replay with `CommitmentMismatch`. The leaf
    /// index is not verified: `leafIndex` is taken as given and is saved by `toBytes()`. Before
    /// persisting the recovered state (step 3 of `docs/RECOVERY.md`), check that the chain's
    /// account leaf at `leafIndex()` equals `commitment()`. A wrong leaf index can't move funds:
    /// the next proof built from it would fail verification.
    ///
    /// It also resynchronises a state whose transaction landed but whose `commitPendingState` was
    /// never called (say, the tab closed): replay the update, and the pending state is cleared.
    ///
    /// # Arguments
    /// * `transition` - An `ObservedTransition`, a plain object, as the indexer's
    ///   `ConfidentialAccountStateUpdate` gives it. Other properties are ignored.
    ///   * `kind` - The update's `ConfidentialAccountStateUpdateKind` name, case-sensitive:
    ///     `"AssetMinting"`, `"SenderAffirmation"`, `"ReceiverAffirmation"`,
    ///     `"SenderUpdateCounter"`, `"ReceiverClaim"`, `"SenderRevertAffirmation"`,
    ///     `"ReceiverRevertAffirmation"`, `"InstantSenderAffirmation"` or
    ///     `"InstantReceiverAffirmation"`.
    ///   * `amount` - A `BalanceLike`: the minted amount for `AssetMinting` (public in the update),
    ///     otherwise the leg amount decrypted from the update's leg. Required for the kinds that
    ///     move an amount, and must be left out (`undefined` or `null`) for `ReceiverAffirmation`,
    ///     `SenderUpdateCounter` and `ReceiverRevertAffirmation`: `null` and `undefined` both
    ///     mean no amount.
    ///   * `newCommitment` - The leaf the update inserted, as a hex string (32 bytes, with an
    ///     optional `0x` or `0X` prefix and digits in either case), as `commitment()` returns it.
    ///   * `leafIndex` - That leaf's index, a `bigint`. Indexers usually return IDs as strings:
    ///     wrap them with `BigInt(...)`, since a string or a `number` is rejected.
    ///
    /// # Errors
    /// * Throws an `InvalidInput` error if `transition` isn't a plain object (an array or a class
    ///   instance isn't), if reading a field throws, if a field has the wrong
    ///   type (nothing is coerced: a `number` isn't a leaf index), if
    ///   `newCommitment` isn't hex, if `amount` is missing or present against the rules above or
    ///   is more than the maximum balance, or if `kind` is `"AccountAssetRegistration"` (that is
    ///   the initial state: use `AccountKeys.deriveAccountAssetState`).
    /// * Throws an `UnknownTransitionKind` error for any other `kind`.
    /// * Throws a `DecodeFailed` error if `newCommitment` is hex of a length other than 32 bytes.
    /// * Throws a `CommitmentMismatch` error if the new state's commitment isn't `newCommitment`,
    ///   or if the update can't follow this state at all (it would take the balance or the
    ///   counter out of range): the update, the amount or this state is wrong. Stop replaying.
    ///
    /// # Example
    /// ```javascript
    /// for (const u of updates) { // in nullifier order, from state.upcomingNullifiers(...)
    ///   const amount = u.kind === 'AssetMinting' ? u.amount : decryptedLegAmount(u.leg);
    ///   state.applyObservedTransition({
    ///     kind: u.kind,
    ///     amount, // leave out for ReceiverAffirmation, SenderUpdateCounter, ReceiverRevertAffirmation
    ///     newCommitment: u.leaf.value,
    ///     leafIndex: BigInt(u.leaf.leafIndex),
    ///   });
    /// }
    /// ```
    #[wasm_bindgen(js_name = applyObservedTransition)]
    pub fn apply_observed_transition(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "ObservedTransition")] transition: JsValue,
    ) -> Result<(), JsValue> {
        let t = parse_observed_transition(&transition)?;
        self.apply_observed(t.kind, t.amount, &t.new_commitment, t.leaf_index)?;
        Ok(())
    }
}

/// An `ObservedTransition` argument, parsed.
struct ObservedTransition {
    kind: TransitionKind,
    amount: Option<Balance>,
    new_commitment: AccountStateCommitment,
    leaf_index: u64,
}

/// Parses an `ObservedTransition`, an [`OptionsObject`] (so a plain object; other properties are
/// ignored): `kind` a string, `amount` `undefined`, `null` or a `BalanceLike`, `newCommitment` a
/// hex string and `leafIndex` a `bigint`. Nothing is coerced; a wrong type is `InvalidInput`
/// naming the field.
fn parse_observed_transition(t: &JsValue) -> WasmResult<ObservedTransition> {
    let t = OptionsObject::parse(
        t,
        "transition",
        "{ kind, amount?, newCommitment, leafIndex }",
    )?;

    let kind: TransitionKind = parse_string(&t.get("kind")?, "kind")?.parse()?;
    let amount = t
        .field("amount")?
        .map(|amount| parse_balance(&amount, "amount"))
        .transpose()?;
    let new_commitment =
        commitment_from_hex(&parse_string(&t.get("newCommitment")?, "newCommitment")?)?;
    let leaf_index = parse_u64(&t.get("leafIndex")?, "leafIndex")?;

    Ok(ObservedTransition {
        kind,
        amount,
        new_commitment,
        leaf_index,
    })
}

/// Gets a nullifier's prefix, the 16-bit bucket used for privacy-preserving lookups: the first
/// two bytes of the nullifier's 32-byte SCALE encoding, read as a big-endian unsigned integer.
/// In hex, it is the first four digits after `0x` (`0x27f4…` has prefix `0x27f4`, 10228).
///
/// Asking an indexer or RPC node for an exact nullifier tells its operator which updates are
/// yours. Fetching the whole bucket of updates with the nullifier's prefix (about 1/65536 of
/// them), mixed with decoy prefixes, and matching locally reveals less. The chain's nullifier
/// set uses the `Identity` hasher, so the same prefix also lists a bucket of its storage keys.
///
/// # Arguments
/// * `nullifier` - A nullifier as `nullifier()` or `upcomingNullifiers()` returns it: 32 bytes of
///   hex, with an optional `0x` or `0X` prefix and digits in either case.
///
/// # Returns
/// The prefix, a `number` from 0 to 65535.
///
/// # Errors
/// * Throws an `InvalidInput` error if `nullifier` isn't a string of hex. Nothing is coerced: a
///   number, `bigint` or `Uint8Array` is rejected.
/// * Throws a `DecodeFailed` error if it is hex of a length other than 32 bytes.
///
/// # Example
/// ```javascript
/// const prefix = nullifierPrefix(state.nullifier()); // 0 to 65535
/// ```
#[wasm_bindgen(js_name = nullifierPrefix)]
pub fn nullifier_prefix(
    #[wasm_bindgen(unchecked_param_type = "string")] nullifier: JsValue,
) -> Result<u16, JsValue> {
    let hex = nullifier.as_string().ok_or_else(|| {
        WasmError::invalid_input(format!(
            "Nullifier must be a hex string, not {}",
            describe(&nullifier)
        ))
    })?;
    let n = nullifier_from_hex(&hex)?;
    Ok(super::nullifier_prefix(&n))
}
