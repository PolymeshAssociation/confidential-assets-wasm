//! The uniform byte and hex codecs (`toBytes`, `fromBytes`, `toHex`, `fromHex`) of every exported
//! type with a SCALE encoding, and strict byte parsing at the binding boundary.
//!
//! Values that need a ledger to build (paths, affirmation and settlement proofs) come from the
//! fixtures in `tests/fixtures/`, written by the native `dump_fixtures` test in
//! `src/test_support/fixtures.rs` (see there to regenerate them). Later wasm tests that need an
//! account path reuse `account_path.hex`, `issuer_state.hex` and `issuer_mnemonic.txt`.

use polymesh_dart_wasm::*;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_test::*;

const VALID_DID: &str = "0x0707070707070707070707070707070707070707070707070707070707070707";

/// A fixture file of `tests/fixtures/`, without its trailing newline.
macro_rules! fixture {
    ($name:literal) => {
        include_str!(concat!("fixtures/", $name)).trim()
    };
}

/// The `code` property of a thrown `DartWasmError`.
fn code(err: impl Into<JsValue>) -> String {
    let err = err.into();
    let err: js_sys::Error = err.dyn_into().expect("errors are Error objects");
    assert_eq!(String::from(err.name()), "DartWasmError");
    js_sys::Reflect::get(&err, &JsValue::from_str("code"))
        .unwrap()
        .as_string()
        .expect("code is a string")
}

fn did() -> DidLike {
    JsValue::from_str(VALID_DID).unchecked_into()
}

/// The issuer's account 0 keys, from `issuer_mnemonic.txt`.
fn issuer_keys() -> AccountKeys {
    MasterSeed::from_mnemonic(fixture!("issuer_mnemonic.txt").to_string(), None)
        .unwrap()
        .derive_account_keys(JsValue::from(0.0))
        .unwrap()
}

/// The issuer's state right after registering, from `issuer_state.hex`.
fn issuer_state() -> AccountAssetState {
    let bytes = hex::decode(&fixture!("issuer_state.hex")[2..]).unwrap();
    AccountAssetState::from_bytes(&bytes).unwrap()
}

fn account_path() -> AccountLeafPathAndRoot {
    AccountLeafPathAndRoot::from_hex(fixture!("account_path.hex")).unwrap()
}

fn settlement_proof() -> SettlementProof {
    SettlementProof::from_hex(fixture!("codec/SettlementProof.hex")).unwrap()
}

fn asset_path() -> AssetLeafPathAndRoot {
    AssetLeafPathAndRoot::from_hex(fixture!("codec/AssetLeafPathAndRoot.hex")).unwrap()
}

/// For one value of `$ty`: `fromBytes(toBytes(x))` and `fromHex(toHex(x))` give `x` back;
/// `toHex()` is `0x` + lowercase hex, and `fromHex` also takes `0X` or no prefix; and a trailing
/// `00` byte is `TrailingBytes`, from bytes and from hex.
macro_rules! roundtrip {
    ($name:ident, $ty:ident, $value:expr) => {
        #[wasm_bindgen_test]
        fn $name() {
            let x: $ty = $value;
            let bytes = x.to_bytes();
            assert!(!bytes.is_empty());
            assert_eq!($ty::from_bytes(&bytes).unwrap().to_bytes(), bytes);

            let hex = x.to_hex();
            assert!(hex.starts_with("0x"), "{}", hex);
            assert_eq!(hex, format!("0x{}", hex::encode(&bytes)));
            assert_eq!($ty::from_hex(&hex).unwrap().to_hex(), hex);
            let digits = &hex[2..];
            assert_eq!($ty::from_hex(digits).unwrap().to_bytes(), bytes);
            let upper = format!("0X{}", digits.to_uppercase());
            assert_eq!($ty::from_hex(&upper).unwrap().to_bytes(), bytes);

            let mut padded = bytes.clone();
            padded.push(0x00);
            assert_eq!(
                code($ty::from_bytes(&padded).err().unwrap()),
                "TrailingBytes"
            );
            assert_eq!(
                code($ty::from_hex(&format!("{}00", hex)).err().unwrap()),
                "TrailingBytes"
            );
            assert_eq!(code($ty::from_hex("0xzz").err().unwrap()), "InvalidInput");
        }
    };
}

roundtrip!(
    account_registration_proof,
    AccountRegistrationProof,
    issuer_keys().account_registration_proof(did()).unwrap()
);
roundtrip!(
    account_asset_registration_proof,
    AccountAssetRegistrationProof,
    issuer_keys()
        .account_asset_registration(JsValue::from(1), did(), JsValue::UNDEFINED)
        .unwrap()
        .proof()
);
roundtrip!(
    batched_account_asset_registration_proof,
    BatchedAccountAssetRegistrationProof,
    issuer_keys()
        .account_asset_registration(JsValue::from(1), did(), JsValue::UNDEFINED)
        .unwrap()
        .batched_proof()
);
roundtrip!(
    asset_minting_proof,
    AssetMintingProof,
    issuer_state()
        .asset_minting_proof(
            &issuer_keys(),
            &account_path(),
            did(),
            JsValue::from(10.0).unchecked_into()
        )
        .unwrap()
);
roundtrip!(
    sender_affirmation_proof,
    SenderAffirmationProof,
    SenderAffirmationProof::from_hex(fixture!("codec/SenderAffirmationProof.hex")).unwrap()
);
roundtrip!(
    receiver_affirmation_proof,
    ReceiverAffirmationProof,
    ReceiverAffirmationProof::from_hex(fixture!("codec/ReceiverAffirmationProof.hex")).unwrap()
);
roundtrip!(
    receiver_claim_proof,
    ReceiverClaimProof,
    ReceiverClaimProof::from_hex(fixture!("codec/ReceiverClaimProof.hex")).unwrap()
);
roundtrip!(
    sender_counter_update_proof,
    SenderCounterUpdateProof,
    SenderCounterUpdateProof::from_hex(fixture!("codec/SenderCounterUpdateProof.hex")).unwrap()
);
roundtrip!(
    sender_revert_affirmation_proof,
    SenderRevertAffirmationProof,
    SenderRevertAffirmationProof::from_hex(fixture!("codec/SenderRevertAffirmationProof.hex"))
        .unwrap()
);
roundtrip!(
    mediator_affirmation_proof,
    MediatorAffirmationProof,
    MediatorAffirmationProof::from_hex(fixture!("codec/MediatorAffirmationProof.hex")).unwrap()
);
roundtrip!(settlement_proof_codec, SettlementProof, settlement_proof());
roundtrip!(
    settlement_legs_encrypted,
    SettlementLegsEncrypted,
    settlement_proof().encrypted_legs()
);
roundtrip!(
    settlement_leg_encrypted,
    SettlementLegEncrypted,
    settlement_proof()
        .encrypted_legs()
        .get_leg(JsValue::from(0))
        .unwrap()
        .unwrap()
);
roundtrip!(
    asset_state,
    AssetState,
    AssetState::from_hex(fixture!("codec/AssetState.hex")).unwrap()
);
roundtrip!(
    account_public_keys,
    AccountPublicKeys,
    issuer_keys().public_keys()
);
roundtrip!(
    account_public_key,
    AccountPublicKey,
    issuer_keys().public_keys().account_public_key()
);
roundtrip!(
    encryption_public_key,
    EncryptionPublicKey,
    issuer_keys().public_keys().encryption_public_key()
);
roundtrip!(
    fee_account_leaf_path_and_root,
    FeeAccountLeafPathAndRoot,
    FeeAccountLeafPathAndRoot::from_hex(fixture!("codec/FeeAccountLeafPathAndRoot.hex")).unwrap()
);
roundtrip!(
    account_leaf_path_and_root,
    AccountLeafPathAndRoot,
    account_path()
);
roundtrip!(asset_leaf_path_and_root, AssetLeafPathAndRoot, asset_path());
roundtrip!(
    asset_leaf_path,
    AssetLeafPath,
    AssetLeafPath::from_hex(fixture!("codec/AssetLeafPath.hex")).unwrap()
);
roundtrip!(asset_tree_root, AssetTreeRoot, asset_path().root().unwrap());

/// The fixture settlement was proved against the asset tree root that the asset path fixture,
/// taken right after it, ends at.
#[wasm_bindgen_test]
fn settlement_proof_block_is_the_asset_path_block() {
    let proof: SettlementProof = settlement_proof();
    assert_eq!(proof.root_block(), asset_path().root_block());
}

/// `AssetLeafPathAndRoot.path()` is the asset path a `SettlementBuilder` takes, the one the path
/// and root holds: the fixture path, which was taken from the same `LeafPathAndRoot`. With
/// `root()` and `rootBlock()` it builds a settlement from one `getLeafPathAndRoot` read, at one
/// block, now that `AssetCurveTree.getRoot` and `getLeafPath` are gone.
#[wasm_bindgen_test]
fn asset_path_and_root_gives_its_path() {
    let path_and_root = asset_path();
    assert_eq!(
        path_and_root.path().to_hex(),
        fixture!("codec/AssetLeafPath.hex")
    );
    let memo: TextOrBytes = JsValue::from_str("memo").unchecked_into();
    let mut builder = SettlementBuilder::new(
        memo,
        JsValue::from(path_and_root.root_block()),
        &path_and_root.root().unwrap(),
    )
    .unwrap();
    builder
        .add_asset_path(JsValue::from(0), &path_and_root.path())
        .unwrap();
}

/// Every `*LeafPathAndRoot` gives the block of its root as `rootBlock()`, the name
/// `SettlementProof` and the account proofs use: the fee account fixture's tree is at block 1.
#[wasm_bindgen_test]
fn fee_account_path_and_root_gives_its_root_block() {
    let path = FeeAccountLeafPathAndRoot::from_hex(fixture!("codec/FeeAccountLeafPathAndRoot.hex"))
        .unwrap();
    assert_eq!(path.root_block(), 1);
}

/// `SettlementLegEncrypted.fromBareHex` takes the payload without its SCALE length prefix.
#[wasm_bindgen_test]
fn settlement_leg_encrypted_from_bare_hex() {
    let leg = settlement_proof()
        .encrypted_legs()
        .get_leg(JsValue::from(0))
        .unwrap()
        .unwrap();
    let bytes = leg.to_bytes();
    let bare = SettlementLegEncrypted::from_bare_hex(&leg.to_hex()).err();
    assert!(bare.is_some(), "the prefixed hex is not a bare payload");
    // Strip the compact length prefix: the payload is long, so it is 2 or 4 bytes.
    let prefix = match bytes[0] & 0b11 {
        0b00 => 1,
        0b01 => 2,
        _ => 4,
    };
    let from_bare = SettlementLegEncrypted::from_bare_hex(&hex::encode(&bytes[prefix..])).unwrap();
    assert_eq!(from_bare.to_bytes(), bytes);
}

/// B3: `AccountLeafPathAndRoot.fromBytes` returns an `AccountLeafPathAndRoot` (v0.1 returned a
/// `FeeAccountLeafPathAndRoot`), usable for proofs against the account tree.
#[wasm_bindgen_test]
fn account_path_from_bytes_returns_account_type() {
    let bytes = hex::decode(&fixture!("account_path.hex")[2..]).unwrap();
    let path: AccountLeafPathAndRoot = AccountLeafPathAndRoot::from_bytes(&bytes).unwrap();
    let mut state = issuer_state();
    let proof = state
        .asset_minting_proof(
            &issuer_keys(),
            &path,
            did(),
            JsValue::from(js_sys::BigInt::from(10u64)).unchecked_into(),
        )
        .unwrap();
    // The proof names the block of the path's root, by the same name.
    assert_eq!(proof.root_block(), path.root_block());
    assert!(state.has_pending_state());
}

/// B5 (fixed in PR 2; kept as a regression test): an index equal to the number of node locations
/// is `InvalidInput`, and the builder stays usable.
#[wasm_bindgen_test]
fn set_node_at_index_out_of_range_errors() {
    let mut builder =
        AssetLeafPathBuilder::new(JsValue::from(0u64), JsValue::from(2), JsValue::from(1)).unwrap();
    let len = builder.node_locations().len();
    assert!(len > 0);
    let node = || Some(JsValue::from(js_sys::Uint8Array::from(&[1u8, 2, 3][..])));
    assert_eq!(
        code(
            builder
                .set_node_at_index(JsValue::from(len), node())
                .err()
                .unwrap()
        ),
        "InvalidInput"
    );
    // Still usable: the last valid index is checked (and fails only on the bytes), and a node
    // can be removed.
    assert_eq!(
        code(
            builder
                .set_node_at_index(JsValue::from(len - 1), node())
                .err()
                .unwrap()
        ),
        "DecodeFailed"
    );
    assert!(builder.set_node_at_index(JsValue::from(0), None).is_ok());
    assert_eq!(builder.node_locations().len(), len);
}

/// Values that aren't bytes, which `new Uint8Array(value)` would coerce (a number `n` to `n` zero
/// bytes, an array of numbers to its bytes, `true` to one zero byte).
fn not_bytes() -> Vec<JsValue> {
    let array = js_sys::Array::new();
    for _ in 0..32 {
        array.push(&JsValue::from(0.0));
    }
    vec![JsValue::from(32.0), array.into(), JsValue::TRUE]
}

#[wasm_bindgen_test]
fn leaf_path_builder_setters_reject_non_bytes() {
    let mut asset =
        AssetLeafPathBuilder::new(JsValue::from(0u64), JsValue::from(2), JsValue::from(1)).unwrap();
    let mut account =
        AccountLeafPathBuilder::new(JsValue::from(0u64), JsValue::from(2), JsValue::from(1))
            .unwrap();
    for v in not_bytes() {
        assert_eq!(
            code(
                asset
                    .set_leaf(JsValue::from(0u64), Some(v.clone()))
                    .err()
                    .unwrap()
            ),
            "InvalidInput"
        );
        assert_eq!(
            code(
                asset
                    .set_node_at_index(JsValue::from(0), Some(v.clone()))
                    .err()
                    .unwrap()
            ),
            "InvalidInput"
        );
        assert_eq!(
            code(
                account
                    .set_leaf(JsValue::from(0u64), Some(v.clone()))
                    .err()
                    .unwrap()
            ),
            "InvalidInput"
        );
        assert_eq!(
            code(
                account
                    .set_node_at_index(JsValue::from(0), Some(v))
                    .err()
                    .unwrap()
            ),
            "InvalidInput"
        );
    }
}

/// A leaf or node with data after it is `TrailingBytes`.
#[wasm_bindgen_test]
fn leaf_path_builder_setters_reject_trailing_bytes() {
    let path = asset_path();
    let path_bytes = path.to_bytes();
    // An `AssetLeafPathAndRoot` starts with its 32-byte leaf.
    let mut leaf = path_bytes[..32].to_vec();
    let mut builder =
        AssetLeafPathBuilder::new(JsValue::from(0u64), JsValue::from(2), JsValue::from(1)).unwrap();
    let as_js = |b: &[u8]| Some(JsValue::from(js_sys::Uint8Array::from(b)));
    assert!(builder.set_leaf(JsValue::from(0u64), as_js(&leaf)).is_ok());
    leaf.push(0x00);
    assert_eq!(
        code(
            builder
                .set_leaf(JsValue::from(0u64), as_js(&leaf))
                .err()
                .unwrap()
        ),
        "TrailingBytes"
    );
}

#[wasm_bindgen_test]
fn public_key_constructors_reject_non_bytes() {
    for v in not_bytes() {
        assert_eq!(
            code(AccountPublicKey::new(v.clone()).err().unwrap()),
            "InvalidInput"
        );
        assert_eq!(
            code(EncryptionPublicKey::new(v.clone()).err().unwrap()),
            "InvalidInput"
        );
        assert_eq!(
            code(AccountPublicKeys::new(v).err().unwrap()),
            "InvalidInput"
        );
    }
    // A `Uint8Array` still works.
    let keys = issuer_keys().public_keys();
    let bytes = js_sys::Uint8Array::from(&keys.to_bytes()[..]);
    let parsed = AccountPublicKeys::new(bytes.into()).unwrap();
    assert_eq!(parsed.to_bytes(), keys.to_bytes());
    let acct = keys.account_public_key().to_bytes();
    let parsed = AccountPublicKey::new(js_sys::Uint8Array::from(&acct[..]).into()).unwrap();
    assert_eq!(parsed.to_bytes(), acct);
    let enc = keys.encryption_public_key().to_bytes();
    let parsed = EncryptionPublicKey::new(js_sys::Uint8Array::from(&enc[..]).into()).unwrap();
    assert_eq!(parsed.to_bytes(), enc);
}

/// C1: an `ArrayBuffer` argument is read, never written. On every path that takes one (the key
/// constructors, the `AccountPublicKeys` object-form fields, `affirmationKey` on both
/// leg types and `new AssetState`), the caller's buffer holds the same bytes afterwards.
#[wasm_bindgen_test]
fn array_buffer_arguments_are_left_unchanged() {
    let keys = issuer_keys();
    let public = keys.public_keys();
    let acct = public.account_public_key().to_bytes();
    let enc = public.encryption_public_key().to_bytes();
    let both = public.to_bytes();
    // `AssetKeys { enc_keys: [enc], mediators: [acct] }`.
    let asset_keys = [&[4u8][..], &enc, &[4u8][..], &acct].concat();
    let unchanged = |bytes: &[u8], what: &str, use_buffer: &dyn Fn(JsValue)| {
        let buffer = js_sys::Uint8Array::from(bytes).buffer();
        use_buffer(buffer.clone().into());
        assert_eq!(js_sys::Uint8Array::new(&buffer).to_vec(), bytes, "{what}");
    };
    let object = |account: JsValue, encryption: JsValue| {
        let o = js_sys::Object::new();
        js_sys::Reflect::set(&o, &"accountPublicKey".into(), &account).unwrap();
        js_sys::Reflect::set(&o, &"encryptionPublicKey".into(), &encryption).unwrap();
        JsValue::from(o)
    };
    let acct_hex = JsValue::from_str(&public.account_public_key().to_hex());
    let enc_hex = JsValue::from_str(&public.encryption_public_key().to_hex());

    unchanged(&acct, "new AccountPublicKey", &|b| {
        AccountPublicKey::new(b).unwrap();
    });
    unchanged(&enc, "new EncryptionPublicKey", &|b| {
        EncryptionPublicKey::new(b).unwrap();
    });
    unchanged(&both, "new AccountPublicKeys", &|b| {
        AccountPublicKeys::new(b).unwrap();
    });
    unchanged(&acct, "object form accountPublicKey", &|b| {
        AccountPublicKeys::new(object(b, enc_hex.clone())).unwrap();
    });
    unchanged(&enc, "object form encryptionPublicKey", &|b| {
        AccountPublicKeys::new(object(acct_hex.clone(), b)).unwrap();
    });
    let legs = settlement_proof().encrypted_legs();
    let leg = legs.get_leg(JsValue::from(0)).unwrap().unwrap();
    let pair = keys.encryption_key_pair();
    let options = |b: JsValue| {
        let options = js_sys::Object::new();
        js_sys::Reflect::set(&options, &"affirmationKey".into(), &b).unwrap();
        Some(JsValue::from(options))
    };
    unchanged(&acct, "SettlementLegsEncrypted affirmationKey", &|b| {
        legs.try_decrypt_as_mediator_or_auditor(&pair, options(b))
            .unwrap();
    });
    unchanged(&acct, "SettlementLegEncrypted affirmationKey", &|b| {
        leg.try_decrypt_as_mediator_or_auditor(&pair, options(b))
            .unwrap();
    });
    unchanged(&asset_keys, "new AssetState", &|b| {
        AssetState::new(JsValue::from(1), b, None).unwrap();
    });
}

/// `fromHex` and the other exported string arguments read a `JsValue`, never wasm-bindgen's
/// string glue, which traps on a non-string: a number or an object is `InvalidInput`.
#[wasm_bindgen_test]
fn string_arguments_reject_non_strings() {
    let not_strings = || {
        let length = js_sys::Object::new();
        js_sys::Reflect::set(&length, &"length".into(), &JsValue::from(2f64.powi(31))).unwrap();
        vec![
            JsValue::from(5.0),
            js_sys::Object::new().into(),
            length.into(),
        ]
    };
    for v in not_strings() {
        let message = |r: Result<(), JsValue>| {
            let err = r.expect_err("must be rejected");
            assert_eq!(code(err.clone()), "InvalidInput");
            String::from(err.unchecked_into::<js_sys::Error>().message())
        };
        assert_eq!(
            message(AssetTreeRoot::from_hex_js(v.clone()).map(|_| ())),
            "Invalid hex: expected a string"
        );
        message(AccountPublicKey::from_hex_js(v.clone()).map(|_| ()));
        message(SettlementLegEncrypted::from_bare_hex_js(v.clone()).map(|_| ()));
        // Each message names the JS parameter.
        assert_eq!(
            message(AccountKeys::from_secret_key_hex_js(v.clone()).map(|_| ())),
            "Invalid secretKeyHex: expected a string"
        );
        assert_eq!(
            message(MasterSeed::from_mnemonic_js(v.clone(), None).map(|_| ())),
            "Invalid mnemonic: expected a string"
        );
        message(decrypt_key_file_js(v.clone(), JsValue::from_str("pw")).map(|_| ()));
        message(decrypt_key_file_js(JsValue::from_str("{}"), v.clone()).map(|_| ()));
    }
    // A string still works.
    let path = asset_path();
    let root = path.root().unwrap();
    assert_eq!(
        AssetTreeRoot::from_hex_js(JsValue::from_str(&root.to_hex()))
            .unwrap()
            .to_hex(),
        root.to_hex()
    );
}

/// A leaf path fixture of `tests/fixtures/leaf_path/`, written by the native
/// `dump_leaf_path_fixtures` test: what a host reads from the chain to build one leaf's path (the
/// leaves and inner nodes the builder asks for, in its order, and the root), and the path the
/// tree itself gives for that leaf.
fn leaf_path_fixture(json: &str) -> serde_json::Value {
    serde_json::from_str(json).unwrap()
}

/// A fixture's hex string as `BytesLike`, or `None` for `null` (a slot the tree has no value in).
fn hex_or_none(value: &serde_json::Value) -> Option<JsValue> {
    if value.is_null() {
        None
    } else {
        Some(JsValue::from_str(value.as_str().expect("a hex string")))
    }
}

/// Fills `$builder` from the fixture `$f` as a host fills it from the chain, after checking the
/// leaves and nodes it asks for: `leafIndices()` is the fixture's leaves, `minLeafIndex()`
/// and `maxLeafIndex()` their range (exclusive), and `nodeLocations()` one per fixture node.
macro_rules! fill_leaf_path_builder {
    ($builder:expr, $f:expr) => {{
        let builder = &mut $builder;
        let f = &$f;
        assert_eq!(builder.l(), 64);
        assert_eq!(builder.m(), 1);
        let indices = builder.leaf_indices();
        let expected: Vec<u64> = f["leafIndices"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i.as_u64().unwrap())
            .collect();
        assert_eq!(indices, expected);
        assert_eq!(builder.min_leaf_index(), *indices.iter().min().unwrap());
        // The maximum is exclusive: one past the largest index.
        assert_eq!(builder.max_leaf_index(), *indices.iter().max().unwrap() + 1);
        let leaf_index = f["leafIndex"].as_u64().unwrap();
        assert!(builder.min_leaf_index() <= leaf_index);
        assert!(leaf_index < builder.max_leaf_index());

        let leaves = f["leaves"].as_array().unwrap();
        assert_eq!(leaves.len(), indices.len());
        for (index, leaf) in indices.iter().zip(leaves) {
            builder
                .set_leaf(JsValue::from(*index), hex_or_none(leaf))
                .unwrap();
        }
        let nodes = f["nodes"].as_array().unwrap();
        assert_eq!(nodes.len(), builder.node_locations().len());
        for (k, node) in nodes.iter().enumerate() {
            builder
                .set_node_at_index(JsValue::from(k as u32), hex_or_none(node))
                .unwrap();
        }
        builder
            .set_root_js(JsValue::from_str(f["root"].as_str().unwrap()))
            .unwrap();
    }};
}

/// A host that fills an `AssetLeafPathBuilder` with what the chain holds builds the path the tree
/// itself gives, with or without the root.
#[wasm_bindgen_test]
fn asset_leaf_path_builder_builds_the_tree_path() {
    let f = leaf_path_fixture(fixture!("leaf_path/asset.json"));
    let mut builder = AssetLeafPathBuilder::new(
        JsValue::from(f["leafIndex"].as_u64().unwrap()),
        JsValue::from(f["height"].as_u64().unwrap() as u32),
        JsValue::from(f["blockNumber"].as_u64().unwrap() as u32),
    )
    .unwrap();
    fill_leaf_path_builder!(builder, f);
    let path = builder.build_leaf_path_with_root().unwrap();
    assert_eq!(path.to_hex(), f["pathAndRoot"].as_str().unwrap());
    assert_eq!(path.root_block() as u64, f["blockNumber"].as_u64().unwrap());
    assert_eq!(path.path().to_hex(), f["path"].as_str().unwrap());
    let path = builder.build_leaf_path().unwrap();
    assert_eq!(path.to_hex(), f["path"].as_str().unwrap());
}

/// The same for an `AccountLeafPathBuilder`, which builds only the path with its root.
#[wasm_bindgen_test]
fn account_leaf_path_builder_builds_the_tree_path() {
    let f = leaf_path_fixture(fixture!("leaf_path/account.json"));
    let mut builder = AccountLeafPathBuilder::new(
        JsValue::from(f["leafIndex"].as_u64().unwrap()),
        JsValue::from(f["height"].as_u64().unwrap() as u32),
        JsValue::from(f["blockNumber"].as_u64().unwrap() as u32),
    )
    .unwrap();
    fill_leaf_path_builder!(builder, f);
    let path = builder.build_leaf_path_with_root().unwrap();
    assert_eq!(path.to_hex(), f["pathAndRoot"].as_str().unwrap());
    assert_eq!(path.root_block() as u64, f["blockNumber"].as_u64().unwrap());
}

/// An `AccountAssetRegistration` gives its proof two ways, both the same proof:
/// `batchedProof().toBytes()` is a SCALE vector holding `proof().toBytes()` (compact length 1,
/// then the proof). The byte getters `getProofBytes()`/`getBatchedProofBytes()` are gone: the
/// proof objects' own `toBytes()` gives the same bytes.
#[wasm_bindgen_test]
fn account_asset_registration_gives_one_proof() {
    let registration: AccountAssetRegistration = issuer_keys()
        .account_asset_registration(JsValue::from(1), did(), JsValue::UNDEFINED)
        .unwrap();
    let proof = registration.proof().to_bytes();
    let batched = registration.batched_proof().to_bytes();
    assert_eq!(batched, [&[4u8][..], &proof].concat());
}

/// `AssetState`'s counts and JSON: the codec fixture's asset has one auditor and one mediator, so
/// two encryption keys (`encryptionKeyCount()` counts the mediator's too) and one mediator
/// account key; `toJson()` gives its ID, frozen flag and keys, each key as `0x` hex.
#[wasm_bindgen_test]
fn asset_state_counts_and_json() {
    let asset = AssetState::from_hex(fixture!("codec/AssetState.hex")).unwrap();
    assert_eq!(asset.encryption_key_count(), 2);
    assert_eq!(asset.mediator_count(), 1);
    let json: serde_json::Value = serde_json::from_str(&asset.to_json().unwrap()).unwrap();
    assert_eq!(json["asset_id"], 0);
    assert_eq!(json["frozen"], false);
    let enc_keys = json["keys"]["enc_keys"].as_array().unwrap();
    let mediators = json["keys"]["mediators"].as_array().unwrap();
    assert_eq!(enc_keys.len(), 2);
    assert_eq!(mediators.len(), 1);
    for key in enc_keys.iter().chain(mediators) {
        let key = key.as_str().unwrap();
        assert!(key.starts_with("0x") && key.len() == 66, "{key}");
    }
}

/// `SettlementLegs.legCount()` counts the decrypted legs: the codec fixture's settlement has one
/// leg, which its sender (the issuer) decrypts.
#[wasm_bindgen_test]
fn decrypted_settlement_legs_count() {
    let legs = settlement_proof().encrypted_legs();
    assert_eq!(legs.leg_count(), 1);
    let decrypted: SettlementLegs = legs.try_decrypt(&issuer_keys()).unwrap();
    assert_eq!(decrypted.leg_count(), 1);
    assert!(decrypted.get_leg(JsValue::from(0)).unwrap().is_some());
}
