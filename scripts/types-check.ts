// Type-checks the built package's `.d.ts` (`pkg-node`, from `./build.sh`): run with
// `npm run types-check`. It is compiled with `tsc --noEmit`, never run.
//
// The `@ts-expect-error` lines fail the check if a parameter is typed `any`.

import {
    AccountAssetRegistrationProof,
    AccountAssetState,
    AccountKeys,
    BatchedFeeAccountRegistrationProof,
    BatchedFeeAccountTopupProof,
    BatchedProofs,
    BatchedProofsBuilder,
    BatchedSettlementProof,
    BatchedSettlementProofBuilder,
    DecodedAccountStateUpdate,
    EncryptionKeyRegistrationProof,
    FeeAccountLeafPathBuilder,
    FeeAccountRegistrationProof,
    FeeAccountState,
    FeePaymentWithBatchedProofs,
    KeyDistributionProof,
    ReceiverAffirmationProof,
    RelayerContext,
    SenderAffirmationProof,
    AccountLeafPathAndRoot,
    AccountLeafPathBuilder,
    AccountPublicKey,
    AccountPublicKeys,
    AssetLeafPath,
    AssetLeafPathAndRoot,
    AssetLeafPathBuilder,
    AssetMintingProof,
    AssetState,
    EncryptionKeyPair,
    EncryptionPublicKey,
    TrusteeRecovery,
    AssetTreeRoot,
    FeeAccountLeafPathAndRoot,
    InstantReceiverAffirmationProof,
    InstantSenderAffirmationProof,
    InstantSettlementProof,
    InstantSettlementProofBuilder,
    LegBuilder,
    MasterSeed,
    ReceiverRevertAffirmationProof,
    SettlementBuilder,
    SettlementProof,
    decryptKeyFile,
    encryptKeyFile,
    generateMnemonic,
    instantAccountStateUpdate,
    lastAccountStateUpdate,
    nullifierPrefix,
    type AccountPublicKeyLike,
    type AccountIdLike,
    type AccountPublicKeysLike,
    type AssetKeysLike,
    type BalanceLike,
    type BytesLike,
    type DartErrorCode,
    type DartWasmError,
    type DecryptedKeyFile,
    type DecryptOptions,
    type DidLike,
    type EncryptionPublicKeyLike,
    type LegRef,
    type LegRefLike,
    type LegCheck,
    type LegRole,
    type ObservedTransition,
    type ReceiverClaimProof,
    type SettlementLeg,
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
// The auditors' and mediators' encryption keys together.
const encryptionKeyCount: number = asset.encryptionKeyCount();
// A mediator's position among the asset's mediators, or undefined.
const assetMediatorIndex: number | undefined = asset.mediatorIndex(a.accountPublicKey());
// @ts-expect-error the index may be undefined
const assetMediatorIndexSet: number = asset.mediatorIndex(a.accountPublicKey());

// Keys come only from a mnemonic or seed bytes, with an optional passphrase.
MasterSeed.fromMnemonic(generateMnemonic(), 'passphrase');
MasterSeed.fromMnemonic(generateMnemonic(), null);
MasterSeed.fromBytes(new Uint8Array(64)).clear();
const pathTemplate: string = MasterSeed.DART_KEY_PATH_TEMPLATE;
// @ts-expect-error the passphrase is a string
MasterSeed.fromMnemonic(generateMnemonic(), new Uint8Array(1));
const secretHex: string = keys.toSecretKeyHex();
AccountKeys.fromSecretKeyHex(secretHex).clear();
// Key files: encrypt one account's keys with a password, and decrypt them back.
const keyFile: string = encryptKeyFile(keys, 'password', 'name');
encryptKeyFile(keys, 'password', 'name', "m/0'");
const decryptedFile: DecryptedKeyFile = decryptKeyFile(keyFile, 'password');
const fileKeys: AccountKeys = decryptedFile.accountKeys();
const fileName: string = decryptedFile.name();
const filePath: string | undefined = decryptedFile.derivationPath();
const fileCreated: number = decryptedFile.created();
// @ts-expect-error the derivation path may be undefined
const filePathSet: string = decryptedFile.derivationPath();
// The asset state carries the frozen status.
const frozenAsset = new AssetState(1, { encKeys: [], mediators: [] }, true);
new AssetState(1, { encKeys: [], mediators: [] }, null);
const frozen: boolean = frozenAsset.isFrozen();
// @ts-expect-error frozen is a boolean
new AssetState(1, { encKeys: [], mediators: [] }, 1);
// Asset keys: the chain's SCALE bytes (or its Codec), or an object of keys in any key form.
new AssetState(1, { enc_keys: ['0x' + '00'.repeat(32)], mediators: [] });
new AssetState(1, new Uint8Array([0, 0]));
new AssetState(1, '0x0000');
new AssetState(1, new ArrayBuffer(2));
new AssetState(1, { toU8a: () => new Uint8Array([0, 0]) });
new AssetState(1, { encKeys: [new Uint8Array(32)], mediators: [new ArrayBuffer(32)] });
const assetKeys: AssetKeysLike = { encKeys: [], mediators: [] };
new AssetState(1, assetKeys);
// @ts-expect-error a number array is not bytes
new AssetState(1, [0, 0]);
// @ts-expect-error both key lists are needed
new AssetState(1, { encKeys: [] });
// @ts-expect-error an account key is not an encryption key
new AssetState(1, { encKeys: [a.accountPublicKey()], mediators: [] });
// @ts-expect-error a number is not asset keys
new AssetState(1, 5);

// Balances: bigint, number or string.
new LegBuilder(a, b, asset, 5n);
new LegBuilder(a, b, asset, 5);
new LegBuilder(a, b, asset, '0x05');
// @ts-expect-error a boolean is not a balance
new LegBuilder(a, b, asset, true);
// @ts-expect-error an array is not a balance
new LegBuilder(a, b, asset, [5]);
// The amount setter takes a balance, the getter returns a bigint.
const legBuilder = new LegBuilder(a, b, asset, 5n);
legBuilder.amount = 7n;
legBuilder.amount = 7;
legBuilder.amount = '0x07';
const legAmount: bigint = legBuilder.amount;
// @ts-expect-error a boolean is not a balance
legBuilder.amount = true;

// DIDs: hex string or bytes.
const did: DidLike = '0x' + '07'.repeat(32);
const registration = keys.accountAssetRegistration(1, did);
const registrationProofBytes: Uint8Array = registration.proof().toBytes();
const batchedProofBytes: Uint8Array = registration.batchedProof().toBytes();
const registeredState: AccountAssetState = registration.accountAssetState();
keys.accountRegistrationProof(did);
keys.accountAssetRegistration(1, new Uint8Array(32));
keys.accountAssetRegistration(1, did, 1);
// @ts-expect-error the registration counter is a number
keys.accountAssetRegistration(1, did, '1');
// Trustee escrow and recovery.
const trusteePair: EncryptionKeyPair = keys.encryptionKeyPair();
const trusteeKey: EncryptionPublicKey = keys.publicKeys().encryptionPublicKey();
const escrowed = keys.accountAssetRegistration(1, did, null, trusteeKey);
const escrowedNull = keys.accountAssetRegistration(1, did, 0, null);
const hasEscrow: boolean = escrowed.proof().hasTrusteeEscrow();
const batchProofs: AccountAssetRegistrationProof[] = escrowed.batchedProof().proofs();
const recoveryResult: TrusteeRecovery = trusteePair.recoverAccountAssetState(escrowed.proof(), did);
const recoveredState: AccountAssetState = recoveryResult.accountAssetState();
const recoveredRho: string = recoveryResult.rho();
const recoveredRandomness: string = recoveryResult.randomness();
// @ts-expect-error the trustee key is an encryption public key
keys.accountAssetRegistration(1, did, null, keys.publicKeys().accountPublicKey());
// @ts-expect-error the DID is a DidLike
trusteePair.recoverAccountAssetState(escrowed.proof(), 32);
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
keys.accountAssetRegistration(1, 32);

// Proof accessors, to match a submitted proof to the chain's `AccountStateUpdated` event.
declare const mintingProof: AssetMintingProof;
const spent: string = mintingProof.nullifier();
const created: string = mintingProof.updatedCommitment();
const rootBlock: number = mintingProof.rootBlock();
const mintingLeg: LegRef | undefined = mintingProof.legRef();
const updateKind: TransitionKind = mintingProof.updateKind();
// @ts-expect-error a minting proof has no leg: legRef() is undefined
const legSet: LegRef = mintingProof.legRef();
declare const claimProof: ReceiverClaimProof;
// A leg proof's legRef() is never undefined.
const claimLegId: number = claimProof.legRef().legId;
const claimSettlementRef: string = claimProof.legRef().settlementRef;
// @ts-expect-error the kind is a TransitionKind, not any string
const notKind: 'AccountAssetRegistration' = claimProof.updateKind();

// Balances come back as bigint.
const state: AccountAssetState = registration.accountAssetState();
const balance: bigint = state.balance();
// @ts-expect-error the balance is a bigint, not a number
const asNumber: number = state.balance();

// The leaf index is a bigint, or undefined until it is set.
const leaf: bigint | undefined = state.leafIndex();
// @ts-expect-error the leaf index may be undefined
const leafSet: bigint = state.leafIndex();
state.setLeafIndex(0n);
const dropped: boolean = state.discardPendingState();
state.commitPendingState(0n, '0x');
// @ts-expect-error the leaf index is a bigint
state.commitPendingState(0, '0x');
// @ts-expect-error the commitment is required
state.commitPendingState(0n);
// An account leaf path decodes as itself, not as a fee account path.
declare const placeholderAccountPathBytes: Uint8Array;
const accountPath: AccountLeafPathAndRoot = AccountLeafPathAndRoot.fromBytes(placeholderAccountPathBytes);

// Every leaf path and root gives the block of its root as rootBlock(), the name the proofs use;
// the asset one also gives its root and its path, what a SettlementBuilder takes.
declare const assetPathAndRoot: AssetLeafPathAndRoot;
declare const feePathAndRoot: FeeAccountLeafPathAndRoot;
const accountRootBlock: number = accountPath.rootBlock();
const assetRootBlock: number = assetPathAndRoot.rootBlock();
const feeRootBlock: number = feePathAndRoot.rootBlock();
const assetRoot: AssetTreeRoot = assetPathAndRoot.root();
const assetLeafPath: AssetLeafPath = assetPathAndRoot.path();
new SettlementBuilder('memo', assetPathAndRoot.rootBlock(), assetPathAndRoot.root()).addAssetPath(
    1,
    assetPathAndRoot.path(),
);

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
const memo: Uint8Array = proof.memo();
const memoText: string | undefined = proof.memoText();
const settlementRootBlock: number = proof.rootBlock();
const legCount: number = proof.legCount();
const encryptedLegs: SettlementLegsEncrypted = proof.encryptedLegs();
// build() keeps the builder, so it can be completed and built again after a failure.
const settlementBuilder = new SettlementBuilder('memo', 0, root);
const built: SettlementProof = settlementBuilder.build();
settlementBuilder.build();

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
// A key's toHex() is the hex its constructor reads back.
const accountKeyHex: string = accountKey.toHex();
new AccountPublicKey(accountKeyHex);
const encKey: EncryptionPublicKey = new EncryptionPublicKey(a.encryptionPublicKey().toHex());
// @ts-expect-error a boolean is not a key
new EncryptionPublicKey(true);
new AccountPublicKeys(a);
new AccountPublicKeys(a.toBytes());
new AccountPublicKeys({ accountPublicKey: accountKey, encryptionPublicKey: '0x' + '00'.repeat(32) });
new AccountPublicKeys(a.toJs());
// @ts-expect-error both fields are needed
new AccountPublicKeys({ accountPublicKey: accountKey });
// AccountPublicKeys.toJs() gives both keys as `0x` hex.
const keysJs: { accountPublicKey: string; encryptionPublicKey: string } = a.toJs();
// @ts-expect-error toJs() of AccountPublicKeys is an object of hex strings
const keysJsString: string = a.toJs();
const keyLike: AccountPublicKeyLike = accountKey;
const encLike: EncryptionPublicKeyLike = new Uint8Array(32);
const keysLike: AccountPublicKeysLike = '0x00';

// The decrypt options: an object of optional fields, null or omitted.
declare const leg: SettlementLegEncrypted;
declare const legs: SettlementLegsEncrypted;
const enc = keys.encryptionKeyPair();
leg.tryDecryptAsMediatorOrAuditor(enc);
leg.tryDecryptAsMediatorOrAuditor(enc, null);
leg.tryDecryptAsMediatorOrAuditor(enc, { affirmationKey: accountKey, maxAssetId: 7, maxAmount: 10n });
const decryptOptions: DecryptOptions = { affirmationKey: '0x' + '00'.repeat(32), maxAmount: '10' };
legs.tryDecryptAsMediatorOrAuditor(enc, decryptOptions);
legs.tryDecryptAsMediatorOrAuditor(enc, { maxAmount: 10, affirmationKey: null });
// @ts-expect-error maxAssetId is a number
legs.tryDecryptAsMediatorOrAuditor(enc, { maxAssetId: 7n });
const mediatorIndex: number | undefined = leg.mediatorIndex(enc, accountKey);
// @ts-expect-error mediatorIndex takes the AccountPublicKey, not both keys
leg.mediatorIndex(enc, a);
// A decrypted leg's fields are readonly.
declare const decryptedLeg: SettlementLeg;
const legRole: LegRole = decryptedLeg.role;
// @ts-expect-error role is one of the four leg roles, not any string
const legRoleOther: 'Issuer' = decryptedLeg.role;
// @ts-expect-error role is readonly
decryptedLeg.role = 'Auditor';
// @ts-expect-error assetId is readonly
decryptedLeg.assetId = 1;
// A leg scan: the account's party role, if any.
const role: 'Sender' | 'Receiver' | undefined = leg.identifyRole(keys);
const partyRole: LegRole | undefined = leg.identifyRole(keys);
// @ts-expect-error the account may be neither party
const roleSet: 'Sender' | 'Receiver' = leg.identifyRole(keys);
// The leg proofs take the leg as one LegRefLike `{ settlementRef, legId }` (`settlementRef` any
// BytesLike) and the check values as one LegCheck `{ assetId, amount? }`.
const settlementRef: BytesLike = '0x' + '00'.repeat(32);
const settlementRefBytes = new Uint8Array(32);
const legRef: LegRefLike = { settlementRef, legId: 0 };
const legCheck: LegCheck = { assetId: 1 };
const revert: ReceiverRevertAffirmationProof = derived.receiverRevertAffirmationProof(keys, accountPath, legRef, leg, legCheck);
derived.receiverRevertAffirmationProof(keys, accountPath, { settlementRef: settlementRefBytes, legId: 0 }, leg, { assetId: 1, amount: 10n });
const revertKind: TransitionKind = revert.updateKind();
const revertLeg: LegRef = revert.legRef();
// A leg proof's legRef() feeds straight back into the builders: a LegRef is a LegRefLike.
derived.receiverAffirmationProof(keys, accountPath, revert.legRef(), leg, legCheck);
derived.receiverClaimProof(keys, accountPath, revertLeg, leg, legCheck);
// @ts-expect-error a minting proof's legRef() is undefined: it is for no leg
derived.receiverAffirmationProof(keys, accountPath, mintingProof.legRef(), leg, legCheck);
// @ts-expect-error a number is not a settlement reference
derived.receiverRevertAffirmationProof(keys, accountPath, { settlementRef: 5, legId: 0 }, leg, legCheck);
const mediatorProof = keys.mediatorAffirmationProof(legRef, leg, true, legCheck);
// A mediator affirmation is always for a leg, so its legRef() feeds a builder as it is.
const mediatorLeg: LegRef = mediatorProof.legRef();
keys.mediatorAffirmationProof(mediatorLeg, leg, false, { assetId: 1, amount: null });
derived.senderCounterUpdateProof(keys, accountPath, mediatorProof.legRef(), leg, legCheck);
derived.senderAffirmationProof(keys, accountPath, legRef, leg, legCheck);
derived.senderAffirmationProof(keys, accountPath, { settlementRef: settlementRefBytes, legId: 0 }, leg, { assetId: 1, amount: 10n });
derived.senderCounterUpdateProof(keys, accountPath, legRef, leg, { assetId: 1, amount: null });
derived.senderRevertAffirmationProof(keys, accountPath, legRef, leg, { assetId: 1, amount: '10' });
derived.receiverAffirmationProof(keys, accountPath, legRef, leg, { assetId: 1, amount: 10 });
derived.receiverClaimProof(keys, accountPath, legRef, leg, { assetId: 1, amount: undefined });
const instantSend: InstantSenderAffirmationProof = derived.instantSenderAffirmationProof(keys, accountPath, legRef, leg, legCheck);
const instantSendKind: TransitionKind = instantSend.updateKind();
const instantReceive: InstantReceiverAffirmationProof = derived.instantReceiverAffirmationProof(keys, accountPath, legRef, leg, legCheck);
const instantReceiveLeg: LegRef = instantReceive.legRef();
// An instant settlement: every proof built for the account that submits the bundle.
const submitter: AccountIdLike = new Uint8Array(32);
const bundled: SettlementProof = settlementBuilder.build(submitter);
// An SS58 address is a submitter too.
settlementBuilder.build('5GrwvaEF5zXb26Fz9rcQpDWS57CtERHpNehXCPcNoHGKutQY');
settlementBuilder.build(null);
const bundledRef: string = bundled.settlementRef();
derived.instantSenderAffirmationProof(keys, accountPath, legRef, leg, legCheck, submitter);
derived.instantReceiverAffirmationProof(keys, accountPath, legRef, leg, legCheck, '0x' + '05'.repeat(32));
keys.mediatorAffirmationProof(legRef, leg, true, legCheck, undefined);
// A leg whose asset ID is revealed takes the mediator's index.
const revealedMediatorProof = keys.revealedAssetMediatorAffirmationProof(legRef, leg, 0, true, legCheck);
const revealedMediatorLeg: LegRef = revealedMediatorProof.legRef();
keys.revealedAssetMediatorAffirmationProof(legRef, leg, 0, true, legCheck, submitter);
// Fee accounts: register, top up, and pay a relayer for a batch built with the fee context.
const feeRegistration = keys.feeAccountRegistration(1000n, did);
const feeProof: FeeAccountRegistrationProof = feeRegistration.proof();
const feeProofAmount: bigint = feeProof.amount();
const feeProofCommitment: string = feeProof.commitment();
const feeState: FeeAccountState = feeRegistration.feeAccountState();
const derivedFee: FeeAccountState = keys.deriveFeeAccountState(1000n, did);
const feeTopups: BatchedFeeAccountTopupProof = feeState.topupProof(keys, feePathAndRoot, 250n, did);
const feeTopupBlock: number = feeTopups.rootBlock();
const feeTopupCount: number = feeTopups.len();
const mergedFeeTopups: BatchedFeeAccountTopupProof = BatchedFeeAccountTopupProof.merge([feeTopups]);
const feeContext: RelayerContext = feeState.relayerContext();
const senderWithFeeContext: SenderAffirmationProof = derived.senderAffirmationProof(
    keys,
    accountPath,
    legRef,
    leg,
    legCheck,
    feeContext,
);
const feeBuilder = new BatchedProofsBuilder();
feeBuilder.addSenderAffirmation(senderWithFeeContext);
const feeBatch: BatchedProofs = feeBuilder.build();
const feeBatchLen: number = feeBatch.len();
const feePayment: FeePaymentWithBatchedProofs = feeState.feePaymentProof(
    keys,
    feePathAndRoot,
    feeBatch,
    10n,
    submitter,
    feeContext,
);
const feePaymentBroadcast: boolean = feePayment.isBroadcast();
const feePaymentBatch: BatchedProofs = feePayment.batchedProofs();
// Fee paths without a client, and the fee registration batch.
const feeLeafBuilder = new FeeAccountLeafPathBuilder(0n, 6, 1);
const feeLeafL: number = feeLeafBuilder.l();
const feeLeafM: number = feeLeafBuilder.m();
const feeLeafNodes: Uint8Array[] = feeLeafBuilder.nodeLocations();
const feeLeafIndexes: BigUint64Array = feeLeafBuilder.leafIndices();
const feeLeafMin: bigint = feeLeafBuilder.minLeafIndex();
const feeLeafMax: bigint = feeLeafBuilder.maxLeafIndex();
feeLeafBuilder.setLeaf(0n, null);
feeLeafBuilder.setNodeAtIndex(0, null);
feeLeafBuilder.setRoot(new Uint8Array(32));
const feeBuiltPath: FeeAccountLeafPathAndRoot = feeLeafBuilder.buildLeafPathWithRoot();
const feeRegBatch: BatchedFeeAccountRegistrationProof = feeRegistration.batchedProof();
const feeRegProofs: FeeAccountRegistrationProof[] = feeRegBatch.proofs();
const feeRegLen: number = feeRegBatch.len();
const feeRegEmpty: boolean = feeRegBatch.isEmpty();
const mergedFeeReg: BatchedFeeAccountRegistrationProof = BatchedFeeAccountRegistrationProof.merge([feeRegBatch]);
// Key sharing.
const encRegProof: EncryptionKeyRegistrationProof = keys.encryptionKeyRegistrationProof(did);
const encRegKeys: EncryptionPublicKey[] = encRegProof.keys();
const distProof: KeyDistributionProof = keys
    .encryptionKeyPair()
    .distributeEncryptionKey([trusteeKey], did);
const distPk: EncryptionPublicKey = distProof.publicKey();
const distRecipients: EncryptionPublicKey[] = distProof.recipients();
const sharedKey: EncryptionKeyPair = distProof.decrypt(keys.encryptionKeyPair());
// Batched settlement, and a decrypted leg's mediators.
const receiverForBatch: ReceiverAffirmationProof = derived.receiverAffirmationProof(
    keys,
    accountPath,
    legRef,
    leg,
    legCheck,
    feeContext,
);
const batchedSettlementBuilder = new BatchedSettlementProofBuilder(bundled);
batchedSettlementBuilder.addSenderAffirmation(senderWithFeeContext);
batchedSettlementBuilder.addReceiverAffirmation(receiverForBatch);
const batchedSettlement: BatchedSettlementProof = batchedSettlementBuilder.build();
const batchedSettlementProof: SettlementProof = batchedSettlement.settlement();
const decryptedLegForMediators = leg.tryDecryptAsMediatorOrAuditor(enc, {
    affirmationKey: accountKey,
});
const mediatorList: AccountPublicKey[] | undefined = decryptedLegForMediators!.mediators();
const decodedUpdate = new DecodedAccountStateUpdate(5n, commitment, new Uint8Array(66));
const decodedLeaf: bigint = decodedUpdate.leafIndex();
const decodedCommitment: string = decodedUpdate.commitment();
const lastUpdate: DecodedAccountStateUpdate | undefined = lastAccountStateUpdate([decodedUpdate]);
const instantUpdate: DecodedAccountStateUpdate | undefined = instantAccountStateUpdate(
    [decodedUpdate],
    'Sender',
    legRef,
);
// @ts-expect-error the mediator index is a number
keys.revealedAssetMediatorAffirmationProof(legRef, leg, 0n, true, legCheck);
const instantBuilder = new InstantSettlementProofBuilder(bundled);
instantBuilder.addSenderAffirmation(instantSend);
instantBuilder.addReceiverAffirmation(instantReceive);
instantBuilder.addMediatorAffirmation(mediatorProof);
const instantProof: InstantSettlementProof = instantBuilder.build();
const instantRef: string = instantProof.settlementRef();
const instantLegs: number = instantProof.legCount();
InstantSettlementProof.fromHex(instantProof.toHex());
// @ts-expect-error the submitter is an account ID or an SS58 address, not a number
settlementBuilder.build(5);
// @ts-expect-error the check values are one LegCheck object, not a bare asset ID
derived.senderAffirmationProof(keys, accountPath, legRef, leg, 1);
// @ts-expect-error the check is required: it carries the asset ID
derived.receiverClaimProof(keys, accountPath, legRef, leg);
// The leg ID and asset ID are numbers.
// @ts-expect-error the leg ID is a number
derived.senderAffirmationProof(keys, accountPath, { settlementRef, legId: '0' }, leg, legCheck);
// @ts-expect-error the asset ID is a number
derived.instantSenderAffirmationProof(keys, accountPath, legRef, leg, { assetId: '1' });
// @ts-expect-error the leg ID is a number
derived.instantReceiverAffirmationProof(keys, accountPath, { settlementRef, legId: 0n }, leg, legCheck);
// @ts-expect-error the asset ID is a number
keys.mediatorAffirmationProof(legRef, leg, true, { assetId: 1n });
// @ts-expect-error the check needs an asset ID
keys.mediatorAffirmationProof(legRef, leg, true, { amount: 10n });
// @ts-expect-error accept is a boolean, not a string
keys.mediatorAffirmationProof(legRef, leg, 'true', legCheck);
// The key classes are branded, so one is not accepted where another is expected.
// @ts-expect-error an AccountPublicKeys is not an affirmation key: pass its accountPublicKey()
leg.tryDecryptAsMediatorOrAuditor(enc, { affirmationKey: a });
// @ts-expect-error an EncryptionPublicKey is not an affirmation key
legs.tryDecryptAsMediatorOrAuditor(enc, { affirmationKey: encKey });
// @ts-expect-error an AccountPublicKey is not an encryption key
new EncryptionPublicKey(accountKey);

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

// Leaf path builder getters have no `get` prefix.
const treeL: number = assetBuilder.l();
const treeM: number = accountBuilder.m();
const locations: Uint8Array[] = assetBuilder.nodeLocations();
const indices: BigUint64Array = accountBuilder.leafIndices();
const minLeaf: bigint = assetBuilder.minLeafIndex();
const maxLeaf: bigint = accountBuilder.maxLeafIndex();

// Errors carry a typed code.
try {
    keys.accountAssetRegistration(1, '0x12');
} catch (e) {
    const err = e as DartWasmError;
    const code: DartErrorCode = err.code;
    if (code === 'InvalidInput') {
        console.log(err.message);
    }
    // @ts-expect-error not a DartErrorCode
    const wrong: DartErrorCode = 'NotACode';
    // A refusal names its dispatch error; other errors have none.
    if (err.code === 'TransactionRefused') {
        const dispatchError: string | undefined = err.dispatchError;
    }
    // @ts-expect-error dispatchError may be undefined
    const dispatchErrorSet: string = err.dispatchError;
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
export { amount, asNumber, fromBytes, balance, bytes, encLike, keyLike, keysLike, kind, memo, memoText, text };
