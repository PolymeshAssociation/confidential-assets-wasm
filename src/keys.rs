use crate::{WasmError, WasmResult};
use bip39::{Language, Mnemonic};
use codec::{Decode, Encode};
use polymesh_dart::key_distribution_proof::KeyDistributionProof as NativeKeyDistributionProof;
use polymesh_dart::{
    curve_tree::get_account_curve_tree_parameters,
    AccountAssetRegistrationProof as NativeAccountAssetRegistrationProof,
    AccountKeys as NativeAccountKeys, AccountPublicKey as NativeAccountPublicKey,
    AccountPublicKeys as NativeAccountPublicKeys,
    AccountRegistrationProof as NativeAccountRegistrationProof, AssetKeys as NativeAssetKeys,
    EncryptionKeyPair as NativeEncryptionKeyPair,
    EncryptionKeyRegistrationProof as NativeEncryptionKeyRegistrationProof,
    EncryptionPublicKey as NativeEncryptionPublicKey, LegEncrypted as NativeLegEncrypted, LegRef,
    LegRole, LegRoleKind, MasterSeed as NativeMasterSeed,
    MediatorAffirmationProof as NativeMediatorAffirmationProof, MediatorId,
    MAX_KEY_DISTRIBUTION_RECIPIENTS,
};
use rand::RngCore as _;
use serde::Serialize;
use std::borrow::Cow;
use wasm_bindgen::prelude::*;

use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

use crate::account::{check_leg, check_revealed_asset_id};
use crate::convert::{
    name_field, optional, parse_account_public_key, parse_account_public_keys, parse_bool,
    parse_did, parse_encryption_public_key, parse_leg_check, parse_leg_ref, parse_list,
    parse_one_of, parse_proof_context, parse_u16, parse_u32, parse_u8, parse_uint,
};
use crate::core::codec::{decode_exact, decode_exact_with, hex_decode_with};
use crate::core::decrypt::{decrypt_as_mediator_or_auditor, decrypts_amount_as};
use crate::core::parse::{uint_error, ACCOUNT_RANGE, MNEMONIC_WORDS};
use crate::{
    AccountAssetRegistration, AccountAssetState, DidLike, LegCheck, MediatorAffirmationProof,
    SettlementLegEncrypted,
};

/// The DART account key derivation path. `{account}` stands for the account index.
pub const DART_KEY_PATH_TEMPLATE: &str = "m/44'/595'/{account}'/0/0";

/// The number of words `generateMnemonic` uses when none is given.
const DEFAULT_MNEMONIC_WORDS: u32 = 24;

/// Generates a new random BIP-39 mnemonic from the English wordlist.
///
/// # Arguments
/// * `words` - The number of words: 12, 15, 18, 21 or 24. Defaults to 24 when omitted
///   (`undefined` or `null`).
///
/// The words of the mnemonic are separated by single spaces.
///
/// # Errors
/// * Throws an `InvalidInput` error if `words` isn't the number 12, 15, 18, 21 or 24
///   (`Invalid words: expected 12, 15, 18, 21 or 24, not …`). Nothing is coerced: `false`,
///   `"12"` and `12.5` are rejected.
/// * Throws `Internal` if the system random number generator is unavailable.
///
/// # Example
/// ```javascript
/// const mnemonic = generateMnemonic();
/// const masterSeed = MasterSeed.fromMnemonic(mnemonic);
/// ```
#[wasm_bindgen(js_name = generateMnemonic)]
pub fn generate_mnemonic(
    #[wasm_bindgen(unchecked_optional_param_type = "number | null")] words: Option<JsValue>,
) -> Result<String, JsValue> {
    let words = optional(words, |v| parse_one_of(v, "words", &MNEMONIC_WORDS))?
        .unwrap_or(DEFAULT_MNEMONIC_WORDS);
    // Each 3 words carry 4 bytes of entropy (plus checksum bits).
    let len = words as usize / 3 * 4;
    let mut entropy = Zeroizing::new([0u8; 32]);
    // At most 24 / 3 * 4 = 32 bytes.
    let entropy = entropy
        .get_mut(..len)
        .ok_or_else(|| WasmError::internal("Mnemonic entropy length out of range"))?;
    rand::rngs::OsRng
        .try_fill_bytes(entropy)
        .map_err(|e| WasmError::internal(format!("Failed to generate randomness: {}", e)))?;
    let mnemonic = Mnemonic::from_entropy_in(Language::English, entropy)
        .map_err(|e| WasmError::internal(format!("Failed to generate mnemonic: {}", e)))?;
    Ok(mnemonic.to_string())
}

/// NFKD-normalises `s` into a buffer that is zeroized on drop.
fn nfkd(s: &str) -> Zeroizing<String> {
    let mut cow = Cow::Borrowed(s);
    Mnemonic::normalize_utf8_cow(&mut cow);
    Zeroizing::new(cow.into_owned())
}

/// `DecodeFailed` unless `key` is a point on the curve other than the identity: its bytes
/// decode as a compressed point, but not every 32 bytes are one. `label` names the key in the
/// message.
///
/// The identity (the point at infinity, all-zero bytes in this encoding) is a point, but no key:
/// an identity account key has the secret 0, so anyone can prove for it, and ElGamal encryption
/// to an identity encryption key reveals the plaintext.
pub(crate) fn check_account_public_key(
    key: &NativeAccountPublicKey,
    label: &str,
) -> WasmResult<()> {
    check_point(key.get_affine(), label)
}

/// `DecodeFailed` unless `key` is a point on the curve other than the identity, as
/// [`check_account_public_key`].
pub(crate) fn check_encryption_public_key(
    key: &NativeEncryptionPublicKey,
    label: &str,
) -> WasmResult<()> {
    check_point(key.get_affine(), label)
}

/// `DecodeFailed` unless both keys of `keys` are points on the curve other than the identity, as
/// [`check_account_public_key`]: the encryption key first.
pub(crate) fn check_account_public_keys(keys: &NativeAccountPublicKeys) -> WasmResult<()> {
    check_encryption_public_key(&keys.enc, "encryption public key")?;
    check_account_public_key(&keys.acct, "account public key")
}

/// Checks every key of `keys` as the key classes do: each auditor or mediator encryption key
/// (`enc_keys`) and each mediator account key (`mediators`) must be a point on the curve other
/// than the identity. An identity encryption key would reveal the leg's amount to anyone.
/// Otherwise `DecodeFailed` `Failed to decode {label}: {field}: …`.
pub(crate) fn check_asset_keys(keys: &NativeAssetKeys, label: &str) -> WasmResult<()> {
    for key in &keys.enc_keys {
        check_encryption_public_key(key, &format!("{}: enc_keys", label))?;
    }
    for key in &keys.mediators {
        check_account_public_key(key, &format!("{}: mediators", label))?;
    }
    Ok(())
}

fn check_point<P: ark_ec::AffineRepr, E>(point: Result<P, E>, label: &str) -> WasmResult<()> {
    let point = point.map_err(|_| {
        WasmError::decode_failed(format!(
            "Failed to decode {}: not a valid Pallas point",
            label
        ))
    })?;
    if point.is_zero() {
        return Err(WasmError::decode_failed(format!(
            "Failed to decode {}: the identity point is not a valid key",
            label
        )));
    }
    Ok(())
}

/// `fromBytes` of `AccountPublicKey`: exactly one key, on the curve.
fn decode_account_public_key(bytes: &[u8]) -> WasmResult<NativeAccountPublicKey> {
    let key = decode_exact(bytes, "account public key")?;
    check_account_public_key(&key, "account public key")?;
    Ok(key)
}

/// `fromBytes` of `EncryptionPublicKey`: exactly one key, on the curve.
fn decode_encryption_public_key(bytes: &[u8]) -> WasmResult<NativeEncryptionPublicKey> {
    let key = decode_exact(bytes, "encryption public key")?;
    check_encryption_public_key(&key, "encryption public key")?;
    Ok(key)
}

/// `fromBytes` of `AccountPublicKeys`: exactly the two keys, both on the curve.
fn decode_account_public_keys(bytes: &[u8]) -> WasmResult<NativeAccountPublicKeys> {
    let keys = decode_exact(bytes, "public keys")?;
    check_account_public_keys(&keys)?;
    Ok(keys)
}

/// Whether an error of DART's `AccountKeys::check_consistency`, which checks an `AccountKeys`
/// against `docs/KEY_FILE_FORMAT.md` section 3.2, is a public key that isn't its secret key times
/// its generator. Any other failure (a zero secret key, a public key that isn't a valid point) is
/// key bytes that are well-formed but aren't keys.
pub(crate) fn is_key_mismatch(e: &polymesh_dart::Error) -> bool {
    matches!(
        e,
        polymesh_dart::Error::InconsistentKeyPair {
            reason: polymesh_dart::KeyPairInconsistency::Mismatch,
            ..
        }
    )
}

/// `0x` + the lowercase hex of `bytes`, without leaving an unzeroized intermediate copy.
fn secret_to_hex(bytes: &[u8]) -> String {
    let encoded = Zeroizing::new(hex::encode(bytes));
    let mut out = String::with_capacity(2 + encoded.len());
    out.push_str("0x");
    out.push_str(&encoded);
    out
}

/// The seed that all of a wallet's DART account keys are derived from.
///
/// Create it from a BIP-39 mnemonic with `MasterSeed.fromMnemonic`, then derive each account's
/// keys with `deriveAccountKeys(account)`. Call `clear()` when it's no longer needed.
///
/// # Example
/// ```javascript
/// const mnemonic = generateMnemonic();
/// const masterSeed = MasterSeed.fromMnemonic(mnemonic);
/// const keys = masterSeed.deriveAccountKeys(0);
/// masterSeed.clear();
/// ```
#[wasm_bindgen]
pub struct MasterSeed {
    pub(crate) inner: NativeMasterSeed,
}

#[wasm_bindgen]
impl MasterSeed {
    /// Creates a MasterSeed from a BIP-39 mnemonic (English wordlist).
    ///
    /// The mnemonic and passphrase are NFKD-normalised and the mnemonic's whitespace is ignored,
    /// per BIP-39. The 64-byte BIP-39 seed (PBKDF2-HMAC-SHA512, 2048 rounds) is the master seed.
    ///
    /// # Arguments
    /// * `mnemonic` - A 12, 15, 18, 21 or 24-word mnemonic.
    /// * `passphrase` - The optional BIP-39 passphrase. Defaults to the empty string.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if `mnemonic` or `passphrase` isn't a string (`passphrase` may also
    ///   be `null` or `undefined`), or `mnemonic` isn't a valid mnemonic: a word isn't in the
    ///   English wordlist, the word count is wrong, or the checksum doesn't match
    ///   (`Invalid mnemonic: ...`).
    ///
    /// # Example
    /// ```javascript
    /// const masterSeed = MasterSeed.fromMnemonic(mnemonic, "optional passphrase");
    /// ```
    #[wasm_bindgen(js_name = fromMnemonic)]
    pub fn from_mnemonic_js(
        #[wasm_bindgen(unchecked_param_type = "string")] mnemonic: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "string | null")] passphrase: Option<
            JsValue,
        >,
    ) -> Result<MasterSeed, JsValue> {
        // Never through wasm-bindgen's `String` glue (see `parse_string`).
        // Both are zeroized here, and their copies in `from_mnemonic`.
        let phrase = Zeroizing::new(crate::convert::parse_string(&mnemonic, "mnemonic")?);
        let passphrase = Zeroizing::new(crate::convert::parse_optional_string(
            passphrase,
            "passphrase",
        )?);
        Ok(Self::from_mnemonic(
            phrase.to_string(),
            (*passphrase).clone(),
        )?)
    }

    /// Creates a MasterSeed from raw seed bytes. For tests and advanced hosts; wallets should use
    /// `fromMnemonic`.
    ///
    /// # Arguments
    /// * `seed` - At least 32 bytes.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if `seed` isn't a `Uint8Array`, or is shorter than 32 bytes
    ///   (`Invalid master seed: ...`).
    #[wasm_bindgen(js_name = fromBytes)]
    pub fn from_bytes_js(
        #[wasm_bindgen(unchecked_param_type = "Uint8Array")] seed: JsValue,
    ) -> Result<MasterSeed, JsValue> {
        // Read from the typed array's contents, never through wasm-bindgen's `Vec<u8>` glue
        // (see `parse_uint8_array`).
        Ok(Self::from_bytes(crate::convert::parse_uint8_array(&seed)?)?)
    }

    fn from_seed_bytes(seed: &[u8]) -> WasmResult<MasterSeed> {
        let seed_hex = Zeroizing::new(secret_to_hex(seed));
        let inner = NativeMasterSeed::from_seed(&seed_hex)
            .map_err(|e| WasmError::invalid_input(format!("Invalid master seed: {}", e)))?;
        Ok(MasterSeed { inner })
    }

    /// The derivation path template, `m/44'/595'/{account}'/0/0`.
    #[wasm_bindgen(getter = DART_KEY_PATH_TEMPLATE)]
    pub fn dart_key_path_template() -> String {
        DART_KEY_PATH_TEMPLATE.to_string()
    }

    /// Derives the keys of an account, at path `m/44'/595'/{account}'/0/0`.
    ///
    /// # Arguments
    /// * `account` - The account index, an integer from 0 to 2^31 - 1.
    ///
    /// The same seed and account always give the same keys.
    ///
    /// # Errors
    /// * Throws an `InvalidInput` error if `account` isn't a number that is an integer from 0 to
    ///   2^31 - 1 (`Invalid account: expected an integer from 0 to 2^31 - 1, not …`). Nothing is
    ///   coerced: `null`, `false`, `[]`, `"0"` and `24.7` are rejected.
    ///
    /// # Example
    /// ```javascript
    /// const keys = masterSeed.deriveAccountKeys(0);
    /// ```
    #[wasm_bindgen(js_name = deriveAccountKeys)]
    pub fn derive_account_keys(
        &self,
        #[wasm_bindgen(unchecked_param_type = "number")] account: JsValue,
    ) -> Result<AccountKeys, JsValue> {
        Ok(self.derive_account_keys_at(parse_uint(&account, "account", ACCOUNT_RANGE)?)?)
    }

    /// Clears the seed from memory by zeroing it out.
    ///
    /// The `MasterSeed` instance can't be used after calling this method.
    #[wasm_bindgen(js_name = clear)]
    pub fn clear(mut self) {
        self.inner.zeroize();
    }
}

impl MasterSeed {
    /// A `MasterSeed` from a mnemonic and an optional passphrase, as `fromMnemonic`. For Rust
    /// callers.
    pub fn from_mnemonic(phrase: String, passphrase: Option<String>) -> WasmResult<MasterSeed> {
        let phrase = Zeroizing::new(phrase);
        let passphrase = Zeroizing::new(passphrase.unwrap_or_default());
        let mnemonic = Mnemonic::parse_in_normalized(Language::English, &nfkd(&phrase))
            .map_err(|e| WasmError::invalid_input(format!("Invalid mnemonic: {}", e)))?;
        let seed = Zeroizing::new(mnemonic.to_seed_normalized(&nfkd(&passphrase)));
        Self::from_seed_bytes(&seed[..])
    }

    /// A `MasterSeed` from raw seed bytes, as `fromBytes`. For Rust callers.
    pub fn from_bytes(seed: Vec<u8>) -> WasmResult<MasterSeed> {
        // Owned, so the copy of the seed in wasm memory is zeroized.
        Self::from_seed_bytes(&Zeroizing::new(seed))
    }

    /// The keys of account `account`, at path `m/44'/595'/{account}'/0/0`. For Rust callers;
    /// JavaScript calls `deriveAccountKeys`.
    pub fn derive_account_keys_at(&self, account: u32) -> WasmResult<AccountKeys> {
        if !ACCOUNT_RANGE.contains(&account) {
            return Err(uint_error("account", ACCOUNT_RANGE, &account.to_string()));
        }
        let path = DART_KEY_PATH_TEMPLATE.replace("{account}", &account.to_string());
        let inner = self
            .inner
            .derive_account_keys(&path)
            .map_err(|e| WasmError::internal(format!("Failed to derive account keys: {}", e)))?;
        Ok(AccountKeys { inner })
    }
}

/// Contains the secret keys for a confidential account.
///
/// This type holds both the account secret key (used for generating zero-knowledge proofs)
/// and the encryption secret key (used for decrypting settlement leg information). These keys
/// are essential for all confidential asset operations including registration, minting,
/// and settlements.
///
/// **Security Warning:** These keys should be kept secure and never shared. Loss of these
/// keys means permanent loss of access to the confidential account.
///
/// # Example
/// ```javascript
/// // Derive from a BIP-39 mnemonic
/// const keys = MasterSeed.fromMnemonic(mnemonic).deriveAccountKeys(0);
///
/// // Get public keys for sharing
/// const publicKeys = keys.publicKeys();
/// ```
#[wasm_bindgen]
#[derive(Clone, Encode, Decode, PartialEq, Eq, Zeroize, ZeroizeOnDrop)]
pub struct AccountKeys {
    pub(crate) inner: NativeAccountKeys,
}

/// Prints the public keys only; the secret keys are `<redacted>`.
impl std::fmt::Debug for AccountKeys {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AccountKeys")
            .field("acct_public", &self.inner.acct.public)
            .field("enc_public", &self.inner.enc.public)
            .field("secret", &format_args!("<redacted>"))
            .finish()
    }
}

impl AccountKeys {
    /// Restores account keys from the private key returned by `toSecretKeyHex()`, as
    /// `fromSecretKeyHex` does. For Rust callers.
    pub fn from_secret_key_hex(hex: String) -> WasmResult<AccountKeys> {
        let hex = Zeroizing::new(hex);
        // The error leaves out the decoder's message, which can quote the secret.
        let bytes = Zeroizing::new(hex_decode_with(&hex, |_| {
            "Invalid secret key hex".to_string()
        })?);
        let inner: NativeAccountKeys =
            decode_exact_with(&bytes, |cause| format!("Invalid secret key: {}", cause))?;
        // `inner` is zeroized on drop if this fails.
        inner.check_consistency().map_err(|e| {
            let message = format!("Invalid secret key: {}", e);
            if is_key_mismatch(&e) {
                WasmError::key_mismatch(message)
            } else {
                // Well-formed bytes that aren't valid keys, as in the key file reader.
                WasmError::decode_failed(message)
            }
        })?;
        Ok(AccountKeys { inner })
    }

    /// Builds a mediator affirmation (`accept`) or rejection of the leg `leg_ref`, encrypted as
    /// `leg_enc`, as JavaScript's `mediatorAffirmationProof` does once its arguments are parsed.
    ///
    /// A leg whose asset ID is revealed holds no mediator entries, so it is `NotMediator` before
    /// any decryption. Otherwise the leg is decrypted with the account's affirmation key, which
    /// finds its mediator entry and index, and keys that aren't one of its mediators are
    /// `NotMediator`. The leg is then checked as the account proofs do ([`check_leg`]). `ctx` is
    /// the proof context, from [`crate::core::proof_context::ProofContext`].
    pub(crate) fn mediator_affirmation(
        &self,
        leg_ref: &LegRef,
        leg_enc: &NativeLegEncrypted,
        accept: bool,
        check: LegCheck,
        ctx: &[u8],
    ) -> WasmResult<NativeMediatorAffirmationProof> {
        if leg_enc
            .is_asset_id_revealed()
            .map_err(crate::core::decrypt::leg_decrypt_error)?
        {
            return Err(WasmError::not_mediator(
                "The leg's asset ID is revealed, so the leg holds no mediator entries: affirm it \
                 with revealedAssetMediatorAffirmationProof",
            ));
        }
        let not_mediator =
            || WasmError::not_mediator("Only mediators can affirm or reject settlement legs");
        let (leg, leg_role) = decrypt_as_mediator_or_auditor(
            leg_enc,
            &self.inner.enc,
            Some(&self.inner.acct.public),
            None,
            None,
        )?
        .ok_or_else(not_mediator)?;
        let key_index = match leg_role {
            LegRole {
                kind: LegRoleKind::Mediator,
                index: Some(idx),
            } => idx,
            _ => return Err(not_mediator()),
        };
        check_leg(&leg, check)?;

        NativeMediatorAffirmationProof::new_with_context(
            &mut rand::rngs::OsRng,
            leg_ref,
            ctx,
            leg_enc,
            &self.inner,
            key_index,
            accept,
        )
        .map_err(|e| {
            WasmError::proof_failed(format!(
                "Failed to generate mediator affirmation proof: {}",
                e
            ))
        })
    }

    /// Builds a mediator affirmation (`accept`) or rejection of the leg `leg_ref`, encrypted as
    /// `leg_enc` with its asset ID revealed, as JavaScript's
    /// `revealedAssetMediatorAffirmationProof` does once its arguments are parsed.
    ///
    /// A leg whose asset ID is hidden is `InvalidInput`. `mediator_index` is the mediator's
    /// position in the leg's mediators, which the chain holds and the leg doesn't. The leg's public
    /// asset ID is checked against `check.asset_id`, then `check.amount`, if given, against the
    /// leg's amount under the account's encryption key ([`decrypts_amount_as`]). `ctx` is the
    /// proof context, from [`crate::core::proof_context::ProofContext`].
    pub(crate) fn revealed_asset_mediator_affirmation(
        &self,
        leg_ref: &LegRef,
        leg_enc: &NativeLegEncrypted,
        mediator_index: MediatorId,
        accept: bool,
        check: LegCheck,
        ctx: &[u8],
    ) -> WasmResult<NativeMediatorAffirmationProof> {
        let asset_id = leg_enc
            .asset_id()
            .map_err(crate::core::decrypt::leg_decrypt_error)?
            .ok_or_else(|| {
                WasmError::invalid_input(
                    "The leg's asset ID is hidden: affirm it with mediatorAffirmationProof",
                )
            })?;
        check_revealed_asset_id(asset_id, check)?;
        if let Some(amount) = check.amount {
            if !decrypts_amount_as(leg_enc, &self.inner.enc, amount)? {
                return Err(WasmError::amount_mismatch(
                    "The leg's amount, decrypted with these keys, isn't check.amount: the amount \
                     differs, or the keys aren't the asset's",
                ));
            }
        }
        NativeMediatorAffirmationProof::new_with_context(
            &mut rand::rngs::OsRng,
            leg_ref,
            ctx,
            leg_enc,
            &self.inner,
            mediator_index,
            accept,
        )
        .map_err(|e| {
            WasmError::proof_failed(format!(
                "Failed to generate mediator affirmation proof: {}",
                e
            ))
        })
    }
}

#[wasm_bindgen]
impl AccountKeys {
    /// Returns the private key: `0x` + the SCALE encoding of these `AccountKeys`.
    ///
    /// **Treat it like a seed.** Anyone holding it controls the account.
    ///
    /// # Example
    /// ```javascript
    /// const secret = keys.toSecretKeyHex();
    /// const sameKeys = AccountKeys.fromSecretKeyHex(secret);
    /// ```
    #[wasm_bindgen(js_name = toSecretKeyHex)]
    pub fn to_secret_key_hex(&self) -> String {
        secret_to_hex(&Zeroizing::new(self.inner.encode()))
    }

    /// Restores account keys from the private key returned by `toSecretKeyHex()`.
    ///
    /// # Arguments
    /// * `secretKeyHex` - The private key hex, with or without a `0x` prefix.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if `secretKeyHex` isn't a string or isn't hex (`Invalid secret key
    ///   hex`; the message never quotes the input).
    /// * Throws `DecodeFailed` if the bytes aren't one SCALE-encoded `AccountKeys`, or
    ///   `TrailingBytes` if data follows them.
    /// * Throws `DecodeFailed` if a public key isn't a valid point or a secret key is zero, and
    ///   `KeyMismatch` if a public key doesn't match its secret key.
    #[wasm_bindgen(js_name = fromSecretKeyHex)]
    pub fn from_secret_key_hex_js(
        #[wasm_bindgen(js_name = secretKeyHex, unchecked_param_type = "string")]
        secret_key_hex: JsValue,
    ) -> Result<AccountKeys, JsValue> {
        // Never through wasm-bindgen's `String` glue (see `parse_string`).
        Ok(Self::from_secret_key_hex(crate::convert::parse_string(
            &secret_key_hex,
            "secretKeyHex",
        )?)?)
    }

    /// Extracts the public keys from these account keys.
    ///
    /// Public keys can be safely shared and are used for account registration,
    /// receiving settlements, and encryption.
    ///
    /// # Example
    /// ```javascript
    /// const publicKeys = keys.publicKeys();
    /// console.log('Account key:', publicKeys.accountPublicKey().toHex());
    /// console.log('Encryption key:', publicKeys.encryptionPublicKey().toHex());
    /// ```
    #[wasm_bindgen(js_name = publicKeys)]
    pub fn public_keys(&self) -> AccountPublicKeys {
        let keys = self.inner.public_keys();
        AccountPublicKeys::from_native(keys)
    }

    /// Extracts the encryption key pair from these account keys.
    ///
    /// The encryption key pair is used to decrypt settlement leg information and
    /// encrypted transaction data.
    ///
    /// # Example
    /// ```javascript
    /// const encryptionKeys = keys.encryptionKeyPair();
    /// // Use for decrypting settlement legs
    /// const decrypted = settlementLegs.tryDecryptAsMediatorOrAuditor(encryptionKeys);
    /// ```
    #[wasm_bindgen(js_name = encryptionKeyPair)]
    pub fn encryption_key_pair(&self) -> EncryptionKeyPair {
        EncryptionKeyPair {
            inner: self.inner.enc.clone(),
        }
    }

    /// Generates a zero-knowledge proof for registering this account on-chain.
    ///
    /// This proof demonstrates that the account holder possesses the secret keys
    /// corresponding to the public keys being registered, without revealing the secret keys.
    ///
    /// # Arguments
    /// * `did` - The identity ID (DID) to link this account to. Accepts:
    ///   - Hex string with or without "0x" prefix (e.g., "0x1234...")
    ///   - 32-byte `Uint8Array`
    ///
    /// Submit the proof with the chain's `registerAccounts` extrinsic.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if the DID isn't 32 bytes as a `Uint8Array` or hex.
    /// * Throws `ProofFailed` if proof generation fails.
    ///
    /// # Example
    /// ```javascript
    /// const proof = keys.accountRegistrationProof(myDid);
    /// const result = await signer.registerAccount(proof);
    /// ```
    #[wasm_bindgen(js_name = accountRegistrationProof)]
    pub fn account_registration_proof(
        &self,
        did: DidLike,
    ) -> Result<AccountRegistrationProof, JsValue> {
        let mut rng = rand::rngs::OsRng;
        let did = parse_did(&did)?;
        let proof = NativeAccountRegistrationProof::<()>::new(
            &mut rng,
            std::slice::from_ref(&self.inner),
            &did.0[..],
        )
        .map_err(|e| {
            WasmError::proof_failed(format!("Failed to generate registration proof: {}", e))
        })?;

        Ok(AccountRegistrationProof { inner: proof })
    }

    /// Generates a proof registering this account's encryption key under `did`, for the chain's
    /// `registerEncryptionKeys` extrinsic. The chain rejects a key that is already registered,
    /// and `registerAccounts` registers each account's encryption key, so this only works for
    /// an account index that was never registered.
    ///
    /// # Arguments
    /// * `did` - The identity ID (DID) of the key's owner. Accepts a hex string or a 32-byte
    ///   `Uint8Array`.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if `did` isn't 32 bytes as a `Uint8Array` or hex.
    /// * Throws `ProofFailed` if proof generation fails.
    ///
    /// # Example
    /// ```javascript
    /// const proof = keys.encryptionKeyRegistrationProof(myDid);
    /// ```
    #[wasm_bindgen(js_name = encryptionKeyRegistrationProof)]
    pub fn encryption_key_registration_proof(
        &self,
        did: DidLike,
    ) -> Result<EncryptionKeyRegistrationProof, JsValue> {
        let did = parse_did(&did)?;
        let proof = NativeEncryptionKeyRegistrationProof::new(
            &mut rand::rngs::OsRng,
            std::slice::from_ref(&self.inner.enc),
            &did.0[..],
        )
        .map_err(|e| {
            WasmError::proof_failed(format!(
                "Failed to generate encryption key registration proof: {}",
                e
            ))
        })?;

        Ok(EncryptionKeyRegistrationProof { inner: proof })
    }

    /// Generates a zero-knowledge proof for registering this account for a specific asset.
    ///
    /// This proof allows the account to participate in confidential transactions for the
    /// specified asset. After registration, the account can mint, transfer, and receive
    /// the asset while maintaining confidentiality.
    ///
    /// # Arguments
    /// * `assetId` - The Asset ID, an integer `number` from 0 to 2^32 - 1.
    /// * `did` - The identity ID (DID) of the account holder. Accepts:
    ///   - Hex string with or without "0x" prefix (e.g., "0x1234...")
    ///   - 32-byte `Uint8Array`
    /// * `counter` - The nullifier counter, an integer from 0 to 65535. Defaults to 0 when
    ///   omitted. `deriveAccountAssetState(assetId, did, counter)` re-derives the same initial
    ///   state from the keys, so a host that registers with a counter other than 0 must keep it
    ///   to recover the state.
    /// * `trusteeKey` - The asset's trustee encryption key, an `EncryptionPublicKeyLike`. The
    ///   proof then escrows the account's `rho` and `randomness` to it. Omitted, `null` or
    ///   `undefined` means no escrow. Chains that don't store a trustee key for the asset refuse
    ///   an escrowed registration.
    ///
    /// The result holds the proof, for the chain's `registerAccountAssets` extrinsic, and
    /// the account's initial state.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if `assetId` isn't an integer `number` from 0 to 2^32 - 1, or the
    ///   DID isn't 32 bytes as a `Uint8Array` or hex.
    /// * Throws an `InvalidInput` error if `counter` isn't `undefined`, `null` or a number that is
    ///   an integer from 0 to 65535. Nothing is coerced.
    /// * Throws `InvalidInput` if `trusteeKey` isn't absent, `null`, `undefined` or an
    ///   `EncryptionPublicKeyLike`.
    /// * Throws `ProofFailed` if proof generation fails.
    ///
    /// # Example
    /// ```javascript
    /// const registration = keys.accountAssetRegistration(assetId, myDid);
    /// const proof = registration.proof();
    /// const result = await signer.registerAccountAsset(proof);
    ///
    /// // Track the account state
    /// const accountState = registration.accountAssetState();
    /// accountState.setLeafIndex(result.leafIndex());
    /// ```
    #[wasm_bindgen(js_name = accountAssetRegistration)]
    pub fn account_asset_registration(
        &self,
        #[wasm_bindgen(js_name = assetId, unchecked_param_type = "number")] asset_id: JsValue,
        did: DidLike,
        #[wasm_bindgen(unchecked_optional_param_type = "number | null")] counter: Option<JsValue>,
        #[wasm_bindgen(
            js_name = trusteeKey,
            unchecked_optional_param_type = "EncryptionPublicKeyLike | null"
        )]
        trustee_key: Option<JsValue>,
    ) -> Result<AccountAssetRegistration, JsValue> {
        let mut rng = rand::rngs::OsRng;
        let asset_id = parse_u32(&asset_id, "assetId")?;
        let did = parse_did(&did)?;
        let counter = optional(counter, |v| parse_u16(v, "counter"))?.unwrap_or(0);
        let trustee_key = optional(trustee_key, |v| {
            parse_encryption_public_key(v).map_err(|e| name_field("trusteeKey", e))
        })?;

        let params = get_account_curve_tree_parameters();

        let (proof, state) = NativeAccountAssetRegistrationProof::new(
            &mut rng,
            &self.inner,
            asset_id,
            counter,
            &did.0[..],
            params,
            trustee_key,
        )
        .map_err(|e| {
            WasmError::proof_failed(format!(
                "Failed to generate account asset registration proof: {}",
                e
            ))
        })?;

        let state = AccountAssetState::new(state);

        Ok(AccountAssetRegistration { proof, state })
    }

    /// Generates a mediator's affirmation, or rejection, of a settlement leg.
    ///
    /// # Arguments
    /// * `legRef` - The leg, `{ settlementRef, legId }`: a `LegRef` as a proof's `legRef()`
    ///   returns it. `settlementRef` is the 32-byte settlement reference, as a `Uint8Array` or a
    ///   hex string with an optional `0x`/`0X` prefix, and `legId` the leg's index in the
    ///   settlement, an integer from 0 to 255.
    /// * `legEnc` - The encrypted settlement leg.
    /// * `accept` - `true` to accept the leg, `false` to reject it. Only a boolean: `"true"`,
    ///   `1` or a Codec throws `InvalidInput`.
    /// * `check` - What the decrypted leg must hold, `{ assetId, amount? }`: `assetId`, an integer
    ///   from 0 to 2^32 - 1, must be the leg's asset, and `amount`, a `BalanceLike`, if given (not
    ///   `null` or `undefined`), the leg's amount.
    /// * `submitter` - The account that signs the bundle's `executeInstantSettlement` (see
    ///   `InstantSettlementProofBuilder`), an `AccountIdLike`: its 32-byte account ID or its SS58
    ///   address. Leave it out for an affirmation submitted on its own.
    ///
    /// Submit the proof with the chain's `mediatorAffirmation` extrinsic, or add an accepting one to an
    /// `InstantSettlementProofBuilder`.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if `legRef` or `check` isn't a plain object, if one of their fields
    ///   is invalid, if `accept` is not a boolean, or if `submitter` isn't an `AccountIdLike`. The
    ///   arguments are checked in order, before the leg is decrypted.
    /// * Throws `DecodeFailed` if the leg is malformed.
    /// * Throws `NotMediator` if the account is not one of the leg's mediators, whether it can't
    ///   decrypt the leg or decrypts it as an auditor, or if the leg's asset ID is revealed: such
    ///   a leg holds no mediator entries, and its mediators affirm with
    ///   `revealedAssetMediatorAffirmationProof`.
    /// * Throws `DecryptFailed` if the account is a mediator but the leg doesn't decrypt, which a
    ///   leg the chain accepted can't cause.
    /// * Throws `AssetMismatch` or `AmountMismatch` if the asset ID or amount does not match.
    /// * Throws `ProofFailed` if proof generation fails.
    ///
    /// # Example
    /// ```javascript
    /// const proof = mediatorKeys.mediatorAffirmationProof(
    ///   { settlementRef, legId: 0 },
    ///   encryptedLeg,
    ///   true, // accept
    ///   { assetId },
    /// );
    /// ```
    #[wasm_bindgen(js_name = mediatorAffirmationProof)]
    pub fn mediator_affirmation_proof(
        &self,
        #[wasm_bindgen(js_name = legRef, unchecked_param_type = "LegRefLike")] leg_ref: JsValue,
        #[wasm_bindgen(js_name = legEnc)] leg_enc: &SettlementLegEncrypted,
        #[wasm_bindgen(unchecked_param_type = "boolean")] accept: JsValue,
        #[wasm_bindgen(unchecked_param_type = "LegCheck")] check: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "AccountIdLike | RelayerContext | null")]
        submitter: Option<JsValue>,
    ) -> Result<MediatorAffirmationProof, JsValue> {
        let leg_ref = parse_leg_ref(&leg_ref)?;
        let accept = parse_bool(&accept, "accept")?;
        let check = parse_leg_check(&check)?;
        let ctx = parse_proof_context(submitter)?.bytes();
        let inner = self.mediator_affirmation(&leg_ref, &leg_enc.inner, accept, check, &ctx)?;
        Ok(MediatorAffirmationProof { inner })
    }

    /// Generates a mediator's affirmation, or rejection, of a settlement leg whose asset ID is
    /// revealed.
    ///
    /// Such a leg holds no mediator entries: the chain stores the asset's mediators for it when
    /// the settlement is created, and checks the proof against the account key at
    /// `mediatorIndex` among them. A leg whose asset ID is hidden is affirmed with
    /// `mediatorAffirmationProof`.
    ///
    /// # Arguments
    /// * `legRef` - The leg, `{ settlementRef, legId }`, as `mediatorAffirmationProof` takes it.
    /// * `legEnc` - The encrypted settlement leg.
    /// * `mediatorIndex` - The mediator's position in the leg's mediators, an integer from 0 to
    ///   255. For a settlement on chain it is the client build's `getLegMediatorIndex()`. For an
    ///   instant settlement, whose legs take the asset's mediators when it executes, it is
    ///   `AssetState.mediatorIndex()` of the asset's current state.
    /// * `accept` - `true` to accept the leg, `false` to reject it. Only a boolean.
    /// * `check` - What the leg must hold, `{ assetId, amount? }`, as `mediatorAffirmationProof`
    ///   takes it. `assetId` is checked against the leg's public asset ID. `amount`, if given,
    ///   is checked against the leg's amount under the account's encryption key, one of the
    ///   asset's, in the same time whatever the amount.
    /// * `submitter` - The account that signs the bundle's `executeInstantSettlement`, an
    ///   `AccountIdLike`. Leave it out for an affirmation submitted on its own.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if `legRef` isn't a `LegRefLike`, `mediatorIndex` isn't an integer
    ///   from 0 to 255, `accept` is not a boolean, `check` isn't a `LegCheck`, or `submitter`
    ///   isn't an `AccountIdLike`, checked in that order, before the leg is read. Also if the
    ///   leg's asset ID is hidden.
    /// * Throws `DecodeFailed` if the leg is malformed.
    /// * Throws `AssetMismatch` if the leg's asset ID is not `check.assetId`.
    /// * Throws `AmountMismatch` if `check.amount` is given and the account's encryption key
    ///   doesn't decrypt the leg's amount as `check.amount`: the amount differs, or the key isn't
    ///   one of the asset's.
    /// * Throws `ProofFailed` if proof generation fails.
    ///
    /// The account and its index are checked only by the chain: a proof from an account that
    /// isn't the leg's mediator at `mediatorIndex` fails verification there.
    ///
    /// # Example
    /// ```javascript
    /// const legRef = { settlementRef, legId: 0 };
    /// const mediatorIndex = await client.getLegMediatorIndex(
    ///   legRef, mediatorKeys.publicKeys().accountPublicKey());
    /// if (mediatorIndex !== undefined) {
    ///   const proof = mediatorKeys.revealedAssetMediatorAffirmationProof(
    ///     legRef, encryptedLeg, mediatorIndex, true, { assetId });
    ///   await mediator.mediatorAffirmation(proof);
    /// }
    /// ```
    #[wasm_bindgen(js_name = revealedAssetMediatorAffirmationProof)]
    pub fn revealed_asset_mediator_affirmation_proof(
        &self,
        #[wasm_bindgen(js_name = legRef, unchecked_param_type = "LegRefLike")] leg_ref: JsValue,
        #[wasm_bindgen(js_name = legEnc)] leg_enc: &SettlementLegEncrypted,
        #[wasm_bindgen(js_name = mediatorIndex, unchecked_param_type = "number")]
        mediator_index: JsValue,
        #[wasm_bindgen(unchecked_param_type = "boolean")] accept: JsValue,
        #[wasm_bindgen(unchecked_param_type = "LegCheck")] check: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "AccountIdLike | RelayerContext | null")]
        submitter: Option<JsValue>,
    ) -> Result<MediatorAffirmationProof, JsValue> {
        let leg_ref = parse_leg_ref(&leg_ref)?;
        let mediator_index = parse_u8(&mediator_index, "mediatorIndex")?;
        let accept = parse_bool(&accept, "accept")?;
        let check = parse_leg_check(&check)?;
        let ctx = parse_proof_context(submitter)?.bytes();
        let inner = self.revealed_asset_mediator_affirmation(
            &leg_ref,
            &leg_enc.inner,
            mediator_index,
            accept,
            check,
            &ctx,
        )?;
        Ok(MediatorAffirmationProof { inner })
    }

    /// Clears the secret keys from memory by zeroing them out.
    ///
    /// The `AccountKeys` instance can't be used after calling this method.
    #[wasm_bindgen(js_name = clear)]
    pub fn clear(mut self) {
        self.inner.zeroize();
    }
}

/// Contains the encryption secret key for decrypting confidential transaction data.
///
/// This type is used by mediators and auditors to decrypt settlement leg information.
/// It can also be extracted from `AccountKeys` for accounts to decrypt their own
/// transaction details.
///
/// # Example
/// ```javascript
/// // Extract from account keys
/// const encKeyPair = accountKeys.encryptionKeyPair();
///
/// // Decrypt settlement legs as mediator/auditor
/// const decryptedLegs = settlementLegs.tryDecryptAsMediatorOrAuditor(encKeyPair);
/// ```
#[wasm_bindgen]
#[derive(Clone, Encode, Decode, PartialEq, Eq, Zeroize, ZeroizeOnDrop)]
pub struct EncryptionKeyPair {
    pub(crate) inner: NativeEncryptionKeyPair,
}

/// Prints the public key only; the secret key is `<redacted>`.
impl std::fmt::Debug for EncryptionKeyPair {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EncryptionKeyPair")
            .field("public", &self.inner.public)
            .field("secret", &format_args!("<redacted>"))
            .finish()
    }
}

#[wasm_bindgen]
impl EncryptionKeyPair {
    /// Generates a proof distributing this key pair's secret key to `recipients`, for the
    /// chain's `distributeEncryptionKey` extrinsic. Each recipient decrypts its share with
    /// `KeyDistributionProof.decrypt`. The chain verifies the proof against the caller's DID
    /// and rejects a key that is already registered, so pass the DID the proof is submitted
    /// under and a key from an account index that was never registered (such as
    /// `deriveAccountKeys(i).encryptionKeyPair()` for an `i` never passed to
    /// `registerAccounts`).
    ///
    /// # Arguments
    /// * `recipients` - The recipients' encryption public keys, an array of at most 4
    ///   `EncryptionPublicKeyLike`s.
    /// * `did` - The DID the proof is submitted under, a `DidLike`. The chain binds the proof
    ///   to it.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if `recipients` isn't an array of encryption public keys, has
    ///   more than 4 entries, or `did` isn't 32 bytes.
    /// * Throws `ProofFailed` if proof generation fails.
    ///
    /// # Example
    /// ```javascript
    /// const proof = encKeyPair.distributeEncryptionKey([recipientKey], myDid);
    /// ```
    #[wasm_bindgen(js_name = distributeEncryptionKey)]
    pub fn distribute_encryption_key(
        &self,
        #[wasm_bindgen(unchecked_param_type = "EncryptionPublicKeyLike[]")] recipients: JsValue,
        did: DidLike,
    ) -> Result<KeyDistributionProof, JsValue> {
        let recipients = parse_list(
            &recipients,
            "recipients",
            "encryption public keys",
            parse_encryption_public_key,
        )?;
        if recipients.len() > MAX_KEY_DISTRIBUTION_RECIPIENTS as usize {
            return Err(WasmError::invalid_input(format!(
                "recipients: expected at most {} encryption public keys, not {}",
                MAX_KEY_DISTRIBUTION_RECIPIENTS,
                recipients.len()
            ))
            .into());
        }
        let did = parse_did(&did)?;
        let proof = NativeKeyDistributionProof::new(
            &mut rand::rngs::OsRng,
            &self.inner,
            recipients,
            &did.0[..],
            get_account_curve_tree_parameters(),
        )
        .map_err(|e| {
            WasmError::proof_failed(format!("Failed to generate key distribution proof: {}", e))
        })?;

        Ok(KeyDistributionProof { inner: proof })
    }

    /// Clears the encryption secret key from memory by zeroing it out.
    ///
    /// The `EncryptionKeyPair` instance can't be used after calling this method.
    #[wasm_bindgen(js_name = clear)]
    pub fn clear(mut self) {
        self.inner.zeroize();
    }
}

/// A zero-knowledge proof for registering a confidential account on-chain.
///
/// This proof demonstrates ownership of the account keys without revealing the secret keys.
/// It must be submitted with the chain's `registerAccounts` extrinsic to create the account
/// on-chain.
///
/// # Example
/// ```javascript
/// const proof = accountKeys.accountRegistrationProof(myDid);
/// const blockHash = await signer.registerAccount(proof);
/// console.log('Account registered in block:', blockHash);
/// ```
#[wasm_bindgen]
pub struct AccountRegistrationProof {
    pub(crate) inner: NativeAccountRegistrationProof<()>,
}

wasm_codec!(AccountRegistrationProof, inner: NativeAccountRegistrationProof<()>, "registration proof");

/// A zero-knowledge proof registering encryption keys under an identity, for the chain's
/// `registerEncryptionKeys` extrinsic.
///
/// This proof demonstrates ownership of the encryption keys without revealing the secret keys.
#[wasm_bindgen]
pub struct EncryptionKeyRegistrationProof {
    pub(crate) inner: NativeEncryptionKeyRegistrationProof,
}

wasm_codec!(EncryptionKeyRegistrationProof, inner: NativeEncryptionKeyRegistrationProof, "encryption key registration proof");

#[wasm_bindgen]
impl EncryptionKeyRegistrationProof {
    /// The encryption keys the proof registers, in order.
    #[wasm_bindgen(js_name = keys)]
    pub fn keys(&self) -> Vec<EncryptionPublicKey> {
        self.inner
            .keys
            .iter()
            .map(|key| EncryptionPublicKey::from_native(*key))
            .collect()
    }
}

/// A zero-knowledge proof distributing an encryption secret key to its recipients, for the
/// chain's `distributeEncryptionKey` extrinsic.
///
/// Each recipient decrypts its share with its own encryption secret key.
#[wasm_bindgen]
pub struct KeyDistributionProof {
    pub(crate) inner: NativeKeyDistributionProof,
}

wasm_codec!(KeyDistributionProof, inner: NativeKeyDistributionProof, "key distribution proof");

#[wasm_bindgen]
impl KeyDistributionProof {
    /// The public key of the distributed secret key.
    #[wasm_bindgen(js_name = publicKey)]
    pub fn public_key(&self) -> EncryptionPublicKey {
        EncryptionPublicKey::from_native(self.inner.public_key)
    }

    /// The recipients the secret key is distributed to, in the proof's order.
    #[wasm_bindgen(js_name = recipients)]
    pub fn recipients(&self) -> Vec<EncryptionPublicKey> {
        self.inner
            .recipient_pks
            .iter()
            .map(|key| EncryptionPublicKey::from_native(*key))
            .collect()
    }

    /// Decrypts the distributed secret key with `keys`, a recipient's encryption key pair.
    /// Returns the distributed key pair, whose public key is `publicKey()`.
    ///
    /// # Arguments
    /// * `keys` - An `EncryptionKeyPair` whose public key is one of `recipients()`.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if `keys`' public key is not among `recipients()`.
    /// * Throws `DecryptFailed` if the decrypted secret does not match `publicKey()`.
    ///
    /// # Example
    /// ```javascript
    /// const shared = proof.decrypt(recipientKeys);
    /// ```
    #[wasm_bindgen(js_name = decrypt)]
    pub fn decrypt(&self, keys: &EncryptionKeyPair) -> Result<EncryptionKeyPair, JsValue> {
        let inner = self
            .inner
            .decrypt_for_recipient(&keys.inner)
            .map_err(|e| match e {
                polymesh_dart::Error::NotAParty => WasmError::invalid_input(
                    "keys: public key is not a recipient of this key distribution proof",
                ),
                e => WasmError::decrypt_failed(format!("Failed to decrypt distributed key: {}", e)),
            })?;
        Ok(EncryptionKeyPair { inner })
    }
}

/// Contains both the account public key and encryption public key for a confidential account.
///
/// This type combines the two public keys needed for confidential asset operations:
/// - The account public key identifies the account in the account curve tree
/// - The encryption public key allows others to encrypt data for this account
///
/// These keys can be safely shared publicly and are required for others to send
/// confidential assets to this account.
///
/// # Example
/// ```javascript
/// const publicKeys = accountKeys.publicKeys();
///
/// // Access individual keys
/// const accountKey = publicKeys.accountPublicKey();
/// const encryptionKey = publicKeys.encryptionPublicKey();
///
/// // Use in settlement legs
/// const leg = new LegBuilder(senderKeys, publicKeys, assetState, amount);
/// ```
#[wasm_bindgen]
#[derive(Clone, Copy, Serialize)]
pub struct AccountPublicKeys {
    #[serde(rename = "encryptionPublicKey")]
    pub(crate) encryption: EncryptionPublicKey,
    #[serde(rename = "accountPublicKey")]
    pub(crate) account: AccountPublicKey,
}

impl AccountPublicKeys {
    /// Convert from native AccountPublicKeys
    pub fn from_native(native: NativeAccountPublicKeys) -> AccountPublicKeys {
        AccountPublicKeys {
            encryption: EncryptionPublicKey { inner: native.enc },
            account: AccountPublicKey { inner: native.acct },
        }
    }

    /// Convert to native AccountPublicKeys
    pub fn to_native(&self) -> NativeAccountPublicKeys {
        NativeAccountPublicKeys {
            enc: self.encryption.inner,
            acct: self.account.inner,
        }
    }
}

wasm_codec!(AccountPublicKeys, to_native() / from_native(): NativeAccountPublicKeys, decode = decode_account_public_keys);

#[wasm_bindgen]
impl AccountPublicKeys {
    /// Creates `AccountPublicKeys` from various input formats.
    ///
    /// # Arguments
    /// * `keys` - Can be any of:
    ///   - An `AccountPublicKeys` (it is not consumed)
    ///   - The 64-byte SCALE encoding (the encryption key, then the account key), as a
    ///     `Uint8Array`, an `ArrayBuffer`, or a hex string with an optional `0x`/`0X` prefix
    ///   - A Polkadot.js `Codec` whose `toU8a()` returns that encoding
    ///   - A plain object `{ accountPublicKey, encryptionPublicKey }`, each field in any form the
    ///     `AccountPublicKey` and `EncryptionPublicKey` constructors accept (the `toJs()` form)
    ///
    /// # Errors
    /// * `InvalidInput` if the input is none of these forms (a number, an array, another key
    ///   class, an object whose getter or `toU8a()` throws), or a hex string isn't hex.
    /// * In the object form, a field that doesn't parse, or is missing, throws what that key
    ///   throws on its own (same code), its message prefixed `Invalid accountPublicKey: ` or
    ///   `Invalid encryptionPublicKey: `.
    /// * `DecodeFailed` if the bytes don't decode as the two keys, or a key is not a point on the
    ///   curve or is the identity, and `TrailingBytes` if data follows them.
    ///
    /// # Example
    /// ```javascript
    /// // From Uint8Array
    /// const publicKeys = new AccountPublicKeys(uint8Array);
    ///
    /// // From JS object
    /// const publicKeys = new AccountPublicKeys({
    ///   accountPublicKey: "0x1234...",
    ///   encryptionPublicKey: "0x5678..."
    /// });
    ///
    /// // Use in settlement legs
    /// const leg = new LegBuilder(senderKeys, publicKeys, assetState, amount);
    /// ```
    #[wasm_bindgen(constructor)]
    pub fn new(
        #[wasm_bindgen(unchecked_param_type = "AccountPublicKeysLike")] keys: JsValue,
    ) -> Result<AccountPublicKeys, JsValue> {
        Ok(AccountPublicKeys::from_native(parse_account_public_keys(
            &keys,
        )?))
    }

    /// The account public key, which identifies the account and signs its affirmations.
    ///
    /// # Example
    /// ```javascript
    /// const accountKey = publicKeys.accountPublicKey();
    /// ```
    #[wasm_bindgen(js_name = accountPublicKey)]
    pub fn account_public_key(&self) -> AccountPublicKey {
        self.account
    }

    /// The encryption public key, which settlement legs are encrypted to for this account.
    ///
    /// # Example
    /// ```javascript
    /// const encryptionKey = publicKeys.encryptionPublicKey();
    /// ```
    #[wasm_bindgen(js_name = encryptionPublicKey)]
    pub fn encryption_public_key(&self) -> EncryptionPublicKey {
        self.encryption
    }

    /// The public keys as a JSON string, `{"encryptionPublicKey":"0x…","accountPublicKey":"0x…"}`,
    /// for debugging.
    ///
    /// # Errors
    /// * `Internal` if serialization fails, which indicates a bug.
    ///
    /// # Example
    /// ```javascript
    /// console.log('Public Keys:', publicKeys.toJson());
    /// ```
    #[wasm_bindgen(js_name = toJson)]
    pub fn to_json(&self) -> Result<String, JsValue> {
        serde_json::to_string(self)
            .map_err(|e| WasmError::internal(format!("Failed to serialize to JSON: {}", e)))
            .map_err(JsValue::from)
    }

    /// The public keys as a plain object of `0x` hex strings, the object form the constructor
    /// takes.
    ///
    /// # Errors
    /// * `Internal` if serialization fails, which indicates a bug.
    #[wasm_bindgen(js_name = toJs, unchecked_return_type = "{ accountPublicKey: string; encryptionPublicKey: string }")]
    pub fn to_js(&self) -> Result<JsValue, JsValue> {
        serde_wasm_bindgen::to_value(self)
            .map_err(|e| {
                WasmError::internal(format!(
                    "Failed to serialize AccountPublicKeys to JsValue: {}",
                    e
                ))
            })
            .map_err(JsValue::from)
    }
}

/// The public key component used for account identification in the account curve tree.
///
/// This key is derived from the account secret key and is used to create account
/// commitments and verify zero-knowledge proofs. It can be safely shared publicly.
///
/// # Example
/// ```javascript
/// // From AccountPublicKeys
/// const accountKey = publicKeys.accountPublicKey();
///
/// // From hex string or bytes
/// const accountKey = new AccountPublicKey("0x1234...");
/// const accountKey = new AccountPublicKey(uint8Array);
/// ```
#[wasm_bindgen]
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(transparent)]
pub struct AccountPublicKey {
    pub(crate) inner: NativeAccountPublicKey,
}

impl AccountPublicKey {
    /// Convert from native AccountPublicKey
    pub fn from_native(native: NativeAccountPublicKey) -> AccountPublicKey {
        AccountPublicKey { inner: native }
    }
}

wasm_codec!(AccountPublicKey, inner: NativeAccountPublicKey, decode = decode_account_public_key);

#[wasm_bindgen]
impl AccountPublicKey {
    /// Creates a new account public key from various input formats.
    ///
    /// # Arguments
    /// * `value` - Can be any of:
    ///   - An `AccountPublicKey` (it is not consumed)
    ///   - A hex string with an optional `0x`/`0X` prefix (e.g., "0x1234...")
    ///   - A 32-byte `Uint8Array` or `ArrayBuffer`
    ///   - A Polkadot.js `Codec` object whose `.toU8a()` returns a 32-byte `Uint8Array`
    ///
    /// # Errors
    /// * `InvalidInput` if the input is none of these forms: a number, an array, an
    ///   `EncryptionPublicKey` or `AccountPublicKeys`, an object whose getter or `toU8a()`
    ///   throws, or a string that isn't hex.
    /// * `DecodeFailed` if the bytes are not one key, not a point on the curve, or the identity,
    ///   and `TrailingBytes` if data follows the key.
    ///
    /// # Example
    /// ```javascript
    /// // From hex string
    /// const key1 = new AccountPublicKey("0x1234...");
    ///
    /// // From Uint8Array
    /// const key2 = new AccountPublicKey(new Uint8Array(32));
    ///
    /// // From Polkadot.js Codec
    /// const assetKeys = (await api.query.confidentialAssets.keys(assetId)).unwrap();
    /// const mediator = [...assetKeys.mediators][0]; // Mediator key from chain storage
    /// const key4 = new AccountPublicKey(mediator); // Automatically calls toU8a()
    /// ```
    #[wasm_bindgen(constructor)]
    pub fn new(
        #[wasm_bindgen(unchecked_param_type = "AccountPublicKeyLike")] value: JsValue,
    ) -> Result<AccountPublicKey, JsValue> {
        Ok(AccountPublicKey {
            inner: parse_account_public_key(&value)?,
        })
    }
}

/// The public key used for encrypting confidential transaction data.
///
/// This key allows others to encrypt settlement leg information and transaction
/// details that only the holder of the corresponding secret key can decrypt.
/// It's essential for maintaining confidentiality in settlements.
///
/// # Example
/// ```javascript
/// // From AccountPublicKeys
/// const encKey = publicKeys.encryptionPublicKey();
///
/// // From hex string or bytes
/// const encKey = new EncryptionPublicKey("0x1234...");
/// const encKey = new EncryptionPublicKey(uint8Array);
///
/// // Use in AssetState
/// const assetState = new AssetState(assetId, {
///     encKeys: [auditorEncKey.toHex(), mediatorEncKey.toHex()],
///     mediators: [mediatorAccountKey.toHex()],
/// });
/// ```
#[wasm_bindgen]
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(transparent)]
pub struct EncryptionPublicKey {
    pub(crate) inner: NativeEncryptionPublicKey,
}

impl EncryptionPublicKey {
    /// Convert from native EncryptionPublicKey
    pub fn from_native(native: NativeEncryptionPublicKey) -> EncryptionPublicKey {
        EncryptionPublicKey { inner: native }
    }
}

wasm_codec!(EncryptionPublicKey, inner: NativeEncryptionPublicKey, decode = decode_encryption_public_key);

#[wasm_bindgen]
impl EncryptionPublicKey {
    /// Creates a new encryption public key from various input formats.
    ///
    /// # Arguments
    /// * `value` - Can be any of:
    ///   - An `EncryptionPublicKey` (it is not consumed)
    ///   - A hex string with an optional `0x`/`0X` prefix (e.g., "0x1234...")
    ///   - A 32-byte `Uint8Array` or `ArrayBuffer`
    ///   - A Polkadot.js `Codec` object whose `.toU8a()` returns a 32-byte `Uint8Array`
    ///
    /// # Errors
    /// * `InvalidInput` if the input is none of these forms: a number, an array, an
    ///   `AccountPublicKey` or `AccountPublicKeys`, an object whose getter or `toU8a()` throws,
    ///   or a string that isn't hex.
    /// * `DecodeFailed` if the bytes are not one key, not a point on the curve, or the identity,
    ///   and `TrailingBytes` if data follows the key.
    ///
    /// # Example
    /// ```javascript
    /// // From hex string
    /// const key1 = new EncryptionPublicKey("0x1234...");
    ///
    /// // From Uint8Array
    /// const key2 = new EncryptionPublicKey(new Uint8Array(32));
    ///
    /// // From Polkadot.js Codec
    /// const assetKeys = (await api.query.confidentialAssets.keys(assetId)).unwrap();
    /// const encKey = [...assetKeys.encKeys][0]; // Auditor or mediator key from chain storage
    /// const key4 = new EncryptionPublicKey(encKey); // Automatically calls toU8a()
    /// ```
    #[wasm_bindgen(constructor)]
    pub fn new(
        #[wasm_bindgen(unchecked_param_type = "EncryptionPublicKeyLike")] value: JsValue,
    ) -> Result<EncryptionPublicKey, JsValue> {
        Ok(EncryptionPublicKey {
            inner: parse_encryption_public_key(&value)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::fixed_keys;

    /// The hex of the two secret scalars, at bytes 32..64 (`enc.secret`) and 96..128
    /// (`acct.secret`) of the SCALE-encoded keys.
    fn secret_scalars_hex(keys: &NativeAccountKeys) -> [String; 2] {
        let encoded = keys.encode();
        [
            hex::encode(encoded.get(32..64).expect("enc.secret")),
            hex::encode(encoded.get(96..128).expect("acct.secret")),
        ]
    }

    #[test]
    fn debug_redacts_keys() {
        let native = fixed_keys("issuer");
        let keys = AccountKeys {
            inner: native.clone(),
        };
        let debug = format!("{:?}", keys);
        for secret in secret_scalars_hex(&native) {
            assert!(!debug.contains(&secret), "secret hex in {debug}");
        }
        for secret in [
            format!("{:?}", native.enc.secret),
            format!("{:?}", native.acct.secret),
        ] {
            assert!(!debug.contains(&secret), "{secret} in {debug}");
        }
        assert!(debug.contains("<redacted>"), "{debug}");
        // The public keys may be shown.
        assert!(
            debug.contains(&format!("{:?}", native.acct.public)),
            "{debug}"
        );
        assert!(
            debug.contains(&format!("{:?}", native.enc.public)),
            "{debug}"
        );
    }

    #[test]
    fn debug_redacts_encryption_key_pair() {
        let native = fixed_keys("issuer");
        let pair = EncryptionKeyPair {
            inner: native.enc.clone(),
        };
        let debug = format!("{:?}", pair);
        let [enc_secret, _] = secret_scalars_hex(&native);
        assert!(!debug.contains(&enc_secret), "secret hex in {debug}");
        let secret = format!("{:?}", native.enc.secret);
        assert!(!debug.contains(&secret), "{secret} in {debug}");
        assert!(debug.contains("<redacted>"), "{debug}");
        assert!(
            debug.contains(&format!("{:?}", native.enc.public)),
            "{debug}"
        );
    }
}

#[cfg(test)]
mod vectors {
    //! `tests/vectors/derivation-v1.json`, natively: the `initialState` entries (the account asset
    //! state a registration creates) and the freeze of the key entries.
    //!
    //! The file is a frozen compatibility contract: its entries must never change. The generator is
    //! `generate_derivation_vectors` in `tests/wasm_keys_derivation.rs`.
    //!
    //! Native only: they run DART directly, and aren't binding tests (so the binding coverage
    //! check doesn't read the DART calls here as covering bindings of the same name).

    use super::*;
    use crate::core::codec::{hex_decode, hex_encode};
    use crate::test_support::TestLedger;
    use crate::IdentityId;
    use polymesh_dart::{AccountAssetState as NativeAccountAssetState, AssetId};
    use serde::Deserialize;
    use sha2::{Digest, Sha256};

    const VECTORS: &str = include_str!("../tests/vectors/derivation-v1.json");

    /// The number of key entries (those without a `kind`), which come first in the file.
    const KEY_ENTRIES: usize = 10;
    /// SHA-256 of the key entries alone: their pretty JSON in field order, plus a newline.
    const KEY_ENTRIES_SHA256: &str =
        "d56001769a4fc98e2d3ecc86154e1f554e2df264527dbc00781a97251ae0aa75";

    /// A key entry: mnemonic -> keys.
    #[derive(Serialize, Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct KeyEntry {
        mnemonic: String,
        passphrase: String,
        account: u32,
        path: String,
        seed: String,
        account_public_key: String,
        encryption_public_key: String,
        secret_key_hex: String,
    }

    /// An `initialState` entry: the account asset state that registering account `account` of
    /// `mnemonic` (empty passphrase) for `assetId` as identity `did` creates, with nullifier
    /// counter `counter`.
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct InitialStateEntry {
        kind: String,
        mnemonic: String,
        account: u32,
        did: String,
        asset_id: AssetId,
        counter: u16,
        /// `0x` + the SCALE encoding of the state's `AccountStateCommitment`.
        commitment: String,
        /// `0x` + the SCALE encoding of the state's `AccountStateNullifier`.
        nullifier: String,
    }

    fn entries() -> Vec<serde_json::Value> {
        serde_json::from_str(VECTORS).expect("derivation-v1.json parses")
    }

    fn initial_state_entries() -> Vec<InitialStateEntry> {
        entries()
            .into_iter()
            .filter(|e| e.get("kind").is_some())
            .map(|e| serde_json::from_value(e).expect("an initialState entry"))
            .collect()
    }

    fn did_bytes(did: &str) -> [u8; 32] {
        hex_decode(did)
            .expect("hex DID")
            .try_into()
            .expect("a 32-byte DID")
    }

    /// The keys of `account` of `mnemonic` with the empty passphrase, through `MasterSeed`.
    fn keys_of(mnemonic: &str, account: u32) -> NativeAccountKeys {
        MasterSeed::from_mnemonic(mnemonic.to_string(), Some(String::new()))
            .expect("valid mnemonic")
            .derive_account_keys_at(account)
            .expect("valid account")
            .inner
            .clone()
    }

    /// `(commitment, nullifier)` of `state`, as `0x` + the hex of their SCALE encodings.
    fn commitment_and_nullifier(state: &NativeAccountAssetState) -> (String, String) {
        let commitment = state.current_state.commitment().unwrap().encode();
        let nullifier = state.current_state.nullifier().unwrap().encode();
        assert_eq!((commitment.len(), nullifier.len()), (32, 32));
        (hex_encode(&commitment), hex_encode(&nullifier))
    }

    /// The key entries come first, and are pinned byte for byte by their SHA-256.
    #[test]
    fn key_entries_unchanged() {
        let all = entries();
        let keys: Vec<KeyEntry> = all
            .iter()
            .take_while(|e| e.get("kind").is_none())
            .map(|e| serde_json::from_value(e.clone()).expect("a key entry"))
            .collect();
        assert_eq!(keys.len(), KEY_ENTRIES);
        assert!(all[KEY_ENTRIES..].iter().all(|e| e.get("kind").is_some()));
        let text = serde_json::to_string_pretty(&keys).unwrap() + "\n";
        assert_eq!(
            hex::encode(Sha256::digest(text.as_bytes())),
            KEY_ENTRIES_SHA256
        );
        // And the file still starts with that text, up to the closing of the last key entry.
        assert!(VECTORS.starts_with(text.trim_end_matches("\n]\n")));
    }

    /// `initialState` vectors: the state from `MasterSeed` -> `derive_account_keys(path)` ->
    /// `init_asset_state(assetId, counter, did)`.
    #[test]
    fn initial_state_vectors_match() {
        let vectors = initial_state_entries();
        assert_eq!(vectors.len(), 5);
        let first = &entries()[0];
        for v in &vectors {
            let what = format!("asset {} counter {} did {}", v.asset_id, v.counter, v.did);
            assert_eq!(v.kind, "initialState");
            // The mnemonic and account of the first key entry.
            assert_eq!(first["mnemonic"], v.mnemonic.as_str());
            assert_eq!(first["account"], v.account);
            for hex in [&v.did, &v.commitment, &v.nullifier] {
                assert_eq!(hex, &hex_encode(&hex_decode(hex).unwrap()), "{}", what);
            }
            let keys = keys_of(&v.mnemonic, v.account);
            let (state, _) = keys
                .init_asset_state(v.asset_id, v.counter, &did_bytes(&v.did))
                .unwrap();
            assert_eq!(
                commitment_and_nullifier(&state),
                (v.commitment.clone(), v.nullifier.clone()),
                "{}",
                what
            );
        }
        // Every input matters: the asset, the counter and the identity each change the state.
        let mut commitments: Vec<_> = vectors.iter().map(|v| &v.commitment).collect();
        let mut nullifiers: Vec<_> = vectors.iter().map(|v| &v.nullifier).collect();
        commitments.sort();
        commitments.dedup();
        nullifiers.sort();
        nullifiers.dedup();
        assert_eq!((commitments.len(), nullifiers.len()), (5, 5));
    }

    /// A real registration creates the state of the counter-0 vectors. The identity goes to DART
    /// as `accountAssetRegistration` passes it: `&did.0[..]` of the parsed `IdentityId`, with
    /// counter 0.
    #[test]
    fn registration_matches_initial_state_vector() {
        let ledger = TestLedger::new();
        let mut checked = 0;
        for v in initial_state_entries().iter().filter(|v| v.counter == 0) {
            let did = IdentityId(did_bytes(&v.did));
            let keys = keys_of(&v.mnemonic, v.account);
            let (proof, state) = NativeAccountAssetRegistrationProof::new(
                &mut rand::rngs::OsRng,
                &keys,
                v.asset_id,
                0,
                &did.0[..],
                get_account_curve_tree_parameters(),
                None,
            )
            .unwrap();
            ledger
                .verify_registration(
                    &proof,
                    &did.0[..],
                    &polymesh_dart::AssetPkTLookup::default(),
                )
                .unwrap();
            assert_eq!(
                hex_encode(&proof.account_state_commitment.encode()),
                v.commitment
            );
            assert_eq!(
                commitment_and_nullifier(&state),
                (v.commitment.clone(), v.nullifier.clone())
            );
            checked += 1;
        }
        assert_eq!(checked, 3);
    }

    #[test]
    fn encryption_key_registration_and_distribution_verify() {
        let keys = crate::test_support::fixed_keys("issuer");
        let did = [7u8; 32];
        let proof = NativeEncryptionKeyRegistrationProof::<()>::new(
            &mut rand::rngs::OsRng,
            std::slice::from_ref(&keys.enc),
            &did,
        )
        .unwrap();
        proof.verify(&did).unwrap();
        assert!(proof.verify(&[9u8; 32]).is_err());

        let recipient = crate::test_support::fixed_keys("recipient");
        let params = get_account_curve_tree_parameters();
        let distribution = NativeKeyDistributionProof::<()>::new(
            &mut rand::rngs::OsRng,
            &keys.enc,
            vec![recipient.enc.public],
            &did,
            params,
        )
        .unwrap();
        distribution
            .verify(&did, params, &mut rand::rngs::OsRng)
            .unwrap();
        assert!(distribution
            .verify(&[9u8; 32], params, &mut rand::rngs::OsRng)
            .is_err());
        let shared = distribution.decrypt(0, &recipient.enc.secret).unwrap();
        assert_eq!(shared, keys.enc.secret.inner().0);
        let pair = distribution.decrypt_for_recipient(&recipient.enc).unwrap();
        assert_eq!(pair.public, keys.enc.public);
        assert_eq!(pair.secret.inner().0, keys.enc.secret.inner().0);
        assert!(distribution.decrypt_for_recipient(&keys.enc).is_err());
    }
}
