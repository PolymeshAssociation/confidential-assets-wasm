//! Public key inputs: the forms `new AccountPublicKey(v)`, `new EncryptionPublicKey(v)`,
//! `new AccountPublicKeys(v)` and their `fromJs` accept (an instance of the class, a hex string,
//! a `Uint8Array` or `ArrayBuffer`, a Polkadot.js `Codec` with `toU8a()`, and for
//! `AccountPublicKeys` an `{ accountPublicKey, encryptionPublicKey }` object), the on-curve check,
//! and the eager `setRoot` decode.

use codec::Decode as _;
use polymesh_dart_wasm::*;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_test::*;

const ABANDON_ABOUT: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

fn public_keys() -> AccountPublicKeys {
    MasterSeed::from_mnemonic(ABANDON_ABOUT.to_string(), None)
        .unwrap()
        .derive_account_keys(JsValue::from(0.0))
        .unwrap()
        .public_keys()
}

/// The `code` property of a thrown `DartWasmError`.
fn code(err: JsValue) -> String {
    let err: js_sys::Error = err.dyn_into().expect("errors are Error objects");
    assert_eq!(String::from(err.name()), "DartWasmError");
    js_sys::Reflect::get(&err, &JsValue::from_str("code"))
        .unwrap()
        .as_string()
        .expect("code is a string")
}

/// The code of the error `result` holds.
fn code_of<T>(result: Result<T, JsValue>) -> String {
    code(result.err().expect("must be rejected"))
}

/// Evaluates the JavaScript function body `body` with `x` bound to `arg`.
fn js(body: &str, arg: &JsValue) -> JsValue {
    js_sys::Function::new_with_args("x", body)
        .call1(&JsValue::NULL, arg)
        .unwrap()
}

fn u8a(bytes: &[u8]) -> JsValue {
    js_sys::Uint8Array::from(bytes).into()
}

fn array_buffer(bytes: &[u8]) -> JsValue {
    js_sys::Uint8Array::from(bytes).buffer().into()
}

/// A Polkadot.js-style `Codec`: an object whose `toU8a()` returns `bytes`.
fn codec(bytes: &[u8]) -> JsValue {
    js("return { toU8a: () => x.slice() };", &u8a(bytes))
}

fn hex0x(bytes: &[u8]) -> String {
    format!("0x{}", hex::encode(bytes))
}

/// The object form of `AccountPublicKeys`.
fn keys_object(account: &JsValue, encryption: &JsValue) -> JsValue {
    let object = js_sys::Object::new();
    js_sys::Reflect::set(&object, &"accountPublicKey".into(), account).unwrap();
    js_sys::Reflect::set(&object, &"encryptionPublicKey".into(), encryption).unwrap();
    object.into()
}

/// 32 bytes that decode as a compressed point but aren't on the curve.
fn off_curve() -> Vec<u8> {
    (1u8..=255)
        .map(|k| {
            let mut bytes = vec![0u8; 32];
            bytes[0] = k;
            bytes
        })
        .find(|bytes| {
            polymesh_dart::AccountPublicKey::decode(&mut &bytes[..])
                .unwrap()
                .get_affine()
                .is_err()
        })
        .expect("an x with no point")
}

/// B4: `AccountPublicKey.fromJs(key.toJs())` is an `AccountPublicKey`, and each type's `fromJs`
/// reads its own `toJs()`.
#[wasm_bindgen_test]
fn account_public_key_js_roundtrip() {
    let keys = public_keys();
    let account = keys.account_public_key();
    let back: AccountPublicKey = AccountPublicKey::from_js(account.to_js().unwrap()).unwrap();
    assert_eq!(back.to_bytes(), account.to_bytes());

    let encryption = keys.encryption_public_key();
    let back: EncryptionPublicKey =
        EncryptionPublicKey::from_js(encryption.to_js().unwrap()).unwrap();
    assert_eq!(back.to_bytes(), encryption.to_bytes());

    let back: AccountPublicKeys = AccountPublicKeys::from_js(keys.to_js().unwrap()).unwrap();
    assert_eq!(back.to_bytes(), keys.to_bytes());
}

/// Every `fromJs`, and the object form of `new AccountPublicKeys`, accept a `0X` prefix.
#[wasm_bindgen_test]
fn from_js_and_object_form_accept_upper_case_prefix() {
    let keys = public_keys();
    let upper = |bytes: &[u8]| JsValue::from_str(&hex0x(bytes).replacen("0x", "0X", 1));
    let acct = keys.account_public_key().to_bytes();
    let enc = keys.encryption_public_key().to_bytes();

    assert_eq!(
        AccountPublicKey::from_js(upper(&acct)).unwrap().to_bytes(),
        acct
    );
    assert_eq!(
        EncryptionPublicKey::from_js(upper(&enc))
            .unwrap()
            .to_bytes(),
        enc
    );
    let object = keys_object(&upper(&acct), &upper(&enc));
    assert_eq!(
        AccountPublicKeys::from_js(object.clone())
            .unwrap()
            .to_bytes(),
        keys.to_bytes()
    );
    assert_eq!(
        AccountPublicKeys::new(object).unwrap().to_bytes(),
        keys.to_bytes()
    );
}

/// An instance of the class itself is accepted, and isn't consumed: it can be passed again.
#[wasm_bindgen_test]
fn account_public_key_accepts_instance() {
    let keys = public_keys();
    let account = JsValue::from(keys.account_public_key());
    for _ in 0..2 {
        let parsed = AccountPublicKey::new(account.clone()).unwrap();
        assert_eq!(parsed.to_bytes(), keys.account_public_key().to_bytes());
    }
    let encryption = JsValue::from(keys.encryption_public_key());
    for _ in 0..2 {
        let parsed = EncryptionPublicKey::new(encryption.clone()).unwrap();
        assert_eq!(parsed.to_bytes(), keys.encryption_public_key().to_bytes());
    }
    let both = JsValue::from(public_keys());
    for _ in 0..2 {
        let parsed = AccountPublicKeys::new(both.clone()).unwrap();
        assert_eq!(parsed.to_bytes(), keys.to_bytes());
        let parsed = AccountPublicKeys::from_js(both.clone()).unwrap();
        assert_eq!(parsed.to_bytes(), keys.to_bytes());
    }
    // The class's own `toBytes` is used, not one the object defines.
    js(
        "Object.defineProperty(x, 'toBytes', { get() { throw new Error('getter'); } });",
        &account,
    );
    let parsed = AccountPublicKey::new(account.clone()).unwrap();
    assert_eq!(parsed.to_bytes(), keys.account_public_key().to_bytes());
}

/// An `ArrayBuffer` is read as bytes by the key constructors.
#[wasm_bindgen_test]
fn public_key_constructors_accept_array_buffer() {
    let keys = public_keys();
    let acct = keys.account_public_key().to_bytes();
    let enc = keys.encryption_public_key().to_bytes();
    assert_eq!(
        AccountPublicKey::new(array_buffer(&acct))
            .unwrap()
            .to_bytes(),
        acct
    );
    assert_eq!(
        EncryptionPublicKey::new(array_buffer(&enc))
            .unwrap()
            .to_bytes(),
        enc
    );
    assert_eq!(
        AccountPublicKeys::new(array_buffer(&keys.to_bytes()))
            .unwrap()
            .to_bytes(),
        keys.to_bytes()
    );
    let mut padded = acct.clone();
    padded.push(0);
    assert_eq!(
        code_of(AccountPublicKey::new(array_buffer(&padded))),
        "TrailingBytes"
    );
}

/// A hex string and a `Codec`'s `toU8a()` are accepted by all three, and decoded exactly.
#[wasm_bindgen_test]
fn public_key_constructors_accept_hex_and_codec() {
    let keys = public_keys();
    let acct = keys.account_public_key().to_bytes();
    let enc = keys.encryption_public_key().to_bytes();
    let both = keys.to_bytes();

    assert_eq!(
        AccountPublicKeys::new(JsValue::from_str(&hex0x(&both)))
            .unwrap()
            .to_bytes(),
        both
    );
    assert_eq!(
        AccountPublicKey::new(codec(&acct)).unwrap().to_bytes(),
        acct
    );
    assert_eq!(
        EncryptionPublicKey::new(codec(&enc)).unwrap().to_bytes(),
        enc
    );
    assert_eq!(
        AccountPublicKeys::new(codec(&both)).unwrap().to_bytes(),
        both
    );
    let pad = |b: &[u8]| [b, &[0u8][..]].concat();
    assert_eq!(
        code_of(AccountPublicKey::new(codec(&pad(&acct)))),
        "TrailingBytes"
    );
    assert_eq!(
        code_of(AccountPublicKeys::new(codec(&pad(&both)))),
        "TrailingBytes"
    );
    assert_eq!(
        code_of(AccountPublicKeys::new(JsValue::from_str(&hex0x(&pad(
            &both
        ))))),
        "TrailingBytes"
    );
    assert_eq!(
        code_of(AccountPublicKeys::new(JsValue::from_str("0xzz"))),
        "InvalidInput"
    );
    // An empty `Uint8Array`, `ArrayBuffer` or `toU8a()` result is not a key form, as in v0.1.
    for empty in [u8a(&[]), array_buffer(&[]), codec(&[])] {
        assert_eq!(
            code_of(AccountPublicKey::new(empty.clone())),
            "InvalidInput"
        );
        assert_eq!(code_of(EncryptionPublicKey::new(empty)), "InvalidInput");
    }
}

/// B7: a key of another class is `InvalidInput`, though `EncryptionPublicKey` has the same
/// encoded length as `AccountPublicKey`.
#[wasm_bindgen_test]
fn public_key_constructors_reject_other_key_classes() {
    let keys = public_keys();
    let account = || JsValue::from(keys.account_public_key());
    let encryption = || JsValue::from(keys.encryption_public_key());
    let both = || JsValue::from(public_keys());

    assert_eq!(code_of(AccountPublicKey::new(encryption())), "InvalidInput");
    assert_eq!(code_of(AccountPublicKey::new(both())), "InvalidInput");
    assert_eq!(
        code_of(AccountPublicKey::from_js(encryption())),
        "DecodeFailed"
    );
    assert_eq!(code_of(EncryptionPublicKey::new(account())), "InvalidInput");
    assert_eq!(code_of(EncryptionPublicKey::new(both())), "InvalidInput");
    // An object that is no other form is read as the object form, which lacks both fields.
    assert_eq!(code_of(AccountPublicKeys::new(account())), "DecodeFailed");
    assert_eq!(
        code_of(AccountPublicKeys::new(encryption())),
        "DecodeFailed"
    );
    // Nor is an object with only a `toBytes()`.
    let to_bytes = js(
        "return { toBytes: () => x.slice() };",
        &u8a(&keys.account_public_key().to_bytes()),
    );
    assert_eq!(code_of(AccountPublicKey::new(to_bytes)), "InvalidInput");
}

/// Bytes that decode as a compressed point but aren't on the curve are `DecodeFailed`, from
/// every way of making a key.
#[wasm_bindgen_test]
fn public_key_constructors_reject_off_curve_points() {
    let bad = off_curve();
    let keys = public_keys();
    let acct = keys.account_public_key().to_bytes();
    let enc = keys.encryption_public_key().to_bytes();
    let hex = || JsValue::from_str(&hex0x(&bad));

    for input in [hex(), u8a(&bad), array_buffer(&bad), codec(&bad)] {
        assert_eq!(
            code_of(AccountPublicKey::new(input.clone())),
            "DecodeFailed"
        );
        assert_eq!(code_of(EncryptionPublicKey::new(input)), "DecodeFailed");
    }
    assert_eq!(code_of(AccountPublicKey::from_bytes(&bad)), "DecodeFailed");
    assert_eq!(
        code_of(AccountPublicKey::from_hex(&hex0x(&bad))),
        "DecodeFailed"
    );
    assert_eq!(
        code_of(EncryptionPublicKey::from_bytes(&bad)),
        "DecodeFailed"
    );
    assert_eq!(code_of(AccountPublicKey::from_js(hex())), "DecodeFailed");
    assert_eq!(code_of(EncryptionPublicKey::from_js(hex())), "DecodeFailed");

    // `AccountPublicKeys` is the encryption key, then the account key.
    for both in [
        [&bad[..], &acct[..]].concat(),
        [&enc[..], &bad[..]].concat(),
    ] {
        assert_eq!(
            code_of(AccountPublicKeys::from_bytes(&both)),
            "DecodeFailed"
        );
        assert_eq!(code_of(AccountPublicKeys::new(u8a(&both))), "DecodeFailed");
    }
    let object = keys_object(&hex(), &JsValue::from_str(&hex0x(&enc)));
    assert_eq!(
        code_of(AccountPublicKeys::new(object.clone())),
        "DecodeFailed"
    );
    assert_eq!(code_of(AccountPublicKeys::from_js(object)), "DecodeFailed");
}

/// A getter or method that throws, or a `toU8a()` that doesn't return a `Uint8Array`, is
/// `InvalidInput`. A `Uint8Array` with its own throwing `length` getter is read by its contents.
#[wasm_bindgen_test]
fn public_key_inputs_that_throw_are_invalid_input() {
    let keys = public_keys();
    let acct = u8a(&keys.account_public_key().to_bytes());
    for body in [
        "return { get toU8a() { throw new Error('getter'); } };",
        "return { toU8a() { throw new Error('method'); } };",
        "return { toU8a: () => Array.from(x) };",
        "return { toU8a: () => '0x' + Array.from(x, b => b.toString(16).padStart(2, '0')).join('') };",
    ] {
        let input = js(body, &acct);
        assert_eq!(code_of(AccountPublicKey::new(input.clone())), "InvalidInput", "{body}");
        assert_eq!(code_of(EncryptionPublicKey::new(input.clone())), "InvalidInput", "{body}");
        assert_eq!(code_of(AccountPublicKeys::new(input)), "InvalidInput", "{body}");
    }
    let throwing_length = js(
        "const a = x.slice(); \
         Object.defineProperty(a, 'length', { get() { throw new Error('length'); } }); \
         return a;",
        &acct,
    );
    assert_eq!(
        AccountPublicKey::new(throwing_length).unwrap().to_bytes(),
        keys.account_public_key().to_bytes()
    );
    // A freed key.
    let freed = JsValue::from(keys.account_public_key());
    js("x.free();", &freed);
    assert_eq!(code_of(AccountPublicKey::new(freed)), "InvalidInput");
}

/// The object form reads each field as its own key type, so a field may be any of its forms.
#[wasm_bindgen_test]
fn account_public_keys_object_form_reads_each_field() {
    let keys = public_keys();
    let acct = keys.account_public_key().to_bytes();
    let enc = keys.encryption_public_key().to_bytes();
    let object = keys_object(&JsValue::from(keys.account_public_key()), &u8a(&enc));
    assert_eq!(
        AccountPublicKeys::new(object).unwrap().to_bytes(),
        keys.to_bytes()
    );

    // The fields swapped: an encryption key is not an account key.
    let swapped = keys_object(
        &JsValue::from(keys.encryption_public_key()),
        &JsValue::from(keys.account_public_key()),
    );
    // A field that doesn't parse is `DecodeFailed`, as v0.1's serde errors were.
    assert_eq!(code_of(AccountPublicKeys::new(swapped)), "DecodeFailed");
    let bad_hex = keys_object(&JsValue::from_str("0xzz"), &u8a(&enc));
    assert_eq!(code_of(AccountPublicKeys::new(bad_hex)), "DecodeFailed");
    let number = keys_object(&u8a(&acct), &JsValue::from(5));
    assert_eq!(code_of(AccountPublicKeys::new(number)), "DecodeFailed");
}

/// A missing field of the object form is `DecodeFailed` with v0.1's `missing field` message.
#[wasm_bindgen_test]
fn account_public_keys_object_form_missing_field_keeps_v01_error() {
    let keys = public_keys();
    let acct = keys.account_public_key().to_bytes();
    let enc = keys.encryption_public_key().to_bytes();
    let missing = |object: JsValue| {
        let err: js_sys::Error = AccountPublicKeys::new(object)
            .err()
            .unwrap()
            .dyn_into()
            .unwrap();
        let code = js_sys::Reflect::get(&err, &"code".into()).unwrap();
        (code.as_string().unwrap(), String::from(err.message()))
    };
    let encryption =
        "Failed to decode account public keys from object: missing field `encryptionPublicKey`";
    let account =
        "Failed to decode account public keys from object: missing field `accountPublicKey`";
    assert_eq!(
        missing(keys_object(&u8a(&acct), &JsValue::UNDEFINED)),
        ("DecodeFailed".to_string(), encryption.to_string())
    );
    assert_eq!(
        missing(keys_object(&JsValue::UNDEFINED, &u8a(&enc))),
        ("DecodeFailed".to_string(), account.to_string())
    );
    assert_eq!(
        missing(js_sys::Object::new().into()),
        ("DecodeFailed".to_string(), encryption.to_string())
    );
}

/// The `InvalidInput` message of the single-key constructors is v0.1's, word for word.
#[wasm_bindgen_test]
fn public_key_invalid_input_keeps_v01_text() {
    let message = |result: Result<(), JsValue>| {
        let err: js_sys::Error = result.err().unwrap().dyn_into().unwrap();
        String::from(err.message())
    };
    let object = || JsValue::from(js_sys::Object::new());
    assert_eq!(
        message(AccountPublicKey::new(object()).map(|_| ())),
        "Invalid AccountPublicKey input. Expected hex string, Uint8Array, Polkadot.js Codec with \
         toU8a() method, or existing AccountPublicKey object"
    );
    assert_eq!(
        message(EncryptionPublicKey::new(object()).map(|_| ())),
        "Invalid EncryptionPublicKey input. Expected hex string, Uint8Array, Polkadot.js Codec \
         with toU8a() method, or existing EncryptionPublicKey object"
    );
}

/// The identity (the point at infinity, all-zero bytes) is `DecodeFailed` from every way of
/// making a key: an identity account key has secret 0, and an identity encryption key makes
/// ElGamal reveal the plaintext.
#[wasm_bindgen_test]
fn public_keys_reject_the_identity() {
    let zero = vec![0u8; 32];
    let keys = public_keys();
    let acct = keys.account_public_key().to_bytes();
    let enc = keys.encryption_public_key().to_bytes();
    let message = |result: Result<(), JsValue>| {
        let err: js_sys::Error = result.expect_err("must be rejected").dyn_into().unwrap();
        let code = js_sys::Reflect::get(&err, &"code".into()).unwrap();
        (code.as_string().unwrap(), String::from(err.message()))
    };
    let account = (
        "DecodeFailed".to_string(),
        "Failed to decode account public key: the identity point is not a valid key".to_string(),
    );
    let encryption = (
        "DecodeFailed".to_string(),
        "Failed to decode encryption public key: the identity point is not a valid key".to_string(),
    );
    let hex = || JsValue::from_str(&hex0x(&zero));
    for input in [hex(), u8a(&zero), array_buffer(&zero), codec(&zero)] {
        assert_eq!(
            message(AccountPublicKey::new(input.clone()).map(|_| ())),
            account
        );
        assert_eq!(
            message(EncryptionPublicKey::new(input).map(|_| ())),
            encryption
        );
    }
    assert_eq!(
        message(AccountPublicKey::from_bytes(&zero).map(|_| ())),
        account
    );
    assert_eq!(
        message(AccountPublicKey::from_hex(&hex0x(&zero)).map(|_| ())),
        account
    );
    assert_eq!(
        message(EncryptionPublicKey::from_bytes(&zero).map(|_| ())),
        encryption
    );
    assert_eq!(
        message(EncryptionPublicKey::from_hex(&hex0x(&zero)).map(|_| ())),
        encryption
    );
    assert_eq!(code_of(AccountPublicKey::from_js(hex())), "DecodeFailed");
    assert_eq!(code_of(EncryptionPublicKey::from_js(hex())), "DecodeFailed");
    for both in [
        [&zero[..], &acct[..]].concat(),
        [&enc[..], &zero[..]].concat(),
    ] {
        assert_eq!(
            code_of(AccountPublicKeys::from_bytes(&both)),
            "DecodeFailed"
        );
        assert_eq!(code_of(AccountPublicKeys::new(u8a(&both))), "DecodeFailed");
        assert_eq!(
            code_of(AccountPublicKeys::new(JsValue::from_str(&hex0x(&both)))),
            "DecodeFailed"
        );
    }
    let object = keys_object(&hex(), &JsValue::from_str(&hex0x(&enc)));
    assert_eq!(code_of(AccountPublicKeys::new(object)), "DecodeFailed");
    // Real keys are still accepted.
    assert!(AccountPublicKey::from_bytes(&acct).is_ok());
    assert!(AccountPublicKeys::from_bytes(&keys.to_bytes()).is_ok());
}

/// A revoked `Proxy`, on which `Array.isArray` throws, is `InvalidInput`: the exception doesn't
/// escape through the wasm frames.
#[wasm_bindgen_test]
fn revoked_proxy_is_invalid_input() {
    let revoked = || {
        js(
            "const r = Proxy.revocable({}, {}); r.revoke(); return r.proxy;",
            &JsValue::NULL,
        )
    };
    assert_eq!(code_of(AccountPublicKey::new(revoked())), "InvalidInput");
    assert_eq!(code_of(EncryptionPublicKey::new(revoked())), "InvalidInput");
    assert_eq!(code_of(AccountPublicKeys::new(revoked())), "InvalidInput");
    assert_eq!(
        code_of(AssetState::new(JsValue::from(1), revoked(), None)),
        "InvalidInput"
    );
    // An array whose `length` throws.
    let throwing_length = js(
        "return new Proxy([0, 0], { get(t, k) { if (k === 'length') throw new Error('length'); \
         return Reflect.get(t, k); } });",
        &JsValue::NULL,
    );
    assert_eq!(
        code_of(AssetState::new(JsValue::from(1), throwing_length, None)),
        "InvalidInput"
    );
}

/// The byte arguments that wasm-bindgen would copy with the argument's own `length` (`fromBytes`,
/// `setRoot`) are copied from the typed array's contents: a lying `length` is never read. A value
/// that isn't a `Uint8Array` (or, for `setRoot`, a hex string) is `InvalidInput`.
#[wasm_bindgen_test]
fn byte_arguments_ignore_a_lying_length() {
    let keys = public_keys();
    let acct = keys.account_public_key().to_bytes();
    let lying = |bytes: &[u8], length: u32| {
        js(
            &format!(
                "Object.defineProperty(x, 'length', {{ get: () => {} }}); return x;",
                length
            ),
            &u8a(bytes),
        )
    };
    for length in [0, 1, 1_000_000_000] {
        let key = AccountPublicKey::from_bytes_js(lying(&acct, length)).unwrap();
        assert_eq!(key.to_bytes(), acct);
    }
    assert_eq!(
        code_of(AccountPublicKey::from_bytes_js(JsValue::from_str("0x00"))),
        "InvalidInput"
    );
    assert_eq!(
        code_of(AccountPublicKey::from_bytes_js(js(
            "return [1, 2];",
            &JsValue::NULL
        ))),
        "InvalidInput"
    );
    let mut padded = acct.clone();
    padded.push(0);
    assert_eq!(
        code_of(AccountPublicKey::from_bytes_js(lying(&padded, 32))),
        "TrailingBytes"
    );

    let seed = MasterSeed::from_bytes_js(lying(&[7u8; 32], 0)).unwrap();
    assert!(seed.derive_account_keys(JsValue::from(0.0)).is_ok());
    assert_eq!(
        code_of(MasterSeed::from_bytes_js(JsValue::from(32))),
        "InvalidInput"
    );

    let path = AssetLeafPathAndRoot::from_hex(
        include_str!("fixtures/codec/AssetLeafPathAndRoot.hex").trim(),
    )
    .unwrap();
    let root = path.get_root().unwrap().to_bytes();
    let mut builder = AssetLeafPathBuilder::new(0, JsValue::from(2), JsValue::from(1)).unwrap();
    builder.set_root_js(lying(&root, 0)).unwrap();
    assert_eq!(
        code_of(builder.set_root_js(lying(&[1, 2, 3], 1_000_000_000))),
        "DecodeFailed"
    );
    assert_eq!(
        code_of(builder.set_root_js(JsValue::from(3))),
        "InvalidInput"
    );
    let mut builder = AccountLeafPathBuilder::new(0, JsValue::from(2), JsValue::from(1)).unwrap();
    assert_eq!(
        code_of(builder.set_root_js(lying(&[1, 2, 3], 0))),
        "DecodeFailed"
    );
    assert!(!builder.get_node_locations().is_empty());
}

/// `setRoot` decodes the root when it is called: trailing bytes are `TrailingBytes`, bytes that
/// don't decode `DecodeFailed`, and the builder stays usable.
#[wasm_bindgen_test]
fn set_root_decodes_eagerly() {
    let path = AssetLeafPathAndRoot::from_hex(
        include_str!("fixtures/codec/AssetLeafPathAndRoot.hex").trim(),
    )
    .unwrap();
    let root = path.get_root().unwrap().to_bytes();
    let mut builder = AssetLeafPathBuilder::new(0, JsValue::from(2), JsValue::from(1)).unwrap();
    let mut padded = root.clone();
    padded.push(0);
    assert_eq!(code_of(builder.set_root(&padded)), "TrailingBytes");
    assert_eq!(code_of(builder.set_root(&[1, 2, 3])), "DecodeFailed");
    assert!(builder.set_root(&root).is_ok());
    assert!(!builder.get_node_locations().is_empty());

    let mut builder = AccountLeafPathBuilder::new(0, JsValue::from(2), JsValue::from(1)).unwrap();
    assert_eq!(code_of(builder.set_root(&[1, 2, 3])), "DecodeFailed");
    assert!(!builder.get_node_locations().is_empty());
}

/// `setRoot` takes `BytesLike`, as `setLeaf` and `setNodeAtIndex` do: a `Uint8Array` or a hex
/// string with a `0x`, `0X` or no prefix. Anything else is `InvalidInput`.
#[wasm_bindgen_test]
fn set_root_accepts_bytes_like() {
    let path = AssetLeafPathAndRoot::from_hex(
        include_str!("fixtures/codec/AssetLeafPathAndRoot.hex").trim(),
    )
    .unwrap();
    let root = path.get_root().unwrap().to_bytes();
    let digits = hex::encode(&root);
    let mut asset = AssetLeafPathBuilder::new(0, JsValue::from(2), JsValue::from(1)).unwrap();
    for hex in [
        format!("0x{}", digits),
        format!("0X{}", digits.to_uppercase()),
        digits.clone(),
    ] {
        asset.set_root_js(JsValue::from_str(&hex)).unwrap();
    }
    asset.set_root_js(u8a(&root)).unwrap();
    assert_eq!(
        code_of(asset.set_root_js(JsValue::from_str(&format!("0x{}00", digits)))),
        "TrailingBytes"
    );
    let mut account = AccountLeafPathBuilder::new(0, JsValue::from(2), JsValue::from(1)).unwrap();
    assert_eq!(
        code_of(account.set_root_js(JsValue::from_str("0x010203"))),
        "DecodeFailed"
    );
    for builder_result in [
        asset.set_root_js(JsValue::from_str("0xzz")),
        asset.set_root_js(js("return [1, 2, 3];", &JsValue::NULL)),
        asset.set_root_js(array_buffer(&root)),
        asset.set_root_js(JsValue::TRUE),
        account.set_root_js(JsValue::from_str("0xzz")),
        account.set_root_js(JsValue::from(3)),
    ] {
        assert_eq!(code_of(builder_result), "InvalidInput");
    }
    assert!(!asset.get_node_locations().is_empty());
}

/// Asset keys given as a number array must hold bytes: integers from 0 to 255.
#[wasm_bindgen_test]
fn asset_keys_number_array_holds_bytes() {
    // The empty `AssetKeys`: two compact zeros.
    let ok = js("return [0, 0];", &JsValue::NULL);
    assert!(AssetState::new(JsValue::from(1), ok, None).is_ok());
    for body in [
        "return ['x', 0];",
        "return [256, 0];",
        "return [-1, 0];",
        "return [0.5, 0];",
        "return [0, null];",
        "return [0, true];",
        "return [0, '0'];",
        "const a = [0, 0]; delete a[1]; return a;",
    ] {
        let keys = js(body, &JsValue::NULL);
        assert_eq!(
            code_of(AssetState::new(JsValue::from(1), keys, None)),
            "InvalidInput",
            "{body}"
        );
    }
}

/// Every way of making an `AssetState` checks its keys as the key classes do: an identity or
/// off-curve key in `enc_keys` or `mediators` is `DecodeFailed`, from the object form, the bytes
/// form and `AssetState.fromBytes`.
#[wasm_bindgen_test]
fn asset_state_keys_reject_identity_and_off_curve() {
    let keys = public_keys();
    let acct = keys.account_public_key().to_bytes();
    let enc = keys.encryption_public_key().to_bytes();
    let message = |result: Result<AssetState, JsValue>| {
        let err: js_sys::Error = result.expect_err("must be rejected").dyn_into().unwrap();
        let code = js_sys::Reflect::get(&err, &"code".into()).unwrap();
        (code.as_string().unwrap(), String::from(err.message()))
    };
    let expected = |label: &str, field: &str, bad: &str| {
        (
            "DecodeFailed".to_string(),
            format!("Failed to decode {}: {}: {}", label, field, bad),
        )
    };
    let object = |enc_keys: &[&[u8]], mediators: &[&[u8]]| {
        let list = |keys: &[&[u8]]| {
            let array = js_sys::Array::new();
            for key in keys {
                array.push(&JsValue::from_str(&hex0x(key)));
            }
            array
        };
        let o = js_sys::Object::new();
        js_sys::Reflect::set(&o, &"enc_keys".into(), &list(enc_keys)).unwrap();
        js_sys::Reflect::set(&o, &"mediators".into(), &list(mediators)).unwrap();
        JsValue::from(o)
    };
    // The SCALE `AssetKeys`: a compact length and the keys, for each set.
    let encoded = |enc_keys: &[&[u8]], mediators: &[&[u8]]| {
        let mut bytes = vec![(enc_keys.len() as u8) << 2];
        enc_keys.iter().for_each(|k| bytes.extend_from_slice(k));
        bytes.push((mediators.len() as u8) << 2);
        mediators.iter().for_each(|k| bytes.extend_from_slice(k));
        bytes
    };
    // An `AssetState` encoding ends with its `AssetKeys`; the empty one is two bytes.
    let empty = AssetState::new(JsValue::from(1), u8a(&encoded(&[], &[])), None)
        .unwrap()
        .to_bytes();
    let state = |keys: Vec<u8>| [&empty[..empty.len() - 2], &keys[..]].concat();

    let identity = vec![0u8; 32];
    let off = off_curve();
    for (bad, text) in [
        (&identity, "the identity point is not a valid key"),
        (&off, "not a valid Pallas point"),
    ] {
        for (field, enc_keys, mediators) in [
            ("enc_keys", vec![&bad[..]], vec![&acct[..]]),
            ("mediators", vec![&enc[..]], vec![&bad[..]]),
        ] {
            assert_eq!(
                message(AssetState::new(
                    JsValue::from(1),
                    object(&enc_keys, &mediators),
                    None
                )),
                expected("asset keys from object", field, text),
            );
            let bytes = encoded(&enc_keys, &mediators);
            for input in [u8a(&bytes), array_buffer(&bytes)] {
                assert_eq!(
                    message(AssetState::new(JsValue::from(1), input, None)),
                    expected("asset keys from bytes", field, text),
                );
            }
            assert_eq!(
                message(AssetState::from_bytes(&state(bytes.clone()))),
                expected("asset state", field, text),
            );
            assert_eq!(
                message(AssetState::from_hex(&hex0x(&state(bytes)))),
                expected("asset state", field, text),
            );
        }
    }
    // Real keys are still accepted, from each path.
    let good = object(&[&enc], &[&acct]);
    assert_eq!(
        AssetState::new(JsValue::from(1), good, None)
            .unwrap()
            .mediator_count(),
        1
    );
    let bytes = encoded(&[&enc], &[&acct]);
    assert!(AssetState::new(JsValue::from(1), u8a(&bytes), None).is_ok());
    assert!(AssetState::from_bytes(&state(bytes)).is_ok());
}

/// The hex form of a single key with data after it keeps v0.1's error: `DecodeFailed`
/// `… from hex string: Hex decode error`, not `TrailingBytes` (DART's `from_str` reads it).
#[wasm_bindgen_test]
fn single_key_hex_with_trailing_data_keeps_v01_error() {
    let keys = public_keys();
    let message = |result: Result<(), JsValue>| {
        let err: js_sys::Error = result.expect_err("must be rejected").dyn_into().unwrap();
        let code = js_sys::Reflect::get(&err, &"code".into()).unwrap();
        (code.as_string().unwrap(), String::from(err.message()))
    };
    let padded = |hex: String| JsValue::from_str(&format!("{}00", hex));
    assert_eq!(
        message(AccountPublicKey::new(padded(keys.account_public_key().to_hex())).map(|_| ())),
        (
            "DecodeFailed".to_string(),
            "Failed to decode account public key from hex string: Hex decode error".to_string()
        )
    );
    assert_eq!(
        message(
            EncryptionPublicKey::new(padded(keys.encryption_public_key().to_hex())).map(|_| ())
        ),
        (
            "DecodeFailed".to_string(),
            "Failed to decode encryption public key from hex string: Hex decode error".to_string()
        )
    );
    assert_eq!(
        code_of(AccountPublicKeys::new(padded(keys.to_hex()))),
        "TrailingBytes"
    );
}

/// Each public key type's `toJson()` is JSON of its `0x` hex: a string for one key, and for
/// `AccountPublicKeys` an object of both, as `toJs()` gives them.
#[wasm_bindgen_test]
fn public_keys_to_json() {
    let keys = public_keys();
    let account = keys.account_public_key();
    let encryption = keys.encryption_public_key();
    let parse = |json: String| -> serde_json::Value { serde_json::from_str(&json).unwrap() };
    assert_eq!(
        parse(account.to_json().unwrap()),
        serde_json::json!(account.to_hex())
    );
    assert_eq!(
        parse(encryption.to_json().unwrap()),
        serde_json::json!(encryption.to_hex())
    );
    let both = parse(keys.to_json().unwrap());
    assert_eq!(
        both,
        serde_json::json!({
            "accountPublicKey": account.to_hex(),
            "encryptionPublicKey": encryption.to_hex(),
        })
    );
    let from_js = js_sys::JSON::stringify(&keys.to_js().unwrap())
        .unwrap()
        .as_string()
        .unwrap();
    assert_eq!(parse(from_js), both);
}
