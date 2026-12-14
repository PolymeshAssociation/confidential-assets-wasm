//! Decrypting a leg with DART, with DART's errors as error codes: as its sender or receiver, and
//! as a mediator or an auditor, with errors for the caller's bounds.

use ark_ec::{AffineRepr as _, CurveGroup as _};
use polymesh_dart::{
    dart_gens, AccountKeys, AccountPublicKey, AssetId, Balance, DecryptedLeg, EncryptionKeyPair,
    Error as DartError, Leg, LegEncrypted, LegRole, LegRoleKind, PallasScalar, MAX_BALANCE,
};

use crate::{WasmError, WasmResult};

/// Decrypts `leg` with `keys` as its sender or receiver, with DART's
/// `LegEncrypted::try_decrypt_partial`: `None` if `keys` are neither. A leg that hides the
/// counterparty from that party decrypts with the counterparty's key `None`.
///
/// # Errors
/// - `DecodeFailed` when the leg doesn't decode.
/// - `DecryptFailed` when `keys` are the leg's sender or receiver but the leg doesn't decrypt.
pub fn decrypt_as_sender_or_receiver(
    leg: &LegEncrypted,
    keys: &AccountKeys,
) -> WasmResult<Option<(DecryptedLeg, LegRole)>> {
    leg.try_decrypt_partial(keys).map_err(leg_decrypt_error)
}

/// Decrypts `leg` with an asset encryption key (a mediator's or an auditor's) with DART's
/// `LegEncrypted::try_decrypt_with_key`.
///
/// Returns:
/// - `Ok(None)` when `keys` doesn't decrypt the leg within the bounds, as DART reports it: a key
///   that isn't the leg's, or a leg whose hidden asset ID is over `max_asset_id` for an auditor (a
///   bounded search can't tell the two apart). With a revealed asset ID only the amount finds the
///   key entry, so an amount over `max_amount` is `Ok(None)` too; `max_asset_id` bounds only the
///   search for a hidden asset ID.
/// - `Ok(Some((leg, role)))` when it does. The role is `Mediator` with the mediator's index when
///   `affirmation_key` is one of the leg's mediators, otherwise `Auditor` with the index of the
///   key entry.
///
/// # Errors
/// - `AssetMismatch` when `affirmation_key` is one of the leg's mediators but the leg's asset ID
///   is over `max_asset_id`.
/// - `AmountMismatch` when `keys` is the leg's but its amount is over `max_amount`.
/// - `DecryptFailed` when, with no `max_amount`, the amount isn't in the range any leg amount is
///   in (a leg the chain accepted can't cause it), or the leg's encryption is inconsistent.
/// - `DecodeFailed` when the leg or `affirmation_key` doesn't decode.
pub fn decrypt_as_mediator_or_auditor(
    leg: &LegEncrypted,
    keys: &EncryptionKeyPair,
    affirmation_key: Option<&AccountPublicKey>,
    max_asset_id: Option<AssetId>,
    max_amount: Option<Balance>,
) -> WasmResult<Option<(Leg, LegRole)>> {
    // No leg holds more than `MAX_BALANCE`, so a larger bound only lengthens the search for a key
    // that isn't the leg's.
    let max_amount = max_amount.map(|max| max.min(MAX_BALANCE));
    match leg.try_decrypt_with_key(keys, None, affirmation_key, max_asset_id, max_amount) {
        Ok(decrypted) => Ok(Some(decrypted)),
        Err(DartError::NotAParty | DartError::NotAPartyOrAmountExceedsBound(_)) => Ok(None),
        Err(DartError::AssetIdExceedsBound(max)) => Err(WasmError::asset_mismatch(format!(
            "The leg's asset ID is over maxAssetId ({})",
            max
        ))),
        Err(DartError::AmountExceedsBound(max)) if max_amount.is_some() => Err(
            WasmError::amount_mismatch(format!("The leg's amount is over maxAmount ({})", max)),
        ),
        Err(e) => Err(leg_decrypt_error(e)),
    }
}

/// The mediator affirmation keys of `leg`, recovered with `keys` after it decrypted the leg in
/// `role`: the mediators' account public keys in the leg's order, or `None` when the leg holds
/// no mediator entries (its asset ID is revealed). `affirmation_key` is the option the decrypt
/// was made with.
///
/// # Errors
/// As [`decrypt_as_mediator_or_auditor`]'s decrypt errors.
pub fn mediator_affirmation_keys(
    leg: &LegEncrypted,
    keys: &EncryptionKeyPair,
    affirmation_key: Option<&AccountPublicKey>,
    role: &LegRole,
) -> WasmResult<Option<Vec<AccountPublicKey>>> {
    let (key_index, affirmation_key) = match role.kind {
        LegRoleKind::Auditor => (role.index.map(usize::from), None),
        _ => (None, affirmation_key),
    };
    leg.mediator_affirmation_keys(keys, key_index, affirmation_key)
        .map_err(leg_decrypt_error)
}

/// The error for a DART error from decrypting a leg: `DecodeFailed` when the leg's bytes don't
/// decode, otherwise `DecryptFailed`, with DART's text.
pub(crate) fn leg_decrypt_error(e: DartError) -> WasmError {
    match e {
        DartError::ArkworksSerializationError(_) | DartError::DecodeError => {
            WasmError::decode_failed(format!("Failed to decode encrypted leg: {}", e))
        }
        _ => WasmError::decrypt_failed(format!("Failed to decrypt the leg: {}", e)),
    }
}

/// Decrypts `leg` with `keys` in the sender's or the receiver's role, `role`: `None` if `keys`
/// aren't the leg's party in that role. A leg whose sender and receiver are both `keys` decrypts
/// in either role: DART's `try_decrypt_partial` reports it as the sender's, with `keys`'
/// encryption public key as both its sender and its receiver.
///
/// # Errors
/// As [`decrypt_as_sender_or_receiver`].
pub fn decrypt_as_role(
    leg: &LegEncrypted,
    keys: &AccountKeys,
    role: LegRoleKind,
) -> WasmResult<Option<DecryptedLeg>> {
    Ok(match decrypt_as_sender_or_receiver(leg, keys)? {
        Some((leg, found)) if found.kind == role => Some(leg),
        Some((leg, found))
            if found.kind == LegRoleKind::Sender && leg.receiver == Some(keys.enc.public) =>
        {
            Some(leg)
        }
        _ => None,
    })
}

/// Returns whether `keys` is one of the leg's asset encryption keys and the leg's amount is
/// `amount`: whether `sk * (ct_amount - amount * G_v)` equals a key entry's ephemeral key
/// `r_3 * pk_i`, one scalar multiplication whatever the amount.
///
/// # Errors
/// `DecodeFailed` when the leg doesn't decode.
pub fn decrypts_amount_as(
    leg: &LegEncrypted,
    keys: &EncryptionKeyPair,
    amount: Balance,
) -> WasmResult<bool> {
    let leg = leg.decode().map_err(leg_decrypt_error)?;
    let amount_point = dart_gens().leg_asset_value_gen() * PallasScalar::from(amount);
    let eph_r3 =
        ((leg.ct_amount().into_group() - amount_point) * keys.secret.inner().0).into_affine();
    Ok(leg.eph_pk_enc_keys.iter().any(|eph| eph.r3 == eph_r3))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::fixed_keys;
    use crate::ErrorCode;
    use polymesh_dart::{
        AssetState, LegBuilder, LegConfig, LegRoleKind, PartyVisibility, PolymeshLimits,
    };

    /// Asset 7 with `mediator` as its mediator (whose encryption key is the asset's only key).
    fn asset(mediator: &AccountKeys) -> AssetState {
        let public = mediator.public_keys();
        AssetState::new::<()>(7, &[(public.acct, public.enc)], &[]).unwrap()
    }

    /// A leg of 100 of `asset`, with its asset ID revealed or hidden.
    fn encrypt(asset: &AssetState, reveal_asset_id: bool) -> LegEncrypted {
        let builder = LegBuilder {
            sender: fixed_keys("sender").public_keys(),
            receiver: fixed_keys("receiver").public_keys(),
            asset: asset.clone(),
            amount: 100,
            config: LegConfig {
                reveal_asset_id,
                ..LegConfig::default()
            },
            public_enc_keys: vec![],
        };
        builder
            .encrypt::<_, PolymeshLimits>(&mut rand::rngs::OsRng)
            .unwrap()
            .leg_enc()
            .unwrap()
    }

    /// The outcome of decrypting `leg` with `keys`: the role kind, `None` for not a party, or the
    /// error code.
    fn outcome(
        leg: &LegEncrypted,
        keys: &AccountKeys,
        affirmation: bool,
        max_asset_id: Option<AssetId>,
        max_amount: Option<Balance>,
    ) -> Result<Option<LegRoleKind>, ErrorCode> {
        let affirmation_key = affirmation.then(|| keys.public_keys().acct);
        decrypt_as_mediator_or_auditor(
            leg,
            &keys.enc,
            affirmation_key.as_ref(),
            max_asset_id,
            max_amount,
        )
        .map(|decrypted| decrypted.map(|(_, role)| role.kind))
        .map_err(|e| e.code)
    }

    /// Each of DART's outcomes maps to its result or code, for a hidden asset ID.
    #[test]
    fn hidden_asset_id_outcomes() {
        use LegRoleKind::*;
        let mediator = fixed_keys("mediator");
        let stranger = fixed_keys("stranger");
        let leg = encrypt(&asset(&mediator), false);
        let (leg_values, role) =
            decrypt_as_mediator_or_auditor(&leg, &mediator.enc, None, None, None)
                .unwrap()
                .unwrap();
        assert_eq!((leg_values.asset_id, leg_values.amount), (7, 100));
        assert_eq!((role.kind, role.index), (Auditor, Some(0)));

        let rows: [(&AccountKeys, bool, Option<AssetId>, Option<Balance>, _); 9] = [
            (&mediator, true, None, None, Ok(Some(Mediator))),
            (&mediator, false, Some(7), Some(100), Ok(Some(Auditor))),
            (&stranger, true, None, None, Ok(None)),
            (
                &mediator,
                true,
                None,
                Some(99),
                Err(ErrorCode::AmountMismatch),
            ),
            (
                &mediator,
                false,
                None,
                Some(99),
                Err(ErrorCode::AmountMismatch),
            ),
            (
                &mediator,
                true,
                Some(6),
                None,
                Err(ErrorCode::AssetMismatch),
            ),
            (&mediator, false, Some(6), None, Ok(None)),
            (&stranger, false, Some(6), Some(99), Ok(None)),
            (&mediator, false, Some(7), Some(u64::MAX), Ok(Some(Auditor))),
        ];
        for (keys, affirmation, max_asset_id, max_amount, expected) in rows {
            assert_eq!(
                outcome(&leg, keys, affirmation, max_asset_id, max_amount),
                expected,
                "affirmation {affirmation}, maxAssetId {max_asset_id:?}, maxAmount {max_amount:?}"
            );
        }
    }

    /// With a revealed asset ID only the amount identifies the key entry, so an amount over the
    /// bound is `None`; `maxAssetId` bounds no search there, so it doesn't apply. A bound over
    /// `MAX_BALANCE` costs a key that isn't the leg's no more than `MAX_BALANCE` does.
    #[test]
    fn revealed_asset_id_outcomes() {
        let mediator = fixed_keys("mediator");
        let stranger = fixed_keys("stranger");
        let leg = encrypt(&asset(&mediator), true);
        let rows: [(&AccountKeys, Option<AssetId>, Option<Balance>, _); 4] = [
            (
                &mediator,
                Some(7),
                Some(100),
                Ok(Some(LegRoleKind::Auditor)),
            ),
            (&mediator, None, Some(99), Ok(None)),
            (&mediator, Some(6), None, Ok(Some(LegRoleKind::Auditor))),
            (&stranger, None, Some(u64::MAX), Ok(None)),
        ];
        for (keys, max_asset_id, max_amount, expected) in rows {
            assert_eq!(
                outcome(&leg, keys, true, max_asset_id, max_amount),
                expected,
                "maxAssetId {max_asset_id:?}, maxAmount {max_amount:?}"
            );
        }
    }

    /// A leg that isn't a `LegEncryption` is `DecodeFailed`; one that decodes but can't be
    /// decrypted is `DecryptFailed`.
    #[test]
    fn malformed_legs() {
        let mediator = fixed_keys("mediator");
        let bytes = codec::Encode::encode(&vec![0xffu8; 40]);
        let garbage: LegEncrypted = codec::Decode::decode(&mut &bytes[..]).unwrap();
        assert_eq!(
            outcome(&garbage, &mediator, false, None, None),
            Err(ErrorCode::DecodeFailed)
        );
        let sender = fixed_keys("sender");
        assert_eq!(
            decrypt_as_sender_or_receiver(&garbage, &sender)
                .unwrap_err()
                .code,
            ErrorCode::DecodeFailed
        );
        // A hidden asset ID with an entry missing its asset ID key.
        let mut leg_enc = encrypt(&asset(&mediator), false).decode().unwrap();
        for entry in &mut leg_enc.eph_pk_enc_keys {
            entry.r4 = None;
        }
        let broken = LegEncrypted::new(leg_enc).unwrap();
        assert_eq!(
            outcome(&broken, &mediator, false, None, None),
            Err(ErrorCode::DecryptFailed)
        );
    }

    /// A leg of 100 of `asset` from `sender` to `receiver`, with `config`.
    fn encrypt_between(
        sender: &AccountKeys,
        receiver: &AccountKeys,
        asset: &AssetState,
        config: LegConfig,
    ) -> LegEncrypted {
        LegBuilder {
            sender: sender.public_keys(),
            receiver: receiver.public_keys(),
            asset: asset.clone(),
            amount: 100,
            config,
            public_enc_keys: vec![],
        }
        .encrypt::<_, PolymeshLimits>(&mut rand::rngs::OsRng)
        .unwrap()
        .leg_enc()
        .unwrap()
    }

    /// The asset's encryption key finds a leg's exact amount, revealed asset ID or hidden, and no
    /// other amount; another key finds none.
    #[test]
    fn decrypts_amount_as_only_the_amount() {
        let mediator = fixed_keys("mediator");
        let asset = asset(&mediator);
        let (sender, receiver) = (fixed_keys("sender"), fixed_keys("receiver"));
        for reveal_asset_id in [false, true] {
            let config = LegConfig {
                reveal_asset_id,
                visibility: PartyVisibility::FullVisibility,
            };
            let leg = encrypt_between(&sender, &receiver, &asset, config);
            let decrypts =
                |keys: &AccountKeys, amount| decrypts_amount_as(&leg, &keys.enc, amount).unwrap();
            assert!(decrypts(&mediator, 100), "{config:?}");
            for amount in [0, 99, 101, MAX_BALANCE] {
                assert!(!decrypts(&mediator, amount), "{config:?}, {amount}");
            }
            assert!(!decrypts(&sender, 100), "{config:?}");
        }
    }

    /// An account that is both a leg's sender and its receiver decrypts it in either role, with
    /// its own key on both sides, whatever the leg hides; a party of another leg decrypts it only
    /// in its own role.
    #[test]
    fn decrypt_as_role_of_each_party() {
        use LegRoleKind::{Receiver, Sender};
        let asset = asset(&fixed_keys("mediator"));
        let account = fixed_keys("account");
        let other = fixed_keys("other");
        for reveal_asset_id in [false, true] {
            for visibility in [
                PartyVisibility::FullVisibility,
                PartyVisibility::NoVisibility,
            ] {
                let config = LegConfig {
                    reveal_asset_id,
                    visibility,
                };
                let both = encrypt_between(&account, &account, &asset, config);
                for role in [Sender, Receiver] {
                    let leg = decrypt_as_role(&both, &account, role).unwrap().unwrap();
                    assert_eq!(
                        (leg.sender, leg.receiver, leg.amount),
                        (Some(account.enc.public), Some(account.enc.public), 100),
                        "{config:?}, {role:?}"
                    );
                    assert_eq!(decrypt_as_role(&both, &other, role).unwrap(), None);
                }

                let leg = encrypt_between(&account, &other, &asset, config);
                let decrypts = |keys, role| decrypt_as_role(&leg, keys, role).unwrap().is_some();
                assert!(decrypts(&account, Sender), "{config:?}");
                assert!(!decrypts(&account, Receiver), "{config:?}");
                assert!(decrypts(&other, Receiver), "{config:?}");
                assert!(!decrypts(&other, Sender), "{config:?}");
            }
        }
    }
}
