// Type-checks the client's `.d.ts` (`pkg-node-client`, from `npm run build:node:client`): run with
// `npm run types-check`, which also checks `types-check.ts`. It is compiled with `tsc --noEmit`,
// never run.
//
// The `@ts-expect-error` lines fail the check if a client method's parameter or result is typed
// `any`.

import type {
    AccountPublicKey,
    AccountPublicKeys,
    EncryptionPublicKey,
    AccountRegistrationProof,
    AccountStateResult,
    AssetCurveTree,
    AssetLeafPathAndRoot,
    CreateAssetResult,
    CreateSettlementResult,
    InstantSettlementProof,
    InstantSettlementResult,
    MediatorAffirmationProof,
    PolymeshClient,
    PolymeshSigner,
} from '../pkg-node-client/polymesh_dart_wasm.js';

declare const client: PolymeshClient;
declare const signer: PolymeshSigner;
declare const key: AccountPublicKey;
declare const signerKeys: AccountPublicKeys;
declare const auditorKey: EncryptionPublicKey;
declare const registrationProof: AccountRegistrationProof;
declare const mediatorProof: MediatorAffirmationProof;
declare const accountResult: AccountStateResult;
declare const assetResult: CreateAssetResult;
declare const settlementResult: CreateSettlementResult;
declare const assetTree: AssetCurveTree;
declare const instantProof: InstantSettlementProof;
declare const instantResult: InstantSettlementResult;

// The signer's SS58 address.
const accountId: string = signer.accountId();
// @ts-expect-error the account ID is a string
const accountIdNumber: number = signer.accountId();
// Its 32 bytes: the `submitter` of an instant settlement's proofs.
const submitter: Uint8Array = signer.accountIdBytes();

// An instant settlement's result: each leg's sender's and receiver's new account state.
const instantBlock: string = instantResult.blockHash();
const instantRef: string = instantResult.settlementRef();
const sent: AccountStateResult = instantResult.senderResult(0);
const received: AccountStateResult = instantResult.receiverResult(0);
// @ts-expect-error the leg ID is a number
instantResult.senderResult('0');

// Block hashes: `0x` hex.
const accountBlock: string = accountResult.blockHash();
const assetBlock: string = assetResult.blockHash();
const settlementBlock: string = settlementResult.blockHash();
// @ts-expect-error a block hash is a string
const accountBlockNumber: number = accountResult.blockHash();
// @ts-expect-error a block hash is a string
const assetBlockNumber: number = assetResult.blockHash();
// @ts-expect-error a block hash is a string
const settlementBlockNumber: number = settlementResult.blockHash();

// The new settlement's reference: never null (no `SettlementCreated` event throws `Chain`).
const settlementRef: string = settlementResult.settlementRef();
// @ts-expect-error the settlement reference is a string
const settlementRefNumber: number = settlementResult.settlementRef();

async function asyncReturns() {
    // An identity (DID) as `0x` hex, or null when there is none.
    const identity: string | null = await signer.identity();
    // @ts-expect-error the identity may be null
    const identitySet: string = await signer.identity();
    const accountIdentity: string | null = await client.getAccountIdentity(key);
    // @ts-expect-error the identity may be null
    const accountIdentitySet: string = await client.getAccountIdentity(key);

    // The block hash of the transaction: never null.
    const registered: string = await signer.registerAccount(registrationProof);
    // @ts-expect-error the block hash is a string
    const registeredNumber: number = await signer.registerAccount(registrationProof);
    const affirmed: string = await signer.mediatorAffirmation(mediatorProof);
    const verified: void = await signer.verifyInstantSettlement(instantProof);
    const settled: InstantSettlementResult = await signer.executeInstantSettlement(instantProof);
    // @ts-expect-error the block hash is a string
    const affirmedNumber: number = await signer.mediatorAffirmation(mediatorProof);

    // A mediator's index on a leg whose asset ID is revealed, or undefined.
    const legMediatorIndex: number | undefined = await client.getLegMediatorIndex(
        { settlementRef, legId: 0 }, key);
    // @ts-expect-error the index may be undefined
    const legMediatorIndexSet: number = await client.getLegMediatorIndex({ settlementRef, legId: 0 }, key);
    // @ts-expect-error an AccountPublicKeys is not an affirmation key: pass its accountPublicKey()
    await client.getLegMediatorIndex({ settlementRef, legId: 0 }, signerKeys);

    // Tree heights: numbers, at an optional block.
    const accountHeight: number = await client.getAccountTreeHeight();
    const assetHeight: number = await client.getAssetTreeHeight(12);
    await client.getAccountTreeHeight(null);
    // @ts-expect-error a tree height is a number
    const assetHeightString: string = await client.getAssetTreeHeight();

    // An asset tree handle has the same reads as the other trees: getLeafPathAndRoot (whose result
    // gives the root and the path) and getLastBlockNumber.
    const assetPath: AssetLeafPathAndRoot = await assetTree.getLeafPathAndRoot(0n);
    await assetTree.getLeafPathAndRoot(0n, await assetTree.getLastBlockNumber());

    // createAsset reads its key arrays without consuming them; each element is a key-like.
    await signer.createAsset('Name', 'TKN', 0, [signerKeys, '0x' + '00'.repeat(64)], [auditorKey], 'data');
    // @ts-expect-error the mediators are an array
    await signer.createAsset('Name', 'TKN', 0, signerKeys, [], 'data');
}
