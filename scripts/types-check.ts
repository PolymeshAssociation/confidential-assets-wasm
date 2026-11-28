// Type-checks the built package's `.d.ts` (`pkg-node`, from `./build.sh`): run with
// `npm run types-check`. It is compiled with `tsc --noEmit`, never run.
//
// The `@ts-expect-error` lines fail the check if a parameter is typed `any` again.

import {
    AccountAssetState,
    AccountLeafPathBuilder,
    AccountPublicKey,
    AccountPublicKeys,
    AssetLeafPathBuilder,
    AssetMintingProof,
    AssetState,
    EncryptionPublicKey,
    AssetTreeRoot,
    LegBuilder,
    MasterSeed,
    SettlementBuilder,
    SettlementProof,
    generateMnemonic,
    nullifierPrefix,
    type AccountPublicKeyLike,
    type AccountPublicKeysLike,
    type BalanceLike,
    type BytesLike,
    type DartErrorCode,
    type DartWasmError,
    type DidLike,
    type EncryptionPublicKeyLike,
    type LegRef,
    type ObservedTransition,
    type ReceiverClaimProof,
    type SettlementLegEncrypted,
    type SettlementLegsEncrypted,
    type TextOrBytes,
    type TransitionKind,
} from '../pkg-node/polymesh_dart_wasm.js';

const seed = MasterSeed.fromMnemonic(generateMnemonic());
const keys = seed.deriveAccountKeys(0);
const a = keys.publicKeys();
const b = seed.deriveAccountKeys(1).publicKeys();
const asset = new AssetState(1, { encKeys: [], mediators: [] });

// Balances: bigint, number or string.
new LegBuilder(a, b, asset, 5n);
new LegBuilder(a, b, asset, 5);
new LegBuilder(a, b, asset, '0x05');
// @ts-expect-error a boolean is not a balance
new LegBuilder(a, b, asset, true);
// @ts-expect-error an array is not a balance
new LegBuilder(a, b, asset, [5]);

// DIDs: hex string or bytes.
const did: DidLike = '0x' + '07'.repeat(32);
const registration = keys.registerAccountAssetProof(1, did);
keys.registerAccountAssetProof(1, new Uint8Array(32));
keys.registerAccountAssetProof(1, did, 1);
// @ts-expect-error the registration counter is a number
keys.registerAccountAssetProof(1, did, '1');
// Recovery: the initial state, from the keys alone.
const derived: AccountAssetState = keys.deriveAccountAssetState(1, did);
keys.deriveAccountAssetState(1, new Uint8Array(32), 0);
// @ts-expect-error the registration counter is a number
keys.deriveAccountAssetState(1, did, 1n);
// @ts-expect-error a number is not a DID
keys.deriveAccountAssetState(1, 32);
// The nullifier lookahead and the lookup prefix.
const upcoming: string[] = derived.upcomingNullifiers(32);
const prefix: number = nullifierPrefix(upcoming[0]);
// @ts-expect-error the nullifier count is a number
derived.upcomingNullifiers('32');
// @ts-expect-error a nullifier is a hex string
nullifierPrefix(new Uint8Array(32));
// Replaying an observed update.
const minted: ObservedTransition = {
    kind: 'AssetMinting',
    amount: 1000n,
    newCommitment: derived.commitment(),
    leafIndex: 1n,
};
derived.applyObservedTransition(minted);
derived.applyObservedTransition({ kind: 'ReceiverAffirmation', newCommitment: '0x00', leafIndex: 2n });
// A null amount, as the indexer's rows carry for the kinds without one, means no amount.
derived.applyObservedTransition({ kind: 'SenderUpdateCounter', amount: null, newCommitment: '0x00', leafIndex: 3n });
const kind: TransitionKind = 'InstantReceiverAffirmation';
// @ts-expect-error a registration isn't a transition kind
derived.applyObservedTransition({ kind: 'AccountAssetRegistration', newCommitment: '0x00', leafIndex: 1n });
// @ts-expect-error the leaf index is a bigint
derived.applyObservedTransition({ kind: 'ReceiverAffirmation', newCommitment: '0x00', leafIndex: 1 });
// @ts-expect-error the new commitment is a hex string
derived.applyObservedTransition({ kind: 'ReceiverAffirmation', newCommitment: new Uint8Array(32), leafIndex: 1n });
// @ts-expect-error a number is not a DID
keys.registerAccountAssetProof(1, 32);

// Proof accessors, to match a submitted proof to the chain's `AccountStateUpdated` event.
declare const mintingProof: AssetMintingProof;
const spent: string = mintingProof.nullifier();
const created: string = mintingProof.updatedCommitment();
const rootBlock: number = mintingProof.rootBlock();
const mintingLeg: LegRef | undefined = mintingProof.legRef();
const updateKind: TransitionKind = mintingProof.updateKind();
// @ts-expect-error a minting proof has no leg: legRef() may be undefined
const legSet: LegRef = mintingProof.legRef();
declare const claimProof: ReceiverClaimProof;
const claimLegId: number | undefined = claimProof.legRef()?.legId;
const claimSettlementRef: string | undefined = claimProof.legRef()?.settlementRef;
// @ts-expect-error the kind is a TransitionKind, not any string
const notKind: 'AccountAssetRegistration' = claimProof.updateKind();

// Balances come back as bigint.
const state: AccountAssetState = registration.getAccountAssetState();
const balance: bigint = state.balance();
// @ts-expect-error the balance is a bigint, not a number
const asNumber: number = state.balance();

// The leaf index is a bigint, or undefined until it is set.
const leaf: bigint | undefined = state.leafIndex();
// @ts-expect-error the leaf index may be undefined
const leafSet: bigint = state.leafIndex();
state.setLeafIndex(0n);
const dropped: boolean = state.discardPendingState();

// Phase 0 recovery getters: hex strings, and the counter is a number.
const commitment: string = state.commitment();
const nullifier: string = state.nullifier();
const pending: string | undefined = state.pendingCommitment();
// @ts-expect-error there may be no pending state
const pendingSet: string = state.pendingCommitment();
const counter: number = state.counter();
const json: string = state.toJson();

// Memos are UTF-8 text or bytes, read back as bytes, with an optional text view.
declare const root: AssetTreeRoot;
new SettlementBuilder('text memo', 0, root);
new SettlementBuilder(new Uint8Array([1]), 0, root);
// @ts-expect-error a number is not a memo
new SettlementBuilder(12, 0, root);
const text: TextOrBytes = 'memo';
declare const proof: SettlementProof;
const memo: Uint8Array = proof.getMemo();
const memoText: string | undefined = proof.getMemoText();

// Mnemonic word count and account index are numbers.
generateMnemonic(12);
// @ts-expect-error the word count is a number
generateMnemonic('12');
// @ts-expect-error the account index is a number
seed.deriveAccountKeys('0');

// Public keys: an instance, hex, bytes, an ArrayBuffer or a Codec with toU8a().
const accountKey: AccountPublicKey = new AccountPublicKey(a.accountPublicKey());
new AccountPublicKey('0x' + '00'.repeat(32));
new AccountPublicKey(new Uint8Array(32));
new AccountPublicKey(new ArrayBuffer(32));
new AccountPublicKey({ toU8a: () => new Uint8Array(32) });
// @ts-expect-error a number is not a key
new AccountPublicKey(32);
// @ts-expect-error a number array is not a key
new AccountPublicKey([1, 2]);
// B4: fromJs returns the type itself.
const fromJs: AccountPublicKey = AccountPublicKey.fromJs(accountKey.toJs());
const encKey: EncryptionPublicKey = new EncryptionPublicKey(a.encryptionPublicKey().toHex());
EncryptionPublicKey.fromJs(encKey.toJs());
// @ts-expect-error a boolean is not a key
new EncryptionPublicKey(true);
new AccountPublicKeys(a);
new AccountPublicKeys(a.toBytes());
new AccountPublicKeys({ accountPublicKey: accountKey, encryptionPublicKey: '0x' + '00'.repeat(32) });
AccountPublicKeys.fromJs(a.toJs());
// @ts-expect-error both fields are needed
new AccountPublicKeys({ accountPublicKey: accountKey });
const keyLike: AccountPublicKeyLike = accountKey;
const encLike: EncryptionPublicKeyLike = new Uint8Array(32);
const keysLike: AccountPublicKeysLike = '0x00';

// affirmationKey: an AccountPublicKeyLike, null or omitted.
declare const leg: SettlementLegEncrypted;
declare const legs: SettlementLegsEncrypted;
const enc = keys.encryptionKeyPair();
leg.tryDecryptAsMediatorOrAuditor(enc);
leg.tryDecryptAsMediatorOrAuditor(enc, null, accountKey, 10n);
legs.tryDecryptAsMediatorOrAuditor(enc, '0x' + '00'.repeat(32));
legs.tryDecryptAsMediatorOrAuditor(enc, null, 10n);
// @ts-expect-error a number is not an affirmation key
legs.tryDecryptAsMediatorOrAuditor(enc, 5);

// Leaf path builder setters take BytesLike, null or undefined.
const assetBuilder = new AssetLeafPathBuilder(0n, 2, 1);
assetBuilder.setLeaf(0n, new Uint8Array(32));
assetBuilder.setLeaf(0n, '0x00');
assetBuilder.setLeaf(0n, null);
assetBuilder.setNodeAtIndex(0, '0x00');
assetBuilder.setNodeAtIndex(0);
// @ts-expect-error a number is not bytes
assetBuilder.setLeaf(0n, 5);
const accountBuilder = new AccountLeafPathBuilder(0n, 2, 1);
accountBuilder.setLeaf(0n, new Uint8Array(32));
// @ts-expect-error an array is not bytes
accountBuilder.setNodeAtIndex(0, [1, 2]);

// Errors carry a typed code.
try {
    keys.registerAccountAssetProof(1, '0x12');
} catch (e) {
    const err = e as DartWasmError;
    const code: DartErrorCode = err.code;
    if (code === 'InvalidInput') {
        console.log(err.message);
    }
    // @ts-expect-error not a DartErrorCode
    const wrong: DartErrorCode = 'NotACode';
}

// Byte arguments read as a `JsValue` keep their `Uint8Array` type.
const fromBytes: AccountPublicKey = AccountPublicKey.fromBytes(new Uint8Array(32));
// @ts-expect-error fromBytes takes a Uint8Array, not hex
AccountPublicKey.fromBytes('0x00');
// @ts-expect-error a number is not a seed
MasterSeed.fromBytes(32);
// @ts-expect-error a number is not a root
new AssetLeafPathBuilder(0n, 2, 1).setRoot(3);
// `setRoot` takes `BytesLike`, as `setLeaf` does: a `Uint8Array` or hex.
new AssetLeafPathBuilder(0n, 2, 1).setRoot(new Uint8Array(32));
new AccountLeafPathBuilder(0n, 2, 1).setRoot('0x00');
// @ts-expect-error an array is not a root
new AccountLeafPathBuilder(0n, 2, 1).setRoot([1, 2]);
const bytes: BytesLike = new Uint8Array([1]);
const amount: BalanceLike = 1n;
export { amount, asNumber, fromBytes, balance, bytes, encLike, fromJs, keyLike, keysLike, kind, memo, memoText, text };
