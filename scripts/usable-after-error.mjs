// Node.js checks against the built package (`pkg-node`, from `./build.sh` or
// `wasm-pack build --release --target nodejs --out-dir pkg-node`):
//
// - an object stays usable after one of its methods throws a `DartWasmError` part-way through,
//   including when an argument's getter throws;
// - `MasterSeed.clear()`, `AccountKeys.clear()` and `EncryptionKeyPair.clear()` consume the
//   object, so using it afterwards throws;
// - the methods wasm-bindgen generates in JS only: `toJSON()` and `toString()` of the inspectable
//   `LegBuilder` and `SettlementLeg` (`toString()` throws a `TypeError`, since `JSON.stringify`
//   can't serialize their `bigint` amount), and `init()`, which the module runs on load and which
//   does nothing when called again.
//
// Run with `npm run test:js`.

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);
const dart = require('../pkg-node/polymesh_dart_wasm.js');

const MNEMONIC =
    'abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about';
const DID = '0x' + '07'.repeat(32);

/** A codec fixture of `tests/fixtures/codec/`, as hex. */
function fixture(name) {
    return readFileSync(new URL(`../tests/fixtures/codec/${name}.hex`, import.meta.url), 'utf8').trim();
}

/** A revoked Proxy: `Array.isArray`, `instanceof` and every property read on it throw. */
function revokedProxy() {
    const { proxy, revoke } = Proxy.revocable({}, {});
    revoke();
    return proxy;
}

/** `bytes` with its own `length` property returning `length`. */
function lyingLength(bytes, length) {
    Object.defineProperty(bytes, 'length', { get: () => length });
    return bytes;
}

/** Runs `f`, which must throw a `DartWasmError` with `code`, and returns the error. */
function throwsDart(f, code) {
    let thrown;
    try {
        f();
    } catch (e) {
        thrown = e;
    }
    assert.ok(thrown instanceof Error, `expected a thrown Error, got ${thrown}`);
    assert.equal(thrown.name, 'DartWasmError');
    assert.equal(thrown.code, code, thrown.message);
    return thrown;
}

let failures = 0;
function check(name, f) {
    try {
        f();
        console.log(`ok - ${name}`);
    } catch (e) {
        failures++;
        console.log(`not ok - ${name}\n${e?.stack ?? e}`);
    }
}

check('a &self method that throws leaves the object usable', () => {
    const keys = dart.MasterSeed.fromMnemonic(MNEMONIC).deriveAccountKeys(0);
    // The DID is parsed after the call has borrowed `keys`.
    throwsDart(() => keys.registerAccountAssetProof(1, 32), 'InvalidInput');
    throwsDart(() => keys.registerAccountAssetProof(1, '0x1234'), 'InvalidInput');
    throwsDart(() => keys.registerAccountAssetProof(1, DID, 65536), 'InvalidInput');
    throwsDart(() => keys.deriveAccountAssetState(1, DID, -1), 'InvalidInput');
    assert.equal(keys.deriveAccountAssetState(1, DID).leafIndex(), undefined);
    const derived = keys.deriveAccountAssetState(1, DID);
    throwsDart(() => derived.upcomingNullifiers(0), 'InvalidInput');
    throwsDart(() => derived.upcomingNullifiers('5'), 'InvalidInput');
    const upcoming = derived.upcomingNullifiers(3);
    assert.equal(upcoming.length, 3);
    assert.equal(upcoming[0], derived.nullifier());
    throwsDart(() => dart.nullifierPrefix('0x1234'), 'DecodeFailed');
    throwsDart(() => dart.nullifierPrefix(42), 'InvalidInput');
    assert.equal(dart.nullifierPrefix(upcoming[0]), parseInt(upcoming[0].slice(2, 6), 16));
    const registration = keys.registerAccountAssetProof(1, DID);
    const state = registration.getAccountAssetState();
    assert.equal(typeof state.balance(), 'bigint');
    assert.equal(state.balance(), 0n);
});

check('a &mut self method that throws leaves the object usable', () => {
    const builder = new dart.AssetLeafPathBuilder(0n, 2, 1);
    const locations = builder.getNodeLocations().length;
    // `setLeaf` borrows the builder mutably, then fails to decode the leaf.
    throwsDart(() => builder.setLeaf(0n, new Uint8Array([1, 2, 3])), 'DecodeFailed');
    throwsDart(() => builder.setNodeAtIndex(locations, new Uint8Array([1])), 'InvalidInput');
    // Still usable: the mutable borrow was released.
    assert.equal(builder.getNodeLocations().length, locations);
    builder.setLeaf(0n, undefined);
    throwsDart(() => builder.setLeaf(0n, new Uint8Array([1, 2, 3])), 'DecodeFailed');
    builder.free();

    // `applyObservedTransition` borrows the state mutably, then rejects the update.
    const keys = dart.MasterSeed.fromMnemonic(MNEMONIC).deriveAccountKeys(0);
    const state = keys.deriveAccountAssetState(1, DID);
    const before = state.toBytes();
    const update = { kind: 'ReceiverAffirmation', newCommitment: state.commitment(), leafIndex: 1n };
    throwsDart(() => state.applyObservedTransition(update), 'CommitmentMismatch');
    throwsDart(() => state.applyObservedTransition({ ...update, leafIndex: 1 }), 'InvalidInput');
    throwsDart(() => state.applyObservedTransition({ ...update, kind: 'Mint' }), 'UnknownTransitionKind');
    // Still usable, and unchanged.
    assert.deepEqual(state.toBytes(), before);
    assert.equal(state.leafIndex(), undefined);
});

check('an argument whose getter throws leaves the builder usable', () => {
    const builder = new dart.AssetLeafPathBuilder(0n, 2, 1);
    const locations = builder.getNodeLocations().length;
    const throwingLength = { get length() { throw new Error('length getter'); } };
    throwsDart(() => builder.setLeaf(0n, throwingLength), 'InvalidInput');
    throwsDart(() => builder.setNodeAtIndex(0, throwingLength), 'InvalidInput');
    // A real Uint8Array with its own throwing `length`: its contents are read, not the getter.
    const bytes = new Uint8Array([1, 2, 3]);
    Object.defineProperty(bytes, 'length', { get() { throw new Error('length getter'); } });
    throwsDart(() => builder.setLeaf(0n, bytes), 'DecodeFailed');
    throwsDart(() => builder.setNodeAtIndex(0, bytes), 'DecodeFailed');
    // A Proxy whose `getPrototypeOf` trap throws, so `instanceof` throws.
    const trap = new Proxy(new Uint8Array(3), {
        getPrototypeOf() { throw new Error('trap'); },
    });
    throwsDart(() => builder.setLeaf(0n, trap), 'InvalidInput');
    // `setRoot` decodes eagerly.
    throwsDart(() => builder.setRoot(new Uint8Array([1, 2, 3])), 'DecodeFailed');
    // Still usable: the mutable borrow was released.
    assert.equal(builder.getNodeLocations().length, locations);
    builder.setLeaf(0n, undefined);
    builder.setNodeAtIndex(0, null);
    builder.free();
});

check('a key argument whose getter throws leaves the key usable', () => {
    const publicKeys = dart.MasterSeed.fromMnemonic(MNEMONIC).deriveAccountKeys(0).publicKeys();
    const key = publicKeys.accountPublicKey();
    const hex = key.toHex();
    for (const Key of [dart.AccountPublicKey, dart.EncryptionPublicKey, dart.AccountPublicKeys]) {
        // Any other object is read by `AccountPublicKeys` as its object form, missing its fields.
        const other = Key === dart.AccountPublicKeys ? 'DecodeFailed' : 'InvalidInput';
        throwsDart(() => new Key({ get toU8a() { throw new Error('toU8a getter'); } }), 'InvalidInput');
        throwsDart(() => new Key({ toU8a() { throw new Error('toU8a'); } }), 'InvalidInput');
        throwsDart(() => new Key({ get toBytes() { throw new Error('toBytes getter'); } }), other);
        throwsDart(() => new Key({ get length() { throw new Error('length getter'); } }), other);
        throwsDart(
            () => new Key(new Proxy({}, { getPrototypeOf() { throw new Error('trap'); } })),
            'InvalidInput',
        );
        throwsDart(() => new Key(revokedProxy()), 'InvalidInput');
    }
    // An instance is read with the class's own `toBytes`, and stays usable.
    Object.defineProperty(key, 'toBytes', { get() { throw new Error('toBytes getter'); } });
    assert.equal(new dart.AccountPublicKey(key).toHex(), hex);
    assert.equal(key.toHex(), hex);
    // B7: a key of another class is rejected.
    throwsDart(() => new dart.AccountPublicKey(publicKeys.encryptionPublicKey()), 'InvalidInput');
    throwsDart(() => new dart.AccountPublicKey(publicKeys), 'InvalidInput');
    assert.equal(publicKeys.accountPublicKey().toHex(), hex);
});

check('a revoked Proxy as affirmationKey leaves the legs usable and freeable', () => {
    const legs = dart.SettlementProof.fromHex(fixture('SettlementProof')).getEncryptedLegs();
    const enc = dart.MasterSeed.fromMnemonic(MNEMONIC).deriveAccountKeys(0).encryptionKeyPair();
    const thrown = throwsDart(() => legs.tryDecryptAsMediatorOrAuditor(enc, { affirmationKey: revokedProxy() }), 'InvalidInput');
    assert.match(thrown.message, /^Invalid affirmationKey: /);
    // The `&self` borrow was released: the legs are usable, and can be freed.
    legs.tryDecryptAsMediatorOrAuditor(enc);
    legs.free();
    throwsDart(() => new dart.AssetState(1, revokedProxy()), 'InvalidInput');
});

check('a Uint8Array with a lying length is copied by its contents, not its length', () => {
    const publicKeys = dart.MasterSeed.fromMnemonic(MNEMONIC).deriveAccountKeys(0).publicKeys();
    const key = publicKeys.accountPublicKey().toBytes();
    // wasm-bindgen's own `&[u8]` copy would allocate `length` bytes and then write all of them,
    // overwriting the linear memory after the allocation.
    const big = new Uint8Array(1_200_000);
    big.set(key);
    throwsDart(() => dart.AccountPublicKey.fromBytes(lyingLength(big, 0)), 'TrailingBytes');
    assert.deepEqual(dart.AccountPublicKey.fromBytes(lyingLength(key.slice(), 1e9)).toBytes(), key);
    throwsDart(() => dart.AccountPublicKeys.fromBytes(lyingLength(new Uint8Array(1_200_000), 0)), 'TrailingBytes');
    throwsDart(() => dart.AccountAssetState.fromBytes(lyingLength(new Uint8Array(1_200_000), 0)), 'UnsupportedStateVersion');
    const seed = dart.MasterSeed.fromBytes(lyingLength(new Uint8Array(1_200_000).fill(7), 0));
    seed.deriveAccountKeys(0);

    const root = dart.AssetLeafPathAndRoot.fromHex(fixture('AssetLeafPathAndRoot')).getRoot().toBytes();
    for (const Builder of [dart.AssetLeafPathBuilder, dart.AccountLeafPathBuilder]) {
        const builder = new Builder(0n, 2, 1);
        throwsDart(() => builder.setRoot(lyingLength(new Uint8Array(1_200_000), 0)), 'TrailingBytes');
        if (Builder === dart.AssetLeafPathBuilder) {
            builder.setRoot(lyingLength(root.slice(), 1e9));
            // `setRoot` also takes hex, as `setLeaf` does.
            builder.setRoot(Buffer.from(root).toString('hex'));
            throwsDart(() => builder.setRoot([1, 2, 3]), 'InvalidInput');
        }
        assert.ok(builder.getNodeLocations().length > 0);
        builder.free();
    }
    // The instance is intact: later calls still work.
    const again = dart.MasterSeed.fromMnemonic(MNEMONIC).deriveAccountKeys(0).publicKeys();
    assert.deepEqual(again.toBytes(), publicKeys.toBytes());
    assert.deepEqual(new dart.AccountPublicKey(key).toBytes(), key);
});

check('an ArrayBuffer argument is left unchanged', () => {
    const keys = dart.MasterSeed.fromMnemonic(MNEMONIC).deriveAccountKeys(0);
    const publicKeys = keys.publicKeys();
    const acct = publicKeys.accountPublicKey().toBytes();
    const enc = publicKeys.encryptionPublicKey().toBytes();
    const both = publicKeys.toBytes();
    // `AssetKeys { enc_keys: [enc], mediators: [acct] }`.
    const assetKeys = Uint8Array.from([4, ...enc, 4, ...acct]);
    /** Calls `use(buffer)` with a fresh `ArrayBuffer` of `bytes`, then checks it still holds them. */
    const unchanged = (bytes, what, use) => {
        const buffer = bytes.slice().buffer;
        use(buffer);
        assert.deepEqual(new Uint8Array(buffer), bytes, what);
    };
    unchanged(acct, 'new AccountPublicKey', (b) => new dart.AccountPublicKey(b));
    unchanged(acct, 'AccountPublicKey.fromJs', (b) => dart.AccountPublicKey.fromJs(b));
    unchanged(enc, 'new EncryptionPublicKey', (b) => new dart.EncryptionPublicKey(b));
    unchanged(enc, 'EncryptionPublicKey.fromJs', (b) => dart.EncryptionPublicKey.fromJs(b));
    unchanged(both, 'new AccountPublicKeys', (b) => new dart.AccountPublicKeys(b));
    unchanged(both, 'AccountPublicKeys.fromJs', (b) => dart.AccountPublicKeys.fromJs(b));
    unchanged(acct, 'object form accountPublicKey', (b) =>
        new dart.AccountPublicKeys({ accountPublicKey: b, encryptionPublicKey: enc }));
    unchanged(enc, 'object form encryptionPublicKey', (b) =>
        new dart.AccountPublicKeys({ accountPublicKey: acct, encryptionPublicKey: b }));
    const legs = dart.SettlementProof.fromHex(fixture('SettlementProof')).getEncryptedLegs();
    const pair = keys.encryptionKeyPair();
    unchanged(acct, 'SettlementLegsEncrypted affirmationKey', (b) =>
        legs.tryDecryptAsMediatorOrAuditor(pair, { affirmationKey: b }));
    unchanged(acct, 'SettlementLegEncrypted affirmationKey', (b) =>
        legs.getLeg(0).tryDecryptAsMediatorOrAuditor(pair, { affirmationKey: b }));
    unchanged(assetKeys, 'new AssetState', (b) => new dart.AssetState(1, b));
});

check('a non-string hex or text argument is InvalidInput, and the instance still works', () => {
    const publicKeys = dart.MasterSeed.fromMnemonic(MNEMONIC).deriveAccountKeys(0).publicKeys();
    const hex = publicKeys.accountPublicKey().toHex();
    // wasm-bindgen's own string glue reads `length` and `charCodeAt`, and traps inside the
    // allocator: `memory access out of bounds` for 5 or {}, `unreachable` for a huge length.
    for (const v of [5, {}, { length: 2 ** 31 }]) {
        const thrown = throwsDart(() => dart.AccountPublicKey.fromHex(v), 'InvalidInput');
        assert.equal(thrown.message, 'Invalid hex: expected a string');
        throwsDart(() => dart.AssetState.fromHex(v), 'InvalidInput');
        throwsDart(() => dart.SettlementLegEncrypted.fromBareHex(v), 'InvalidInput');
        throwsDart(() => dart.AccountKeys.fromSecretKeyHex(v), 'InvalidInput');
        throwsDart(() => dart.MasterSeed.fromMnemonic(v), 'InvalidInput');
        throwsDart(() => dart.MasterSeed.fromMnemonic(MNEMONIC, v), 'InvalidInput');
        throwsDart(() => dart.decryptKeyFile(v, 'password'), 'InvalidInput');
        throwsDart(() => dart.decryptKeyFile('{}', v), 'InvalidInput');
    }
    // The instance is intact: later calls still work.
    assert.equal(dart.AccountPublicKey.fromHex(hex).toHex(), hex);
    const again = dart.MasterSeed.fromMnemonic(MNEMONIC).deriveAccountKeys(0).publicKeys();
    assert.deepEqual(again.toBytes(), publicKeys.toBytes());
});

check('MasterSeed.clear() consumes the seed', () => {
    const seed = dart.MasterSeed.fromMnemonic(MNEMONIC);
    const before = seed.deriveAccountKeys(0).publicKeys().toBytes();
    seed.clear();
    // The seed is gone: deriving from it throws (wasm-bindgen's own error, not a
    // `DartWasmError`) rather than deriving anything.
    assert.throws(() => seed.deriveAccountKeys(0), /null pointer passed to rust/);
    assert.throws(() => seed.clear(), /null pointer passed to rust/);
    // Another seed from the same mnemonic still derives the same keys.
    const again = dart.MasterSeed.fromMnemonic(MNEMONIC).deriveAccountKeys(0).publicKeys().toBytes();
    assert.deepEqual(again, before);
});

check('AccountKeys.clear() consumes the keys', () => {
    const keys = dart.MasterSeed.fromMnemonic(MNEMONIC).deriveAccountKeys(0);
    const before = keys.publicKeys().toBytes();
    keys.clear();
    assert.throws(() => keys.publicKeys(), /null pointer passed to rust/);
    assert.throws(() => keys.clear(), /null pointer passed to rust/);
    const again = dart.MasterSeed.fromMnemonic(MNEMONIC).deriveAccountKeys(0).publicKeys().toBytes();
    assert.deepEqual(again, before);
});

check('EncryptionKeyPair.clear() consumes the key pair', () => {
    const keys = dart.MasterSeed.fromMnemonic(MNEMONIC).deriveAccountKeys(0);
    const legs = dart.SettlementProof.fromHex(fixture('SettlementProof')).getEncryptedLegs();
    const pair = keys.encryptionKeyPair();
    // `legCount()` counts the settlement's legs, decrypted or not: the call works.
    assert.equal(legs.tryDecryptAsMediatorOrAuditor(pair).legCount(), 1);
    pair.clear();
    assert.throws(() => legs.tryDecryptAsMediatorOrAuditor(pair), /null pointer passed to rust/);
    assert.throws(() => pair.clear(), /null pointer passed to rust/);
    // The keys it came from still give a working pair.
    assert.equal(legs.tryDecryptAsMediatorOrAuditor(keys.encryptionKeyPair()).legCount(), 1);
});

check('LegBuilder.toJSON() and toString()', () => {
    const publicKeys = dart.MasterSeed.fromMnemonic(MNEMONIC).deriveAccountKeys(0).publicKeys();
    const asset = dart.AssetState.fromHex(fixture('AssetState'));
    const leg = new dart.LegBuilder(publicKeys, publicKeys, asset, 5n);
    const json = leg.toJSON();
    assert.deepEqual(Object.keys(json).sort(), ['amount', 'asset', 'receiver', 'sender']);
    assert.equal(json.amount, 5n);
    assert.equal(json.asset.assetId(), asset.assetId());
    assert.deepEqual(json.sender.toBytes(), publicKeys.toBytes());
    assert.deepEqual(json.receiver.toBytes(), publicKeys.toBytes());
    assert.throws(() => leg.toString(), TypeError);
});

check('SettlementLeg.toJSON() and toString()', () => {
    const keys = dart.MasterSeed.fromMnemonic(MNEMONIC).deriveAccountKeys(0);
    const legs = dart.SettlementProof.fromHex(fixture('SettlementProof')).getEncryptedLegs();
    const leg = legs.tryDecrypt(keys).getLeg(0);
    const json = leg.toJSON();
    assert.deepEqual(Object.keys(json).sort(), [
        'amount',
        'assetId',
        'receiver',
        'role',
        'roleIndex',
        'sender',
    ]);
    assert.equal(json.amount, leg.amount);
    assert.equal(json.assetId, leg.assetId);
    assert.equal(json.role, 'Sender');
    assert.equal(json.roleIndex, undefined);
    assert.deepEqual(json.sender.toBytes(), keys.publicKeys().encryptionPublicKey().toBytes());
    assert.throws(() => leg.toString(), TypeError);
});

// The module already ran init() on load. v0.1 re-registered the logger on every call, and a
// later call printed `attempted to set a logger ...` with console.error (MIGRATION.md): a later
// call must print nothing.
check('init() can be called again, and logs nothing', () => {
    const levels = ['error', 'warn', 'log', 'info', 'debug'];
    const saved = levels.map((level) => console[level]);
    const logged = [];
    for (const level of levels) {
        console[level] = (...args) => logged.push([level, ...args]);
    }
    try {
        assert.equal(dart.init(), undefined);
        assert.equal(dart.init(), undefined);
    } finally {
        levels.forEach((level, i) => (console[level] = saved[i]));
    }
    assert.deepEqual(logged, [], 'a later init() logs nothing');
    assert.match(dart.version(), /^\d+\.\d+\.\d+/);
});

if (failures > 0) {
    console.log(`${failures} check(s) failed`);
    process.exit(1);
}
console.log('all checks passed');
