//! Decrypting a leg as a mediator or an auditor, telling a leg that exceeds the caller's bounds
//! apart from a leg the key can't decrypt.
//!
//! DART's `LegEncrypted::try_decrypt_with_key` can't be used for this. Without a key index it
//! tries each of the leg's encryption key entries with the bounds, ignores every error, and when
//! none decrypts returns one `LegDecryptionError("Failed to decrypt leg with provided key")`
//! (polymesh-dart `src/bp/leg.rs`, `try_decrypt_with_key`). A wrong key and an amount over
//! `max_amount` both fail the same way inside it: `decrypt_amount` (dart-bp `src/leg/mod.rs`)
//! returns `DecryptionFailed("Discrete log of `amount` failed.")` for both, because a wrong key
//! decrypts the amount to a random point that the bounded discrete-log search doesn't find.
//!
//! [`decrypt_as_mediator_or_auditor`] makes the same calls on the decoded leg, in an order that
//! separates the cases. As DART's own `LegEncrypted::is_party` does for an auditor, it first finds
//! the key entry that decrypts the leg's hidden asset ID: an asset ID is below 2^32, and a wrong
//! key gives a random point whose discrete log is below 2^32 with probability about 2^-222. Once
//! the key is known to be the leg's, a failed amount search can only mean the amount is over
//! the bound.

use ark_ec::{AffineRepr as _, CurveGroup as _};
use ark_ff::Field as _;
use polymesh_dart::{
    dart_gens, AccountPublicKey, AssetId, Balance, EncryptionKeyPair, EncryptionPublicKey, Leg,
    LegEncrypted, LegRole, PallasA, PallasScalar, MAX_ASSET_ID, MAX_BALANCE,
};
use zeroize::Zeroizing;

use crate::{WasmError, WasmResult};

/// Decrypts `leg` with an asset encryption key (a mediator's or an auditor's), as DART's
/// `LegEncrypted::try_decrypt_with_key(keys, None, affirmation_key, max_asset_id, max_amount)`
/// does, but with errors for the bounds.
///
/// Returns:
/// - `Ok(None)` when `keys` doesn't decrypt the leg (not a party).
/// - `Ok(Some((leg, role)))` when it does. The role is `Mediator` with the mediator's index when
///   `affirmation_key` is given and is one of the leg's mediators, otherwise `Auditor` with the
///   index of the key entry, exactly as DART reports it.
///
/// # Errors
/// - `AssetMismatch` when `keys` is the leg's but its asset ID is over `max_asset_id`.
/// - `AmountMismatch` when `keys` is the leg's but its amount is over `max_amount`.
/// - `DecodeFailed` when the leg doesn't decode as a `LegEncryption`, or decodes with a hidden
///   asset ID but a key entry without the asset ID's ephemeral key (DART would panic on it).
/// - `DecryptFailed` when, with no `max_amount`, the amount isn't in the 48-bit range any leg
///   amount is in. A leg the chain accepted can't cause it.
/// - `Internal` when the secret key is zero, `affirmation_key` is not a point, or a decrypted
///   key is not a valid encryption public key. Valid keys can't cause these.
///
/// When the asset ID is revealed (no asset ID ciphertext), only the amount can find the key
/// entry, so an amount over `max_amount` returns `Ok(None)`: with a bounded search a wrong key
/// and an amount over the bound can't be told apart. Legs built by this library hide the asset
/// ID. A revealed asset ID over `max_asset_id` is `AssetMismatch` once the amount decrypts.
///
/// `max_asset_id` still bounds the first asset ID search, as in DART. Only if it finds nothing
/// is the search repeated up to `MAX_ASSET_ID`, to tell `AssetMismatch` from not a party, so a
/// bound costs one more search on legs the key can't decrypt.
pub fn decrypt_as_mediator_or_auditor(
    leg: &LegEncrypted,
    keys: &EncryptionKeyPair,
    affirmation_key: Option<&AccountPublicKey>,
    max_asset_id: Option<AssetId>,
    max_amount: Option<Balance>,
) -> WasmResult<Option<(Leg, LegRole)>> {
    let leg_enc = leg
        .decode()
        .map_err(|e| WasmError::decode_failed(format!("Failed to decode encrypted leg: {}", e)))?;
    let sk = &keys.secret.inner().0;
    let sk_inv: Zeroizing<PallasScalar> = Zeroizing::new(
        sk.inverse()
            .ok_or_else(|| WasmError::internal("The encryption secret key is zero"))?,
    );
    let enc_gen = dart_gens().leg_asset_value_gen().into_group();
    let entries = leg_enc.eph_pk_enc_keys.len();
    // No leg holds more than `MAX_BALANCE`, so a larger bound only makes the search longer.
    let amount_bound = max_amount.map_or(MAX_BALANCE, |max| max.min(MAX_BALANCE));
    let decrypt_amount = |index: usize| {
        leg_enc
            .decrypt_amount(&sk_inv, false, index, enc_gen, amount_bound)
            .ok()
    };

    let (index, asset_id, amount) = match leg_enc.asset_id() {
        None => {
            // `decrypt_asset_id` unwraps each entry's `r4` when the asset ID is hidden.
            if leg_enc.eph_pk_enc_keys.iter().any(|key| key.r4.is_none()) {
                return Err(WasmError::decode_failed(
                    "Failed to decode encrypted leg: the asset ID is hidden but an encryption \
                     key entry has no asset ID key",
                ));
            }
            let find_asset_id = |bound: AssetId| {
                (0..entries).find_map(|index| {
                    leg_enc
                        .decrypt_asset_id(&sk_inv, false, index, enc_gen, bound)
                        .ok()
                        .map(|asset_id| (index, asset_id))
                })
            };
            let asset_bound = max_asset_id.unwrap_or(MAX_ASSET_ID);
            let Some((index, asset_id)) = find_asset_id(asset_bound) else {
                if asset_bound < MAX_ASSET_ID && find_asset_id(MAX_ASSET_ID).is_some() {
                    return Err(asset_mismatch(asset_bound));
                }
                return Ok(None);
            };
            let amount = decrypt_amount(index).ok_or_else(|| match max_amount {
                Some(max) => amount_mismatch(max),
                None => WasmError::decrypt_failed("Failed to decrypt the leg's amount"),
            })?;
            (index, asset_id, amount)
        }
        Some(asset_id) => {
            let found = (0..entries).find_map(|index| decrypt_amount(index).map(|a| (index, a)));
            let Some((index, amount)) = found else {
                return Ok(None);
            };
            if let Some(max) = max_asset_id.filter(|&max| asset_id > max) {
                return Err(asset_mismatch(max));
            }
            (index, asset_id, amount)
        }
    };

    let entry = leg_enc
        .eph_pk_enc_keys
        .get(index)
        .ok_or_else(|| WasmError::internal("The decrypting key entry is missing"))?;
    let party_key = |ciphertext: PallasA, eph_pk: PallasA| {
        let point = (ciphertext.into_group() - eph_pk * *sk_inv).into_affine();
        EncryptionPublicKey::from_affine(point)
            .map_err(|e| WasmError::internal(format!("Failed to decrypt a party's key: {}", e)))
    };
    let sender = party_key(leg_enc.ct_s(), entry.r1)?;
    let receiver = party_key(leg_enc.ct_r(), entry.r2)?;

    let mediator_index = match (affirmation_key, leg_enc.mediators.as_ref()) {
        (Some(affirmation_key), Some(mediators)) => {
            let affirmation_key = affirmation_key.get_affine().map_err(|e| {
                WasmError::internal(format!("Failed to decode affirmation key: {}", e))
            })?;
            mediators
                .iter()
                .position(|m| m.find_key_index(sk, &affirmation_key).is_ok())
        }
        _ => None,
    };
    let role_index = |index: usize| {
        u8::try_from(index).map_err(|_| WasmError::internal("The leg has over 255 key entries"))
    };
    let role = match mediator_index {
        Some(mediator) => LegRole::mediator(role_index(mediator)?),
        None => LegRole::auditor(role_index(index)?),
    };
    Ok(Some((
        Leg {
            sender,
            receiver,
            asset_id,
            amount,
        },
        role,
    )))
}

fn asset_mismatch(max_asset_id: AssetId) -> WasmError {
    WasmError::asset_mismatch(format!(
        "The leg's asset ID is over maxAssetId ({})",
        max_asset_id
    ))
}

fn amount_mismatch(max_amount: Balance) -> WasmError {
    WasmError::amount_mismatch(format!(
        "The leg's amount is over maxAmount ({})",
        max_amount
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::fixed_keys;
    use crate::ErrorCode;
    use polymesh_dart::{
        AccountKeys, AssetState, LegBuilder, LegConfig, LegRoleKind, PolymeshLimits,
    };

    /// Asset 7 with `mediator` as its mediator (whose encryption key is the asset's only key).
    fn asset(mediator: &AccountKeys) -> AssetState {
        let public = mediator.public_keys();
        AssetState::new::<()>(7, &[(public.acct, public.enc)], &[]).unwrap()
    }

    fn encrypt(asset: &AssetState, amount: Balance, reveal_asset_id: bool) -> LegEncrypted {
        let builder = LegBuilder {
            sender: fixed_keys("sender").public_keys(),
            receiver: fixed_keys("receiver").public_keys(),
            asset: asset.clone(),
            amount,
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

    fn decrypt(
        leg: &LegEncrypted,
        keys: &AccountKeys,
        affirmation: bool,
        max_asset_id: Option<AssetId>,
        max_amount: Option<Balance>,
    ) -> WasmResult<Option<(Leg, LegRole)>> {
        let affirmation_key = affirmation.then(|| keys.public_keys().acct);
        decrypt_as_mediator_or_auditor(
            leg,
            &keys.enc,
            affirmation_key.as_ref(),
            max_asset_id,
            max_amount,
        )
    }

    fn code(result: WasmResult<Option<(Leg, LegRole)>>) -> ErrorCode {
        result.unwrap_err().code
    }

    /// Where DART's `try_decrypt_with_key` decrypts, the result is the same, for a hidden and a
    /// revealed asset ID, as the mediator and as the auditor.
    #[test]
    fn agrees_with_dart_when_dart_decrypts() {
        let mediator = fixed_keys("mediator");
        let asset = asset(&mediator);
        for reveal in [false, true] {
            let leg = encrypt(&asset, 100, reveal);
            for affirmation in [false, true] {
                let affirmation_key = affirmation.then(|| mediator.public_keys().acct);
                for (max_asset_id, max_amount) in [(None, None), (Some(7), Some(100))] {
                    let ours = decrypt(&leg, &mediator, affirmation, max_asset_id, max_amount)
                        .unwrap()
                        .unwrap();
                    let dart = leg
                        .try_decrypt_with_key(
                            &mediator.enc,
                            None,
                            affirmation_key.as_ref(),
                            max_asset_id,
                            max_amount,
                        )
                        .unwrap();
                    assert_eq!(ours, dart);
                }
            }
            let (leg, role) = decrypt(&leg, &mediator, true, None, None).unwrap().unwrap();
            assert_eq!((leg.asset_id, leg.amount), (7, 100));
            assert_eq!(leg.sender, fixed_keys("sender").public_keys().enc);
            assert_eq!(leg.receiver, fixed_keys("receiver").public_keys().enc);
            // A revealed-asset leg carries no mediator entries, so the role is Auditor there.
            let expected = if reveal {
                LegRoleKind::Auditor
            } else {
                LegRoleKind::Mediator
            };
            assert_eq!((role.kind, role.index), (expected, Some(0)));
        }
    }

    /// `PolymeshLimits` with room for three asset encryption keys. The chain allows two in all
    /// (`MAX_ASSET_ENC_KEYS`), so two mediators and an auditor need wider limits.
    #[derive(
        Clone,
        Copy,
        Debug,
        PartialEq,
        Eq,
        codec::Encode,
        codec::Decode,
        codec::DecodeWithMemTracking,
        scale_info::TypeInfo,
    )]
    struct WideLimits;

    type Polymesh = PolymeshLimits;
    impl polymesh_dart::DartLimits for WideLimits {
        type MaxKeysPerRegProof = <Polymesh as polymesh_dart::DartLimits>::MaxKeysPerRegProof;
        type MaxKeyDistributionRecipients =
            <Polymesh as polymesh_dart::DartLimits>::MaxKeyDistributionRecipients;
        type MaxBatchedProofs = <Polymesh as polymesh_dart::DartLimits>::MaxBatchedProofs;
        type MaxFeeAccountRegProofs =
            <Polymesh as polymesh_dart::DartLimits>::MaxFeeAccountRegProofs;
        type MaxFeeAccountTopupProofs =
            <Polymesh as polymesh_dart::DartLimits>::MaxFeeAccountTopupProofs;
        type MaxAccountAssetRegProofs =
            <Polymesh as polymesh_dart::DartLimits>::MaxAccountAssetRegProofs;
        type MaxSettlementLegs = <Polymesh as polymesh_dart::DartLimits>::MaxSettlementLegs;
        type MaxSettlementMemoLength =
            <Polymesh as polymesh_dart::DartLimits>::MaxSettlementMemoLength;
        type MaxAssetAuditors = <Polymesh as polymesh_dart::DartLimits>::MaxAssetAuditors;
        type MaxAssetMediators = <Polymesh as polymesh_dart::DartLimits>::MaxAssetMediators;
        type MaxAssetEncryptionKeys = polymesh_dart::ConstSize<3>;
        type MaxPublicEncKeys = <Polymesh as polymesh_dart::DartLimits>::MaxPublicEncKeys;
        type MaxInnerProofSize = <Polymesh as polymesh_dart::DartLimits>::MaxInnerProofSize;
    }

    /// A leg of asset 7 with `mediators` and `auditors`, encrypted under the limits `T`.
    fn encrypt_with<T: polymesh_dart::DartLimits>(
        mediators: &[&AccountKeys],
        auditors: &[&AccountKeys],
        reveal_asset_id: bool,
    ) -> LegEncrypted {
        let mediators: Vec<_> = mediators
            .iter()
            .map(|m| (m.public_keys().acct, m.public_keys().enc))
            .collect();
        let auditors: Vec<_> = auditors.iter().map(|a| a.public_keys().enc).collect();
        let builder = LegBuilder {
            sender: fixed_keys("sender").public_keys(),
            receiver: fixed_keys("receiver").public_keys(),
            asset: AssetState::new::<T>(7, &mediators, &auditors).unwrap(),
            amount: 100,
            config: LegConfig {
                reveal_asset_id,
                ..LegConfig::default()
            },
            public_enc_keys: vec![],
        };
        builder
            .encrypt::<_, T>(&mut rand::rngs::OsRng)
            .unwrap()
            .leg_enc()
            .unwrap()
    }

    /// With several key entries, each key's result is DART's, with and without its affirmation
    /// key and with and without bounds: two mediators, a mediator and an auditor (the two
    /// shapes the chain allows), and two mediators and an auditor. This pins against DART the
    /// auditor's entry index, the first decrypting entry, and each mediator's position.
    #[test]
    fn agrees_with_dart_for_several_key_entries() {
        let [m1, m2, auditor] = ["mediator 1", "mediator 2", "auditor"].map(fixed_keys);
        let shapes: [(&[&AccountKeys], &[&AccountKeys], bool); 3] = [
            (&[&m1, &m2], &[], false),
            (&[&m1], &[&auditor], false),
            (&[&m1, &m2], &[&auditor], true),
        ];
        for (mediators, auditors, wide) in shapes {
            for reveal in [false, true] {
                let leg = if wide {
                    encrypt_with::<WideLimits>(mediators, auditors, reveal)
                } else {
                    encrypt_with::<PolymeshLimits>(mediators, auditors, reveal)
                };
                let mut mediator_indices = Vec::new();
                let parties = mediators.iter().map(|m| (*m, true));
                for (keys, is_mediator) in parties.chain(auditors.iter().map(|a| (*a, false))) {
                    for affirmation in [false, true] {
                        let affirmation_key = affirmation.then(|| keys.public_keys().acct);
                        // On a revealed-asset leg an unbounded amount search on another
                        // key's entry is a full 48-bit search, so only bounded cases run there.
                        let bounds: &[_] = if reveal {
                            &[(Some(7), Some(100))]
                        } else {
                            &[(None, None), (Some(7), Some(100))]
                        };
                        for &(max_asset_id, max_amount) in bounds {
                            let ours = decrypt(&leg, keys, affirmation, max_asset_id, max_amount)
                                .unwrap()
                                .unwrap();
                            let dart = leg
                                .try_decrypt_with_key(
                                    &keys.enc,
                                    None,
                                    affirmation_key.as_ref(),
                                    max_asset_id,
                                    max_amount,
                                )
                                .unwrap();
                            assert_eq!(ours, dart);
                            let (decrypted, role) = ours;
                            assert_eq!((decrypted.asset_id, decrypted.amount), (7, 100));
                            // A revealed-asset leg carries no mediator entries.
                            if affirmation && is_mediator && !reveal {
                                assert_eq!(role.kind, LegRoleKind::Mediator);
                                mediator_indices.push(role.index);
                            } else {
                                assert_eq!(role.kind, LegRoleKind::Auditor);
                            }
                        }
                    }
                }
                if !reveal {
                    mediator_indices.sort();
                    mediator_indices.dedup();
                    let expected: Vec<_> = (0..mediators.len()).map(|i| Some(i as u8)).collect();
                    assert_eq!(mediator_indices, expected);
                }
                assert_eq!(
                    decrypt(&leg, &fixed_keys("stranger"), true, None, None).unwrap(),
                    None
                );
            }
        }
    }

    #[test]
    fn bounds_are_errors_for_a_party_and_none_for_others() {
        let mediator = fixed_keys("mediator");
        let stranger = fixed_keys("stranger");
        let leg = encrypt(&asset(&mediator), 100, false);
        let cases = [
            (None, Some(99), ErrorCode::AmountMismatch),
            (None, Some(0), ErrorCode::AmountMismatch),
            (Some(6), None, ErrorCode::AssetMismatch),
            (Some(0), Some(1000), ErrorCode::AssetMismatch),
        ];
        for (max_asset_id, max_amount, expected) in cases {
            for affirmation in [false, true] {
                assert_eq!(
                    code(decrypt(
                        &leg,
                        &mediator,
                        affirmation,
                        max_asset_id,
                        max_amount
                    )),
                    expected
                );
            }
            assert_eq!(
                decrypt(&leg, &stranger, false, max_asset_id, max_amount).unwrap(),
                None
            );
        }
        let err = decrypt(&leg, &mediator, false, None, Some(99)).unwrap_err();
        assert_eq!(err.message, "The leg's amount is over maxAmount (99)");
        let err = decrypt(&leg, &mediator, false, Some(6), None).unwrap_err();
        assert_eq!(err.message, "The leg's asset ID is over maxAssetId (6)");
        // Bounds equal to the leg's values, and a bound over `MAX_BALANCE`, decrypt.
        for max_amount in [Some(100), Some(u64::MAX)] {
            let (leg, _) = decrypt(&leg, &mediator, false, Some(7), max_amount)
                .unwrap()
                .unwrap();
            assert_eq!(leg.amount, 100);
        }
        assert_eq!(decrypt(&leg, &stranger, true, None, None).unwrap(), None);
    }

    /// With a revealed asset ID only the amount identifies the key entry, so an amount over the
    /// bound is `None`; an asset ID over the bound is `AssetMismatch`.
    #[test]
    fn revealed_asset_id_bounds() {
        let mediator = fixed_keys("mediator");
        let leg = encrypt(&asset(&mediator), 100, true);
        assert_eq!(
            decrypt(&leg, &mediator, false, None, Some(99)).unwrap(),
            None
        );
        assert_eq!(
            code(decrypt(&leg, &mediator, false, Some(6), None)),
            ErrorCode::AssetMismatch
        );
        assert_eq!(
            decrypt(&leg, &fixed_keys("stranger"), false, Some(6), None).unwrap(),
            None
        );
    }

    #[test]
    fn malformed_legs_are_decode_failed() {
        let mediator = fixed_keys("mediator");
        // Not a `LegEncryption`.
        let bytes = codec::Encode::encode(&vec![0xffu8; 40]);
        let garbage: LegEncrypted = codec::Decode::decode(&mut &bytes[..]).unwrap();
        assert_eq!(
            code(decrypt(&garbage, &mediator, false, None, None)),
            ErrorCode::DecodeFailed
        );
        // A hidden asset ID with an entry missing its asset ID key, which DART would unwrap.
        let leg = encrypt(&asset(&mediator), 100, false);
        let mut leg_enc = leg.decode().unwrap();
        for entry in &mut leg_enc.eph_pk_enc_keys {
            entry.r4 = None;
        }
        let broken = LegEncrypted::new(leg_enc).unwrap();
        let err = decrypt(&broken, &mediator, false, None, None).unwrap_err();
        assert_eq!(err.code, ErrorCode::DecodeFailed, "{}", err);
    }
}
