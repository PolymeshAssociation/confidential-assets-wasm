//! Errors cross into JavaScript as `DartWasmError` objects: a `js_sys::Error` whose `name` is
//! `"DartWasmError"`, with a stable `code` property and the human-readable `message`.

use polymesh_dart_wasm::*;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_test::*;

const ABANDON_ABOUT: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

/// A valid 32-byte identity, as hex.
const VALID_DID: &str = "0x0707070707070707070707070707070707070707070707070707070707070707";

fn keys(account: u32) -> AccountKeys {
    MasterSeed::from_mnemonic(ABANDON_ABOUT.to_string(), None)
        .unwrap()
        .derive_account_keys(JsValue::from(account as f64))
        .unwrap()
}

/// The thrown value as an `Error`, after checking its `name`.
fn dart_error(err: impl Into<JsValue>) -> js_sys::Error {
    let err: js_sys::Error = err.into().dyn_into().expect("errors are Error objects");
    assert_eq!(String::from(err.name()), "DartWasmError");
    err
}

/// The `code` property of a thrown `DartWasmError`.
fn code(err: &js_sys::Error) -> String {
    js_sys::Reflect::get(err, &JsValue::from_str("code"))
        .unwrap()
        .as_string()
        .expect("code is a string")
}

#[wasm_bindgen_test]
fn error_has_name_code_and_message() {
    let err = dart_error(
        MasterSeed::from_mnemonic("not a mnemonic".to_string(), None)
            .err()
            .expect("must be rejected"),
    );
    assert_eq!(code(&err), "InvalidInput");
    assert!(String::from(err.message()).contains("mnemonic"));
    // An `Error`, so `instanceof Error` holds and the stack is kept.
    assert!(JsValue::from(err).is_instance_of::<js_sys::Error>());
}

/// A chain refusal crosses as a `TransactionRefused` `DartWasmError` with a `dispatchError`
/// property naming the dispatch error, so a host tells "refused, discard the pending state" from
/// "outcome unknown" (`Chain`) by `code`, never by message. No other error has the property.
#[wasm_bindgen_test]
fn refusals_carry_the_dispatch_error() {
    let dispatch_error = |err: &js_sys::Error| {
        js_sys::Reflect::get(err, &JsValue::from_str("dispatchError")).unwrap()
    };
    let err = dart_error(WasmError::refused(
        "ConfidentialAssets.SettlementAlreadyExecuted",
        "Failed to process sender revert transaction: refused by the chain",
    ));
    assert_eq!(code(&err), "TransactionRefused");
    assert_eq!(
        dispatch_error(&err).as_string().as_deref(),
        Some("ConfidentialAssets.SettlementAlreadyExecuted")
    );
    assert_eq!(
        String::from(err.message()),
        "Failed to process sender revert transaction: refused by the chain"
    );
    // A context prefix keeps the code and the dispatch error.
    let err = dart_error(WasmError::refused("Identity.Unauthorized", "m").with_context("ctx"));
    assert_eq!(code(&err), "TransactionRefused");
    assert_eq!(
        dispatch_error(&err).as_string().as_deref(),
        Some("Identity.Unauthorized")
    );
    assert_eq!(String::from(err.message()), "ctx: m");

    for code in ErrorCode::ALL {
        let err = dart_error(WasmError::new(code, "m"));
        assert!(
            !js_sys::Reflect::has(&err, &JsValue::from_str("dispatchError")).unwrap(),
            "{code}"
        );
    }
}

#[wasm_bindgen_test]
fn object_usable_after_thrown_error() {
    let keys = keys(0);
    let err = dart_error(
        keys.account_asset_registration(
            JsValue::from(1),
            JsValue::from_str("zz").unchecked_into(),
            JsValue::UNDEFINED,
        )
        .err()
        .expect("must be rejected"),
    );
    assert_eq!(code(&err), "InvalidInput");
    assert!(keys
        .account_asset_registration(
            JsValue::from(1),
            JsValue::from_str(VALID_DID).unchecked_into(),
            JsValue::UNDEFINED
        )
        .is_ok());
}

#[wasm_bindgen_test]
fn key_file_errors_have_codes() {
    let keys = keys(0);
    let json = encrypt_key_file(&keys, "pw".to_string(), "n".to_string(), None).unwrap();

    let err = dart_error(
        decrypt_key_file(json.clone(), "wrong".to_string())
            .err()
            .unwrap(),
    );
    assert_eq!(code(&err), "InvalidPassword");
    assert_eq!(
        String::from(err.message()),
        "Invalid password or corrupted key file"
    );

    let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
    value["version"] = serde_json::json!(2);
    let err = dart_error(
        decrypt_key_file(value.to_string(), "pw".to_string())
            .err()
            .unwrap(),
    );
    assert_eq!(code(&err), "UnsupportedFormat");
    assert_eq!(String::from(err.message()), "Unsupported key file");

    let err = dart_error(
        decrypt_key_file("{".to_string(), "pw".to_string())
            .err()
            .unwrap(),
    );
    assert_eq!(code(&err), "InvalidInput");

    // The clear-text public keys of another account.
    let other = keys_public_hex(&self::keys(1));
    let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
    value["public"] = other;
    let err = dart_error(
        decrypt_key_file(value.to_string(), "pw".to_string())
            .err()
            .unwrap(),
    );
    assert_eq!(code(&err), "KeyMismatch");
    assert_eq!(
        String::from(err.message()),
        "Key file public keys don't match its encrypted keys"
    );
}

/// The `public` member a key file would hold for `keys`.
fn keys_public_hex(keys: &AccountKeys) -> serde_json::Value {
    let json = encrypt_key_file(keys, "pw".to_string(), "n".to_string(), None).unwrap();
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    value["public"].clone()
}

#[wasm_bindgen_test]
fn mismatched_secret_key_is_key_mismatch() {
    let hex = keys(0).to_secret_key_hex();
    let other = keys(1).to_secret_key_hex();
    // SCALE `AccountKeys`: enc.public, enc.secret, acct.public, acct.secret (32 bytes each). Swap
    // in another account's acct.public.
    let mut bytes = hex::decode(&hex[2..]).unwrap();
    let other = hex::decode(&other[2..]).unwrap();
    bytes[64..96].copy_from_slice(&other[64..96]);
    let err = dart_error(
        AccountKeys::from_secret_key_hex(format!("0x{}", hex::encode(bytes)))
            .err()
            .unwrap(),
    );
    assert_eq!(code(&err), "KeyMismatch");
    assert_eq!(
        String::from(err.message()),
        "Invalid secret key: the public keys don't match the secret keys"
    );

    let err = dart_error(
        AccountKeys::from_secret_key_hex("0xzz".to_string())
            .err()
            .unwrap(),
    );
    assert_eq!(code(&err), "InvalidInput");
}

#[wasm_bindgen_test]
fn decode_errors_are_decode_failed() {
    // The versioned header, then a payload that doesn't decode.
    let err = dart_error(
        AccountAssetState::from_bytes(b"DWAS\x01\x01\x02\x03")
            .err()
            .unwrap(),
    );
    assert_eq!(code(&err), "DecodeFailed");

    // Without the header the bytes are taken for a pre-v1 state.
    let err = dart_error(AccountAssetState::from_bytes(&[1, 2, 3]).err().unwrap());
    assert_eq!(code(&err), "UnsupportedStateVersion");
}

/// The code and message of the error `result` holds.
fn code_and_message<T, E: Into<JsValue>>(result: Result<T, E>) -> (String, String) {
    let err = dart_error(result.err().expect("must be rejected"));
    (code(&err), String::from(err.message()))
}

/// Caller-supplied values that don't decode are `DecodeFailed`, the same as bytes.
#[wasm_bindgen_test]
fn caller_decode_failures_are_decode_failed() {
    let (c, m) = code_and_message(SettlementLegEncrypted::from_bytes(&[1, 2, 3]));
    assert_eq!(c, "DecodeFailed");
    assert!(m.starts_with("Expected SCALE-encoded hex (compact length prefix + payload)"));
}

/// Step 9 of `docs/KEY_FILE_FORMAT.md` section 7: an authenticated plaintext whose keys don't
/// match is a corrupted file, not a mismatch of `public`.
#[wasm_bindgen_test]
fn inconsistent_key_file_plaintext_is_decode_failed() {
    let vectors: serde_json::Value =
        serde_json::from_str(include_str!("vectors/key-file-v1.json")).unwrap();
    let step9: Vec<&serde_json::Value> = vectors["invalid"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|v| v["step"] == 9)
        .collect();
    assert!(step9.len() >= 2);
    for v in step9 {
        let (c, m) = code_and_message(decrypt_key_file(
            v["file"].as_str().unwrap().to_string(),
            v["password"].as_str().unwrap().to_string(),
        ));
        assert_eq!(c, "DecodeFailed", "{}", v["description"]);
        assert!(m.starts_with("Corrupted key file"), "{}", m);
    }
}

/// An `AssetLeafPathAndRoot` whose root bytes don't decode.
fn path_and_root_with_bad_root() -> AssetLeafPathAndRoot {
    // SCALE: leaf (32 bytes), leaf_index (u64), path (empty Vec<u8>), block_number (u32), root
    // (Vec<u8> of three bytes that aren't a root).
    let mut bytes = vec![0u8; 32];
    bytes.extend_from_slice(&0u64.to_le_bytes());
    bytes.push(0);
    bytes.extend_from_slice(&7u32.to_le_bytes());
    bytes.extend_from_slice(&[3 << 2, 1, 2, 3]);
    AssetLeafPathAndRoot::from_bytes(&bytes).unwrap()
}

#[wasm_bindgen_test]
fn stored_data_that_does_not_decode_is_decode_failed() {
    let path = path_and_root_with_bad_root();
    let (c, m) = code_and_message(path.root());
    assert_eq!(c, "DecodeFailed");
    assert!(m.starts_with("Failed to get asset tree root: "));
    assert_eq!(path.root_block(), 7);
}

#[wasm_bindgen_test]
fn leaf_path_builder_setters_have_codes() {
    let bad = || Some(JsValue::from(js_sys::Uint8Array::from(&[1u8, 2, 3][..])));

    let mut asset =
        AssetLeafPathBuilder::new(JsValue::from(0u64), JsValue::from(2), JsValue::from(1)).unwrap();
    let (c, m) = code_and_message(asset.set_leaf(JsValue::from(0u64), bad()));
    assert_eq!(c, "DecodeFailed");
    assert!(m.starts_with("Failed to set leaf: "), "{}", m);
    let (c, _) = code_and_message(asset.set_node_at_index(JsValue::from(0), bad()));
    assert_eq!(c, "DecodeFailed");
    let len = asset.node_locations().len();
    assert!(len > 0);
    let (c, m) = code_and_message(asset.set_node_at_index(JsValue::from(len), bad()));
    assert_eq!(c, "InvalidInput");
    assert_eq!(
        m,
        format!(
            "Failed to set node: other error: Location index {} out of bounds (max {})",
            len,
            len - 1
        )
    );

    let mut account =
        AccountLeafPathBuilder::new(JsValue::from(0u64), JsValue::from(2), JsValue::from(1))
            .unwrap();
    let (c, _) = code_and_message(account.set_leaf(JsValue::from(0u64), bad()));
    assert_eq!(c, "DecodeFailed");
    let (c, _) = code_and_message(account.set_node_at_index(JsValue::from(0), bad()));
    assert_eq!(c, "DecodeFailed");
    let len = account.node_locations().len();
    let (c, m) = code_and_message(account.set_node_at_index(JsValue::from(len + 5), bad()));
    assert_eq!(c, "InvalidInput");
    assert!(m.ends_with(&format!("(max {})", len - 1)), "{}", m);
}

/// A builder that can't build its path is `InvalidInput`, with DART's message after the call's
/// own, and no prefix from an error type in between (an earlier build had `Dart error: `).
#[wasm_bindgen_test]
fn leaf_path_builder_build_failure_is_invalid_input() {
    let dart = polymesh_dart::Error::LeafIndexNotFound(0).to_string();
    let mut asset =
        AssetLeafPathBuilder::new(JsValue::from(0u64), JsValue::from(1), JsValue::from(1)).unwrap();
    let (c, m) = code_and_message(asset.build_leaf_path_with_root());
    assert_eq!(c, "InvalidInput");
    assert_eq!(
        m,
        format!("Failed to build asset leaf path and root: {dart}")
    );
    let mut account =
        AccountLeafPathBuilder::new(JsValue::from(0u64), JsValue::from(1), JsValue::from(1))
            .unwrap();
    let (c, m) = code_and_message(account.build_leaf_path_with_root());
    assert_eq!(c, "InvalidInput");
    assert_eq!(
        m,
        format!("Failed to build account leaf path and root: {dart}")
    );
}

/// Malformed hex is `InvalidInput`; well-formed bytes that aren't a valid key are `DecodeFailed`,
/// or `TrailingBytes` for data after the key, as in the key's bytes form.
#[wasm_bindgen_test]
fn key_constructors_split_bad_hex_from_bad_keys() {
    let public = keys(0).public_keys();
    let acct = public.account_public_key().to_bytes();
    let enc = public.encryption_public_key().to_bytes();

    // Bad syntax, and well-formed hex too short (`DecodeFailed`) or too long (`TrailingBytes`).
    for (bad_syntax, wrong_length, code) in [
        ("0xzz".to_string(), hex0x(&acct[..31]), "DecodeFailed"),
        (
            "0x123".to_string(),
            hex0x(&[&acct[..], &[0u8][..]].concat()),
            "TrailingBytes",
        ),
    ] {
        let (c, m) = code_and_message(AccountPublicKey::new(JsValue::from_str(&bad_syntax)));
        assert_eq!(c, "InvalidInput", "{}", bad_syntax);
        assert!(m.starts_with("Failed to decode account public key from hex string: "));
        let (c, m) = code_and_message(AccountPublicKey::new(JsValue::from_str(&wrong_length)));
        assert_eq!(c, code, "{}", wrong_length);
        assert!(m.starts_with("Failed to decode account public key from hex string: "));
    }
    let long = hex0x(&[&enc[..], &[0u8][..]].concat());
    let (c, m) = code_and_message(EncryptionPublicKey::new(JsValue::from_str(&long)));
    assert_eq!(c, "TrailingBytes");
    assert!(m.starts_with("Failed to decode encryption public key from hex string: "));
    let (c, _) = code_and_message(EncryptionPublicKey::new(JsValue::from_str("0xzz")));
    assert_eq!(c, "InvalidInput");
    // Wrong length as bytes, for comparison.
    let (c, _) = code_and_message(EncryptionPublicKey::new(JsValue::from(
        js_sys::Uint8Array::from(&enc[..31]),
    )));
    assert_eq!(c, "DecodeFailed");

    // Well-formed secret-key hex holding a zero secret key.
    let hex = keys(0).to_secret_key_hex();
    let mut bytes = hex::decode(&hex[2..]).unwrap();
    bytes[32..64].fill(0);
    let (c, m) = code_and_message(AccountKeys::from_secret_key_hex(hex0x(&bytes)));
    assert_eq!(c, "DecodeFailed");
    assert_eq!(m, "Invalid secret key: a secret key is zero");
    // Too short for `AccountKeys`.
    let (c, _) = code_and_message(AccountKeys::from_secret_key_hex(hex0x(&bytes[..64])));
    assert_eq!(c, "DecodeFailed");
}

fn hex0x(bytes: &[u8]) -> String {
    format!("0x{}", hex::encode(bytes))
}

/// A `0X` prefix works like `0x`: a valid key is accepted, malformed hex is `InvalidInput`, and
/// well-formed hex of the wrong length is `DecodeFailed`.
#[wasm_bindgen_test]
fn key_constructors_accept_upper_case_prefix() {
    let public = keys(0).public_keys();
    let acct = public.account_public_key().to_bytes();
    let enc = public.encryption_public_key().to_bytes();
    let upper = |bytes: &[u8]| hex0x(bytes).replacen("0x", "0X", 1);
    let parsed = AccountPublicKey::new(JsValue::from_str(&upper(&acct)))
        .unwrap_or_else(|e| panic!("0X account key rejected: {:?}", e));
    assert_eq!(parsed.to_bytes(), acct);
    let parsed = EncryptionPublicKey::new(JsValue::from_str(&upper(&enc)))
        .unwrap_or_else(|e| panic!("0X encryption key rejected: {:?}", e));
    assert_eq!(parsed.to_bytes(), enc);
    let short = hex0x(&acct[..31]).replacen("0x", "0X", 1);
    let (c, _) = code_and_message(AccountPublicKey::new(JsValue::from_str(&short)));
    assert_eq!(c, "DecodeFailed", "{}", short);
    let (c, _) = code_and_message(EncryptionPublicKey::new(JsValue::from_str(&short)));
    assert_eq!(c, "DecodeFailed", "{}", short);
    for bad in ["0Xzz", "0X123"] {
        let (c, _) = code_and_message(AccountPublicKey::new(JsValue::from_str(bad)));
        assert_eq!(c, "InvalidInput", "{}", bad);
    }
}

/// Bytes that decode but have data after the value are `TrailingBytes`, with the message
/// `DecodeAll` gave before.
#[wasm_bindgen_test]
fn trailing_bytes_have_their_own_code() {
    const TRAILING: &str = "Input buffer has still data left after decoding!";
    let keys = keys(0);
    let public = keys.public_keys();
    let padded = |bytes: Vec<u8>| [&bytes[..], &[0u8][..]].concat();
    let acct = padded(public.account_public_key().to_bytes());
    let enc = padded(public.encryption_public_key().to_bytes());

    for (result, message) in [
        (
            AccountPublicKey::from_bytes(&acct)
                .map(|_| ())
                .map_err(JsValue::from),
            format!("Failed to decode account public key: {}", TRAILING),
        ),
        (
            AccountPublicKey::new(js_sys::Uint8Array::from(&acct[..]).into()).map(|_| ()),
            format!(
                "Failed to decode account public key from Uint8Array: {}",
                TRAILING
            ),
        ),
        (
            EncryptionPublicKey::from_bytes(&enc)
                .map(|_| ())
                .map_err(JsValue::from),
            format!("Failed to decode encryption public key: {}", TRAILING),
        ),
        (
            EncryptionPublicKey::new(js_sys::Uint8Array::from(&enc[..]).into()).map(|_| ()),
            format!(
                "Failed to decode encryption public key from Uint8Array: {}",
                TRAILING
            ),
        ),
        (
            AccountPublicKeys::from_bytes(&padded(public.to_bytes()))
                .map(|_| ())
                .map_err(JsValue::from),
            format!("Failed to decode public keys: {}", TRAILING),
        ),
        (
            AccountPublicKeys::new(js_sys::Uint8Array::from(&padded(public.to_bytes())[..]).into())
                .map(|_| ()),
            format!(
                "Failed to decode account public keys from Uint8Array: {}",
                TRAILING
            ),
        ),
        (
            AccountKeys::from_secret_key_hex(format!("{}00", keys.to_secret_key_hex()))
                .map(|_| ())
                .map_err(JsValue::from),
            format!("Invalid secret key: {}", TRAILING),
        ),
        (
            SettlementLegsEncrypted::from_bytes(&[0, 0])
                .map(|_| ())
                .map_err(JsValue::from),
            format!("Failed to decode encrypted legs: {}", TRAILING),
        ),
    ] {
        let (c, m) = code_and_message(result);
        assert_eq!(c, "TrailingBytes", "{}", m);
        assert_eq!(m, message);
    }
}
