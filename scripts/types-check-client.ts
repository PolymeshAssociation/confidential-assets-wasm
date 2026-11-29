// Type-checks the client's `.d.ts` (`pkg-node-client`, from `npm run build:node:client`): run with
// `npm run types-check`, which also checks `types-check.ts`. It is compiled with `tsc --noEmit`,
// never run.
//
// The client methods below returned `any` before 1.0. The `@ts-expect-error` lines fail the check
// if one is typed `any` again.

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

// The signer's SS58 address.
const accountId: string = signer.accountId();
// @ts-expect-error the account ID is a string
const accountIdNumber: number = signer.accountId();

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
    // @ts-expect-error the block hash is a string
    const affirmedNumber: number = await signer.mediatorAffirmation(mediatorProof);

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
    // @ts-expect-error removed: use getLeafPathAndRoot(leafIndex, blockNumber).root()
    await assetTree.getRoot(12);
    // @ts-expect-error removed: use getLeafPathAndRoot(leafIndex, blockNumber).path()
    await assetTree.getLeafPath(0n, 12);

    // createAsset reads its key arrays without consuming them; each element is a key-like.
    await signer.createAsset('Name', 'TKN', 0, [signerKeys, '0x' + '00'.repeat(64)], [auditorKey], 'data');
    // @ts-expect-error the mediators are an array
    await signer.createAsset('Name', 'TKN', 0, signerKeys, [], 'data');
}
