use crate::{ErrorCode, WasmError, WasmResult};
use bip39::{Language, Mnemonic};
use codec::{Decode, Encode};
use polymesh_dart::{
    curve_tree::get_account_curve_tree_parameters,
    AccountAssetRegistrationProof as NativeAccountAssetRegistrationProof,
    AccountKeys as NativeAccountKeys, AccountPublicKey as NativeAccountPublicKey,
    AccountPublicKeys as NativeAccountPublicKeys,
    AccountRegistrationProof as NativeAccountRegistrationProof,
    EncryptionKeyPair as NativeEncryptionKeyPair, EncryptionPublicKey as NativeEncryptionPublicKey,
    LegRef, LegRole, MasterSeed as NativeMasterSeed,
    MediatorAffirmationProof as NativeMediatorAffirmationProof,
};
use rand::RngCore as _;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use wasm_bindgen::prelude::*;

use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

use crate::account::prepare_leg;
use crate::convert::{
    describe, parse_account_public_key, parse_account_public_keys, parse_balance, parse_bool,
    parse_did, parse_encryption_public_key, parse_settlement_ref, parse_u32, parse_u8,
    submitter_context,
};
use crate::core::codec::{decode_exact, decode_exact_with, hex_decode};
use crate::core::parse::{account_index_from_f64, mnemonic_words_from_f64};
use crate::recovery::bindings::parse_counter;
use crate::{
    AccountAssetRegistration, AccountAssetState, BalanceLike, BytesLike, DidLike,
    MediatorAffirmationProof, SettlementLegEncrypted,
};

/// The DART account key derivation path. `{account}` stands for the account index.
pub const DART_KEY_PATH_TEMPLATE: &str = "m/44'/595'/{account}'/0/0";

/// The number of words `generateMnemonic` uses when none is given.
const DEFAULT_MNEMONIC_WORDS: u32 = 24;

/// Generates a new random BIP-39 mnemonic from the English wordlist.
///
/// # Arguments
/// * `words` - The number of words: 12, 15, 18, 21 or 24. Defaults to 24 when omitted
///   (`undefined`).
///
/// # Returns
/// The mnemonic, its words separated by single spaces.
///
/// # Errors
/// * Throws an error if `words` isn't the number 12, 15, 18, 21 or 24. Nothing is coerced:
///   `null`, `false`, `"12"` and `12.5` are rejected.
/// * Throws an error if the system random number generator is unavailable.
///
/// # Example
/// ```javascript
/// const mnemonic = generateMnemonic();
/// const masterSeed = MasterSeed.fromMnemonic(mnemonic);
/// ```
#[wasm_bindgen(js_name = generateMnemonic)]
pub fn generate_mnemonic(
    #[wasm_bindgen(unchecked_optional_param_type = "number")] words: JsValue,
) -> Result<String, JsValue> {
    let words = if words.is_undefined() {
        DEFAULT_MNEMONIC_WORDS
    } else {
        let n = words.as_f64().ok_or_else(|| {
            WasmError::invalid_input(format!(
                "Mnemonic word count must be 12, 15, 18, 21 or 24, not {}",
                describe(&words)
            ))
        })?;
        mnemonic_words_from_f64(n)?
    };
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

/// Why an `AccountKeys` isn't internally consistent (`docs/KEY_FILE_FORMAT.md` section 3.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KeyConsistencyError {
    /// A public key isn't a valid compressed Pallas point.
    InvalidPublicKey,
    /// A secret key is zero.
    ZeroSecretKey,
    /// A public key isn't its secret key times its generator.
    Mismatch,
}

impl KeyConsistencyError {
    pub(crate) fn message(self) -> &'static str {
        match self {
            Self::InvalidPublicKey => "a public key is not a valid Pallas point",
            Self::ZeroSecretKey => "a secret key is zero",
            Self::Mismatch => "the public keys don't match the secret keys",
        }
    }
}

/// The code for a public key hex string that didn't parse: `InvalidInput` if it isn't hex (an
/// optional `0x` or `0X`, then an even number of hex digits), `DecodeFailed` if it is hex but not
/// a key, such as the wrong length.
pub(crate) fn hex_key_error_code(s: &str) -> ErrorCode {
    if hex_decode(s).is_ok() {
        ErrorCode::DecodeFailed
    } else {
        ErrorCode::InvalidInput
    }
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

/// The error of a key type's `fromJs`: `DecodeFailed`, as v0.1's serde errors were, with the
/// parser's message.
fn from_js_error(class: &str, e: WasmError) -> WasmError {
    WasmError::decode_failed(format!(
        "Failed to deserialize {} from JsValue: {}",
        class, e.message
    ))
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
    let keys: NativeAccountPublicKeys = decode_exact(bytes, "public keys")?;
    check_encryption_public_key(&keys.enc, "encryption public key")?;
    check_account_public_key(&keys.acct, "account public key")?;
    Ok(keys)
}

/// Checks that `keys` is internally consistent (`docs/KEY_FILE_FORMAT.md` section 3.2): both
/// public keys are valid points, both secret keys are non-zero, `acct.public = acct.secret ·
/// sig_key_gen` and `enc.public = enc.secret · enc_key_gen`, with DART's generators.
pub(crate) fn check_key_consistency(keys: &NativeAccountKeys) -> Result<(), KeyConsistencyError> {
    use ark_ec::CurveGroup as _;
    use ark_serialize::CanonicalDeserialize as _;
    use polymesh_dart::{dart_gens, PallasScalar};

    let enc_public = keys
        .enc
        .public
        .get_affine()
        .map_err(|_| KeyConsistencyError::InvalidPublicKey)?;
    let acct_public = keys
        .acct
        .public
        .get_affine()
        .map_err(|_| KeyConsistencyError::InvalidPublicKey)?;

    // The secret scalars, read back from the SCALE encoding (section 3.1): `enc.secret` at
    // bytes 32..64 and `acct.secret` at 96..128.
    let encoded = Zeroizing::new(keys.encode());
    let scalar_at = |at: usize| {
        encoded
            .get(at..at + 32)
            .and_then(|bytes| PallasScalar::deserialize_compressed(bytes).ok())
            .map(Zeroizing::new)
            .ok_or(KeyConsistencyError::Mismatch)
    };
    let enc_secret = scalar_at(32)?;
    let acct_secret = scalar_at(96)?;
    if *enc_secret == PallasScalar::from(0u8) || *acct_secret == PallasScalar::from(0u8) {
        return Err(KeyConsistencyError::ZeroSecretKey);
    }

    let gens = dart_gens();
    // By reference, so no unzeroized copy of a scalar is made.
    #[allow(clippy::op_ref)] // The borrow is deliberate: see the comment above.
    let enc_ok = (gens.enc_key_gen() * &*enc_secret).into_affine() == enc_public;
    #[allow(clippy::op_ref)] // Deliberate borrow, as above.
    let acct_ok = (gens.sig_key_gen() * &*acct_secret).into_affine() == acct_public;
    if enc_ok && acct_ok {
        Ok(())
    } else {
        Err(KeyConsistencyError::Mismatch)
    }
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
    /// The phrase and passphrase are NFKD-normalised and the phrase's whitespace is ignored, per
    /// BIP-39. The 64-byte BIP-39 seed (PBKDF2-HMAC-SHA512, 2048 rounds) is the master seed.
    ///
    /// # Arguments
    /// * `phrase` - A 12, 15, 18, 21 or 24-word mnemonic.
    /// * `passphrase` - The optional BIP-39 passphrase. Defaults to the empty string.
    ///
    /// # Errors
    /// * Throws an error if a word isn't in the English wordlist, the word count is wrong, or
    ///   the checksum doesn't match.
    ///
    /// # Example
    /// ```javascript
    /// const masterSeed = MasterSeed.fromMnemonic(mnemonic, "optional passphrase");
    /// ```
    #[wasm_bindgen(js_name = fromMnemonic)]
    pub fn from_mnemonic_js(
        #[wasm_bindgen(unchecked_param_type = "string")] phrase: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "string | null")] passphrase: Option<
            JsValue,
        >,
    ) -> Result<MasterSeed, JsValue> {
        // Never through wasm-bindgen's `String` glue (see `parse_string`).
        // Both are zeroized here, and their copies in `from_mnemonic`.
        let phrase = Zeroizing::new(crate::convert::parse_string(&phrase, "mnemonic")?);
        let passphrase = Zeroizing::new(crate::convert::parse_optional_string(
            passphrase,
            "passphrase",
        )?);
        Self::from_mnemonic(phrase.to_string(), (*passphrase).clone())
    }

    /// Creates a MasterSeed from raw seed bytes. For tests and advanced hosts; wallets should use
    /// `fromMnemonic`.
    ///
    /// # Arguments
    /// * `seed` - At least 32 bytes.
    ///
    /// # Errors
    /// * Throws an error if the seed is shorter than 32 bytes.
    #[wasm_bindgen(js_name = fromBytes)]
    pub fn from_bytes_js(
        #[wasm_bindgen(unchecked_param_type = "Uint8Array")] seed: JsValue,
    ) -> Result<MasterSeed, JsValue> {
        // Read from the typed array's contents, never through wasm-bindgen's `Vec<u8>` glue
        // (see `parse_uint8_array`).
        Self::from_bytes(crate::convert::parse_uint8_array(&seed)?)
    }

    fn from_seed_bytes(seed: &[u8]) -> Result<MasterSeed, JsValue> {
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
    /// # Returns
    /// The account's `AccountKeys`. The same seed and account always give the same keys.
    ///
    /// # Errors
    /// * Throws an error if `account` isn't a number that is an integer from 0 to 2^31 - 1.
    ///   Nothing is coerced: `null`, `false`, `[]`, `"0"` and `24.7` are rejected.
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
        let n = account.as_f64().ok_or_else(|| {
            WasmError::invalid_input(format!(
                "Account index must be an integer from 0 to 2^31 - 1, not {}",
                describe(&account)
            ))
        })?;
        Ok(self.derive_account_keys_at(account_index_from_f64(n)?)?)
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
    pub fn from_mnemonic(
        phrase: String,
        passphrase: Option<String>,
    ) -> Result<MasterSeed, JsValue> {
        let phrase = Zeroizing::new(phrase);
        let passphrase = Zeroizing::new(passphrase.unwrap_or_default());
        let mnemonic = Mnemonic::parse_in_normalized(Language::English, &nfkd(&phrase))
            .map_err(|e| WasmError::invalid_input(format!("Invalid mnemonic: {}", e)))?;
        let seed = Zeroizing::new(mnemonic.to_seed_normalized(&nfkd(&passphrase)));
        Self::from_seed_bytes(&seed[..])
    }

    /// A `MasterSeed` from raw seed bytes, as `fromBytes`. For Rust callers.
    pub fn from_bytes(seed: Vec<u8>) -> Result<MasterSeed, JsValue> {
        // Owned, so the copy of the seed in wasm memory is zeroized.
        Self::from_seed_bytes(&Zeroizing::new(seed))
    }

    /// The keys of account `account`, at path `m/44'/595'/{account}'/0/0`. For Rust callers;
    /// JavaScript calls `deriveAccountKeys`.
    pub fn derive_account_keys_at(&self, account: u32) -> WasmResult<AccountKeys> {
        let account = account_index_from_f64(account.into())?;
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
    pub fn from_secret_key_hex(hex: String) -> Result<AccountKeys, JsValue> {
        let hex = Zeroizing::new(hex);
        // The error leaves out the decoder's message, which can quote the secret.
        let bytes = Zeroizing::new(
            hex_decode(&hex).map_err(|_| WasmError::invalid_input("Invalid secret key hex"))?,
        );
        let inner: NativeAccountKeys =
            decode_exact_with(&bytes, |cause| format!("Invalid secret key: {}", cause))?;
        // `inner` is zeroized on drop if this fails.
        check_key_consistency(&inner).map_err(|e| {
            let message = format!("Invalid secret key: {}", e.message());
            match e {
                KeyConsistencyError::Mismatch => WasmError::key_mismatch(message),
                // Well-formed bytes that aren't valid keys, as in the key file reader.
                KeyConsistencyError::InvalidPublicKey | KeyConsistencyError::ZeroSecretKey => {
                    WasmError::decode_failed(message)
                }
            }
        })?;
        Ok(AccountKeys { inner })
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
    /// * `hex` - The private key hex, with or without a `0x` prefix.
    ///
    /// # Errors
    /// * Throws an error if the hex is invalid, or isn't exactly one SCALE-encoded `AccountKeys`
    ///   (trailing bytes are rejected).
    /// * Throws an error if the keys aren't consistent: a public key that isn't a valid point, a
    ///   zero secret key, or a public key that doesn't match its secret key.
    #[wasm_bindgen(js_name = fromSecretKeyHex)]
    pub fn from_secret_key_hex_js(
        #[wasm_bindgen(unchecked_param_type = "string")] hex: JsValue,
    ) -> Result<AccountKeys, JsValue> {
        // Never through wasm-bindgen's `String` glue (see `parse_string`).
        Self::from_secret_key_hex(crate::convert::parse_string(&hex, "secret key hex")?)
    }

    /// Extracts the public keys from these account keys.
    ///
    /// Public keys can be safely shared and are used for account registration,
    /// receiving settlements, and encryption.
    ///
    /// # Returns
    /// An `AccountPublicKeys` object containing both the account public key and encryption public key.
    ///
    /// # Example
    /// ```javascript
    /// const publicKeys = keys.publicKeys();
    /// console.log('Account key:', publicKeys.accountPublicKey().toJson());
    /// console.log('Encryption key:', publicKeys.encryptionPublicKey().toJson());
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
    /// # Returns
    /// An `EncryptionKeyPair` object containing the encryption secret key.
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
    /// # Returns
    /// An `AccountRegistrationProof` that can be submitted to the blockchain.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if the DID isn't 32 bytes as a `Uint8Array` or hex.
    /// * Throws `ProofFailed` if proof generation fails.
    ///
    /// # Example
    /// ```javascript
    /// const proof = keys.registerAccountProof(myDid);
    /// const result = await signer.registerAccount(proof);
    /// ```
    #[wasm_bindgen(js_name = registerAccountProof)]
    pub fn register_account_proof(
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

    /// Generates a zero-knowledge proof for registering this account for a specific asset.
    ///
    /// This proof allows the account to participate in confidential transactions for the
    /// specified asset. After registration, the account can mint, transfer, and receive
    /// the asset while maintaining confidentiality.
    ///
    /// # Arguments
    /// * `asset_id` - The numeric identifier of the confidential asset.
    /// * `did` - The identity ID (DID) of the account holder. Accepts:
    ///   - Hex string with or without "0x" prefix (e.g., "0x1234...")
    ///   - 32-byte `Uint8Array`
    /// * `counter` - The nullifier counter, an integer from 0 to 65535. Defaults to 0 when
    ///   omitted. `deriveAccountAssetState(assetId, did, counter)` re-derives the same initial
    ///   state from the keys, so a host that registers with a counter other than 0 must keep it
    ///   to recover the state.
    ///
    /// # Returns
    /// An `AccountAssetRegistration` containing both the proof and the initial account state.
    ///
    /// # Errors
    /// * Throws `InvalidInput` if the DID isn't 32 bytes as a `Uint8Array` or hex.
    /// * Throws an `InvalidInput` error if `counter` isn't `undefined` or a number that is an
    ///   integer from 0 to 65535. Nothing is coerced.
    /// * Throws `ProofFailed` if proof generation fails.
    ///
    /// # Example
    /// ```javascript
    /// const registration = keys.registerAccountAssetProof(assetId, myDid);
    /// const proof = registration.getProof();
    /// const result = await signer.registerAccountAsset(proof);
    ///
    /// // Track the account state
    /// const accountState = registration.getAccountAssetState();
    /// accountState.setLeafIndex(result.leafIndex());
    /// ```
    #[wasm_bindgen(js_name = registerAccountAssetProof)]
    pub fn register_account_asset_proof(
        &self,
        #[wasm_bindgen(unchecked_param_type = "number")] asset_id: JsValue,
        did: DidLike,
        #[wasm_bindgen(unchecked_optional_param_type = "number")] counter: JsValue,
    ) -> Result<AccountAssetRegistration, JsValue> {
        let mut rng = rand::rngs::OsRng;
        let asset_id = parse_u32(&asset_id, "assetId")?;
        let did = parse_did(&did)?;
        let counter = parse_counter(&counter)?;

        let params = get_account_curve_tree_parameters();

        let (proof, state) = NativeAccountAssetRegistrationProof::new(
            &mut rng,
            &self.inner,
            asset_id,
            counter,
            &did.0[..],
            params,
            None,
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

    /// Generate mediator affirmation for a settlement leg.
    ///
    /// # Arguments
    /// * `settlement_ref` - The settlement reference (can be hex string or Uint8Array).
    /// * `leg_id` - The identifier of the settlement leg.
    /// * `leg_enc` - The encrypted settlement leg.
    /// * `accept` - `true` to accept the leg, `false` to reject it. Only a boolean: `"true"`,
    ///   `1` or a Codec throws `InvalidInput`.
    /// * `asset_id` - The asset ID of the settlement leg.
    /// * `amount` - The expected amount (can be null/undefined to skip check).
    /// * `submitter` - Optional account ID of the signer that submits the proof inside an
    ///   `InstantSettlementProof`, as 32 bytes (hex string or `Uint8Array`, e.g.
    ///   `PolymeshSigner.accountIdBytes()`). Omit it for a standalone transaction.
    ///
    /// # Returns
    /// A `MediatorAffirmationProof` that can be submitted to the blockchain.
    ///
    /// # Errors
    /// * `InvalidInput` if `accept` is not a boolean, or `legId` or `assetId` is not an integer.
    /// * Throws `DecryptFailed` if decryption fails.
    /// * Throws `AssetMismatch` or `AmountMismatch` if the asset ID or amount does not match.
    /// * Throws `NotMediator` if the account is not a mediator for the leg.
    #[wasm_bindgen(js_name = mediatorAffirmationProof)]
    #[allow(clippy::too_many_arguments)] // The JS API takes these as separate arguments.
    pub fn mediator_affirmation_proof(
        &self,
        settlement_ref: BytesLike,
        #[wasm_bindgen(unchecked_param_type = "number")] leg_id: JsValue,
        leg_enc: &SettlementLegEncrypted,
        #[wasm_bindgen(unchecked_param_type = "boolean")] accept: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number")] asset_id: JsValue,
        amount: Option<BalanceLike>,
        submitter: Option<BytesLike>,
    ) -> Result<MediatorAffirmationProof, JsValue> {
        let ctx = submitter_context(submitter.as_deref())?;
        let settlement_ref = parse_settlement_ref(&settlement_ref)?;
        let leg_id = parse_u8(&leg_id, "legId")?;
        let accept = parse_bool(&accept, "accept")?;
        let asset_id = parse_u32(&asset_id, "assetId")?;
        let leg_ref = LegRef::new(settlement_ref, leg_id);
        let mut rng = rand::rngs::OsRng;
        let leg_enc = &leg_enc.inner;

        // Only mediators can affirm/reject
        let (mediator_index, _) = leg_enc
            .find_mediator(&self.inner.enc, &self.inner.acct.public)
            .map_err(|e| WasmError::decrypt_failed(format!("Failed to find mediator: {}", e)))?
            .ok_or_else(|| {
                WasmError::not_mediator("Only mediators can affirm or reject settlement legs")
            })?;
        let mediator_index = u8::try_from(mediator_index).map_err(|_| {
            WasmError::internal(format!("Mediator index {} is out of range", mediator_index))
        })?;
        prepare_leg(
            &self.inner,
            leg_enc,
            LegRole::mediator(mediator_index),
            asset_id,
            amount.map(|amount| parse_balance(&amount)),
        )?;

        let med_enc = leg_enc.mediator_encryption(mediator_index).map_err(|e| {
            WasmError::decrypt_failed(format!("Failed to get mediator encryption: {}", e))
        })?;
        let proof = NativeMediatorAffirmationProof::new_with_context(
            &mut rng,
            &leg_ref,
            &ctx,
            &med_enc,
            &self.inner,
            mediator_index,
            accept,
        )
        .map_err(|e| {
            WasmError::proof_failed(format!(
                "Failed to generate mediator affirmation proof: {}",
                e
            ))
        })?;

        Ok(MediatorAffirmationProof { inner: proof })
    }

    /// Checks that both secret keys are non-zero and match their public keys.
    ///
    /// # Errors
    /// * Throws a `KeyMismatch` error naming the inconsistent key pair.
    ///
    /// # Example
    /// ```javascript
    /// keys.checkConsistency();
    /// ```
    #[wasm_bindgen(js_name = checkConsistency)]
    pub fn check_consistency(&self) -> Result<(), JsValue> {
        self.inner
            .check_consistency()
            .map_err(|e| WasmError::key_mismatch(e.to_string()).into())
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
/// It must be submitted via `PolymeshSigner.registerAccount()` to create the account on-chain.
///
/// # Example
/// ```javascript
/// const proof = accountKeys.registerAccountProof(myDid);
/// const result = await signer.registerAccount(proof);
/// console.log('Account registered with leaf index:', result.leafIndex());
/// ```
#[wasm_bindgen]
pub struct AccountRegistrationProof {
    pub(crate) inner: NativeAccountRegistrationProof<()>,
}

wasm_codec!(AccountRegistrationProof, inner: NativeAccountRegistrationProof<()>, "registration proof");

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
#[derive(Clone, Copy, Serialize, Deserialize)]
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
    ///   - An object `{ accountPublicKey, encryptionPublicKey }`, each field in any form the
    ///     `AccountPublicKey` and `EncryptionPublicKey` constructors accept (the `toJs()` form)
    ///
    /// # Returns
    /// A new `AccountPublicKeys` object.
    ///
    /// # Errors
    /// * `InvalidInput` if the input is none of these forms (a number, an array, another key
    ///   class, an object whose getter or `toU8a()` throws), or a hex string isn't hex.
    /// * `DecodeFailed` if the bytes don't decode as the two keys or a key is not a point on the
    ///   curve, and `TrailingBytes` if data follows them.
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

    /// Extracts the account public key component.
    ///
    /// # Returns
    /// The `AccountPublicKey` used for account identification in the curve tree.
    ///
    /// # Example
    /// ```javascript
    /// const accountKey = publicKeys.accountPublicKey();
    /// ```
    #[wasm_bindgen(js_name = accountPublicKey)]
    pub fn account_public_key(&self) -> AccountPublicKey {
        self.account
    }

    /// Extracts the encryption public key component.
    ///
    /// # Returns
    /// The `EncryptionPublicKey` used for encrypting data to this account.
    ///
    /// # Example
    /// ```javascript
    /// const encryptionKey = publicKeys.encryptionPublicKey();
    /// ```
    #[wasm_bindgen(js_name = encryptionPublicKey)]
    pub fn encryption_public_key(&self) -> EncryptionPublicKey {
        self.encryption
    }

    /// Exports the public keys as a JSON string for debugging purposes.
    ///
    /// # Returns
    /// A JSON string representation of the public keys.
    ///
    /// # Errors
    /// * Throws an error if serialization to JSON fails.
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

    /// Exports the public keys as a JsValue for interoperability.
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

    /// Imports public keys from a JsValue, such as the `toJs()` object: any form the constructor
    /// accepts.
    ///
    /// # Errors
    /// * `DecodeFailed` (`Failed to deserialize AccountPublicKeys from JsValue: …`) for any
    ///   input the constructor rejects.
    #[wasm_bindgen(js_name = fromJs)]
    pub fn from_js(
        #[wasm_bindgen(unchecked_param_type = "AccountPublicKeysLike")] js_value: JsValue,
    ) -> Result<AccountPublicKeys, JsValue> {
        parse_account_public_keys(&js_value)
            .map(AccountPublicKeys::from_native)
            .map_err(|e| from_js_error("AccountPublicKeys", e).into())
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
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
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
    /// * `js_value` - Can be any of:
    ///   - An `AccountPublicKey` (it is not consumed)
    ///   - A hex string with an optional `0x`/`0X` prefix (e.g., "0x1234...")
    ///   - A 32-byte `Uint8Array` or `ArrayBuffer`
    ///   - A Polkadot.js `Codec` object whose `.toU8a()` returns a 32-byte `Uint8Array`
    ///
    /// # Returns
    /// A new `AccountPublicKey` object.
    ///
    /// # Errors
    /// * `InvalidInput` if the input is none of these forms: a number, an array, an
    ///   `EncryptionPublicKey` or `AccountPublicKeys`, an object whose getter or `toU8a()`
    ///   throws, or a string that isn't hex.
    /// * `DecodeFailed` if the bytes are not one key or not a point on the curve, and
    ///   `TrailingBytes` if data follows the key.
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
        #[wasm_bindgen(unchecked_param_type = "AccountPublicKeyLike")] js_value: JsValue,
    ) -> Result<AccountPublicKey, JsValue> {
        Ok(AccountPublicKey {
            inner: parse_account_public_key(&js_value)?,
        })
    }

    /// Exports the account public key as a JSON string for debugging purposes.
    ///
    /// # Returns
    /// A JSON string representation of the account public key.
    ///
    /// # Errors
    /// * Throws an error if serialization to JSON fails.
    ///
    /// # Example
    /// ```javascript
    /// console.log('Account Public Key:', accountKey.toJson());
    /// ```
    #[wasm_bindgen(js_name = toJson)]
    pub fn to_json(&self) -> Result<String, JsValue> {
        serde_json::to_string(&self.inner)
            .map_err(|e| WasmError::internal(format!("Failed to serialize to JSON: {}", e)))
            .map_err(JsValue::from)
    }

    /// Exports the account public key as a JsValue for interoperability.
    #[wasm_bindgen(js_name = toJs, unchecked_return_type = "string")]
    pub fn to_js(&self) -> Result<JsValue, JsValue> {
        serde_wasm_bindgen::to_value(&self.inner)
            .map_err(|e| {
                WasmError::internal(format!(
                    "Failed to serialize AccountPublicKeys to JsValue: {}",
                    e
                ))
            })
            .map_err(JsValue::from)
    }

    /// Imports an account public key from a JsValue, such as the `toJs()` hex string: any form
    /// the constructor accepts.
    ///
    /// # Errors
    /// * `DecodeFailed` (`Failed to deserialize AccountPublicKey from JsValue: …`) for any input
    ///   the constructor rejects.
    #[wasm_bindgen(js_name = fromJs)]
    pub fn from_js(
        #[wasm_bindgen(unchecked_param_type = "AccountPublicKeyLike")] js_value: JsValue,
    ) -> Result<AccountPublicKey, JsValue> {
        parse_account_public_key(&js_value)
            .map(AccountPublicKey::from_native)
            .map_err(|e| from_js_error("AccountPublicKey", e).into())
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
///     encKeys: [auditorEncKey.toJs(), mediatorEncKey.toJs()],
///     mediators: [mediatorAccountKey.toJs()],
/// });
/// ```
#[wasm_bindgen]
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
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
    /// * `js_value` - Can be any of:
    ///   - An `EncryptionPublicKey` (it is not consumed)
    ///   - A hex string with an optional `0x`/`0X` prefix (e.g., "0x1234...")
    ///   - A 32-byte `Uint8Array` or `ArrayBuffer`
    ///   - A Polkadot.js `Codec` object whose `.toU8a()` returns a 32-byte `Uint8Array`
    ///
    /// # Returns
    /// A new `EncryptionPublicKey` object.
    ///
    /// # Errors
    /// * `InvalidInput` if the input is none of these forms: a number, an array, an
    ///   `AccountPublicKey` or `AccountPublicKeys`, an object whose getter or `toU8a()` throws,
    ///   or a string that isn't hex.
    /// * `DecodeFailed` if the bytes are not one key or not a point on the curve, and
    ///   `TrailingBytes` if data follows the key.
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
        #[wasm_bindgen(unchecked_param_type = "EncryptionPublicKeyLike")] js_value: JsValue,
    ) -> Result<EncryptionPublicKey, JsValue> {
        Ok(EncryptionPublicKey {
            inner: parse_encryption_public_key(&js_value)?,
        })
    }

    /// Exports the encryption public key as a JSON string for debugging purposes.
    ///
    /// # Returns
    /// A JSON string representation of the encryption public key.
    ///
    /// # Errors
    /// * Throws an error if serialization to JSON fails.
    ///
    /// # Example
    /// ```javascript
    /// console.log('Encryption Public Key:', encryptionKey.toJson());
    /// ```
    #[wasm_bindgen(js_name = toJson)]
    pub fn to_json(&self) -> Result<String, JsValue> {
        serde_json::to_string(&self.inner)
            .map_err(|e| WasmError::internal(format!("Failed to serialize to JSON: {}", e)))
            .map_err(JsValue::from)
    }

    /// Exports the encryption public key as a JsValue for interoperability.
    #[wasm_bindgen(js_name = toJs, unchecked_return_type = "string")]
    pub fn to_js(&self) -> Result<JsValue, JsValue> {
        serde_wasm_bindgen::to_value(&self.inner)
            .map_err(|e| {
                WasmError::internal(format!(
                    "Failed to serialize EncryptionPublicKey to JsValue: {}",
                    e
                ))
            })
            .map_err(JsValue::from)
    }

    /// Imports an encryption public key from a JsValue, such as the `toJs()` hex string: any
    /// form the constructor accepts.
    ///
    /// # Errors
    /// * `DecodeFailed` (`Failed to deserialize EncryptionPublicKey from JsValue: …`) for any
    ///   input the constructor rejects.
    #[wasm_bindgen(js_name = fromJs)]
    pub fn from_js(
        #[wasm_bindgen(unchecked_param_type = "EncryptionPublicKeyLike")] js_value: JsValue,
    ) -> Result<EncryptionPublicKey, JsValue> {
        parse_encryption_public_key(&js_value)
            .map(EncryptionPublicKey::from_native)
            .map_err(|e| from_js_error("EncryptionPublicKey", e).into())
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
    use crate::core::codec::hex_encode;
    use crate::test_support::TestLedger;
    use crate::IdentityId;
    use polymesh_dart::{AccountAssetState as NativeAccountAssetState, AssetId};
    use sha2::{Digest, Sha256};

    const VECTORS: &str = include_str!("../tests/vectors/derivation-v1.json");

    /// The number of key entries (those without a `kind`) PR 0 committed.
    const KEY_ENTRIES: usize = 10;
    /// SHA-256 of the file as PR 0 committed it, which held only the key entries: their pretty
    /// JSON in field order, plus a newline.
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

    /// The key entries come first, unchanged: byte for byte what PR 0 committed.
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
    /// as `registerAccountAssetProof` passes it: `&did.0[..]` of the parsed `IdentityId`, with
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
            ledger.verify_registration(&proof, &did.0[..]).unwrap();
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
}
