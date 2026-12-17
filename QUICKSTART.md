# Quickstart: Polymesh DART WASM

Two programs: a first one that runs with nothing but the npm package, and the flow every confidential transaction follows, from keys to a committed account state. The rules behind them (values, errors, the pending state, backups) are in [README.md](README.md); the generated `.d.ts` is the per-method reference.

This release targets DART v1 and a chain running the DART v1 confidential-assets pallet. If you are upgrading from the DART v0.1 release, read [MIGRATION.md](MIGRATION.md).

## Install

```bash
npm install @polymesh/dart-wasm
```

Node.js 22 or later. Node.js and bundlers import `@polymesh/dart-wasm`, which loads the WASM module on import; a browser without a bundler imports `@polymesh/dart-wasm/web` and awaits its `init()` first ([Loading the module](README.md#loading-the-module)).

## First program: keys and a backup

Create `app.mjs`:

```javascript
import { MasterSeed, decryptKeyFile, encryptKeyFile, generateMnemonic } from '@polymesh/dart-wasm';

// A new BIP-39 mnemonic: the user's backup of every account's keys.
const mnemonic = generateMnemonic();
const seed = MasterSeed.fromMnemonic(mnemonic);
const keys = seed.deriveAccountKeys(0); // account 0, at m/44'/595'/0'/0/0
seed.clear(); // zero the seed once the keys are derived

// The public keys are what the account shares.
const pubKeys = keys.publicKeys();
console.log('Account public key:', pubKeys.accountPublicKey().toHex());
console.log('Encryption public key:', pubKeys.encryptionPublicKey().toHex());

// To keep the keys on a device, store a password-encrypted key file, not the mnemonic.
// scrypt makes it slow and memory-hungry (README "Backing up keys").
const json = encryptKeyFile(keys, 'a long password', 'Account 0', "m/44'/595'/0'/0/0");
const file = decryptKeyFile(json, 'a long password'); // throws InvalidPassword if wrong
const restored = file.accountKeys();
console.log('Restored:', restored.publicKeys().accountPublicKey().toHex() === pubKeys.accountPublicKey().toHex());
file.free();
restored.clear();
keys.clear();
```

```bash
node app.mjs
```

### In a browser, without a bundler

The web build needs `await init()` before any other call. This page maps the package name to the installed file with an import map; serve it from the directory that holds `node_modules/`:

```html
<!DOCTYPE html>
<html>
<head>
    <meta charset="utf-8">
    <title>My first DART page</title>
    <script type="importmap">
        { "imports": { "@polymesh/dart-wasm/web": "./node_modules/@polymesh/dart-wasm/web/polymesh_dart_wasm.js" } }
    </script>
</head>
<body>
    <button id="createKeys">Create keys</button>
    <pre id="output"></pre>
    <script type="module">
        import init, { MasterSeed, generateMnemonic } from '@polymesh/dart-wasm/web';

        await init(); // loads polymesh_dart_wasm_bg.wasm from next to the module

        document.getElementById('createKeys').onclick = () => {
            const seed = MasterSeed.fromMnemonic(generateMnemonic());
            const keys = seed.deriveAccountKeys(0);
            seed.clear();
            const pubKeys = keys.publicKeys();
            document.getElementById('output').textContent =
                'Account public key: ' + pubKeys.accountPublicKey().toHex() + '\n' +
                'Encryption public key: ' + pubKeys.encryptionPublicKey().toHex();
            keys.clear();
        };
    </script>
</body>
</html>
```

```bash
python3 -m http.server 8000   # then open http://localhost:8000/
```

With a bundler, import `@polymesh/dart-wasm` instead, with no `init()`, and configure the bundler as in [Bundlers](README.md#bundlers).

### In TypeScript

The same types come with every build. Create `app.ts`:

```typescript
import { AccountKeys, AccountPublicKeys, MasterSeed, generateMnemonic } from '@polymesh/dart-wasm';

function main(): void {
    const mnemonic: string = generateMnemonic();
    const seed: MasterSeed = MasterSeed.fromMnemonic(mnemonic);
    const keys: AccountKeys = seed.deriveAccountKeys(0);
    seed.clear();
    const pubKeys: AccountPublicKeys = keys.publicKeys();

    console.log('Account key:', pubKeys.accountPublicKey().toHex());
    console.log('Encryption key:', pubKeys.encryptionPublicKey().toHex());
}

main();
```

The `.d.ts` uses `Symbol.dispose`, so the compiler needs the `esnext` library (or `esnext.disposable`), or `@types/node`, which also declares it; here `dom` supplies `console` without `@types/node`:

```bash
tsc --module commonjs --target es2022 --lib esnext,dom app.ts
node app.js
```

The repository's [`examples/node-example-typescript.ts`](https://github.com/PolymeshAssociation/confidential-assets-wasm/blob/main/examples/node-example-typescript.ts) is this program, type-checked by `npm run examples:check`.

## The transaction flow

Every transaction that changes an account's confidential balance follows the same steps:

1. Read the account's current curve tree path from the chain.
2. Build the proof from the account's `AccountAssetState`. The state now holds the result as a **pending state**.
3. Submit the proof with your chain client.
4. Commit or discard the pending state, by the transaction's outcome. Getting this step wrong loses track of the balance.

The program below takes an account from registration to a mint, a transfer and an auditor's view of it. The library has no chain client: `chain.*` stands for your own code, with Polkadot.js for example ([Chain clients](README.md#chain-clients)). It is not part of the library. `chain.submit(call, proofHex)` submits `confidentialAssets.<call>(proofHex)` and resolves with the outcome:

- `{ status: 'included', leafIndex, commitment, settlementRef }`: the transaction is in a block, and succeeded. `leafIndex` (a `bigint`) and `commitment` are from its `ConfidentialAssets.AccountStateUpdated` event, `settlementRef` from `SettlementCreated`.
- `{ status: 'refused', dispatchError }`: the transaction is in a block with a dispatch error, so it changed nothing on chain but the fee.
- `{ status: 'unknown' }`: the submission failed, the connection closed, or the client lost track of the transaction before it was in a block (or, if you wait for finality, finalized), or it is in a block but its result can't be read. It may have landed.

```javascript
import { LegBuilder, MasterSeed, SettlementBuilder } from '@polymesh/dart-wasm';

/** Throws unless `outcome` is `included`: for the transactions that leave no pending state. */
function included(outcome, what) {
  if (outcome.status !== 'included') {
    throw new Error(`${what}: ${outcome.status} ${outcome.dispatchError ?? ''}`);
  }
  return outcome;
}

/**
 * Builds a proof that spends `state` with `build`, submits it as `call`, and commits or discards
 * `state`'s pending state by the outcome. Every proof that leaves a pending state goes through it.
 */
async function transact(state, call, build) {
  const proof = build();
  const outcome = await chain.submit(call, proof.toHex());
  switch (outcome.status) {
    case 'included':
      state.commitPendingState(outcome.leafIndex, outcome.commitment);
      store.save(state.toBytes()); // persist after every commit
      return outcome;
    case 'refused':
      state.discardPendingState(); // nothing changed on chain
      throw new Error(`${call} refused: ${outcome.dispatchError}`);
    case 'unknown':
      // Keep the pending state: the transaction may have landed, or may still land. Before the
      // next proof, look up proof.nullifier() on chain. Once it is spent, replay the update
      // with state.applyObservedTransition (README "Recovering state"); once you know the
      // transaction didn't land (its mortal era has passed and the nullifier is unspent),
      // discard.
      throw new Error(`${call} outcome unknown: resync on nullifier ${proof.nullifier()}`);
  }
}

const seed = MasterSeed.fromMnemonic(mnemonic);
const keys = seed.deriveAccountKeys(0);
seed.clear();
const did = await chain.identity(); // the signer's identity (DID), 32 bytes

// 1. Register the account keys, once per account.
included(await chain.submit('registerAccounts', keys.accountRegistrationProof(did).toHex()), 'registerAccounts');

// 2. Register the account for the asset. A registration has no pending state: set the leaf index.
const registration = keys.accountAssetRegistration(assetId, did);
const registered = included(
  await chain.submit('registerAccountAssets', registration.batchedProof().toHex()),
  'registerAccountAssets',
);
const state = registration.accountAssetState();
state.setLeafIndex(registered.leafIndex);
store.save(state.toBytes());

// 3. Mint 1000 to the account (the asset's issuer mints to its own account).
// `chain.accountLeafPathAndRoot` returns an AccountLeafPathAndRoot, built with AccountLeafPathBuilder.
const path = await chain.accountLeafPathAndRoot(state.leafIndex());
await transact(state, 'mintAsset', () => state.assetMintingProof(keys, path, did, 1000n));

// 4. Transfer 250 to another account in a settlement, and affirm it as the sender.
// `chain.assetLeafPathAndRoot` returns an AssetLeafPathAndRoot, built with AssetLeafPathBuilder.
const assetPath = await chain.assetLeafPathAndRoot(assetId);
const builder = new SettlementBuilder('invoice 42', assetPath.rootBlock(), assetPath.root());
builder.addAssetPath(assetId, assetPath.path());
builder.addLeg(new LegBuilder(keys.publicKeys(), receiverPublicKeys, assetState, 250n));
const settlement = builder.build();
const created = included(await chain.submit('createSettlement', settlement.toHex()), 'createSettlement');

const leg = settlement.encryptedLegs().getLeg(0);
const senderPath = await chain.accountLeafPathAndRoot(state.leafIndex());
await transact(state, 'senderAffirmation', () =>
  state.senderAffirmationProof(
    keys,
    senderPath,
    { settlementRef: created.settlementRef, legId: 0 },
    leg,
    // the leg must be for this asset, amount and receiver
    { assetId, amount: 250n, receiver: receiverPublicKeys.encryptionPublicKey() },
  ),
);

// 5. An auditor of the asset reads the legs with its encryption key pair.
const legs = settlement.encryptedLegs().tryDecryptAsMediatorOrAuditor(auditorKeys.encryptionKeyPair(), {
  maxAmount: totalSupply, // bounds the decryption time
});
for (let i = 0; i < legs.legCount(); i++) {
  const decrypted = legs.getLeg(i); // undefined if this key can't decrypt leg i
  if (decrypted) console.log(i, decrypted.role, decrypted.assetId, decrypted.amount); // amount is a bigint
}
```

The receiver affirms the same way (`receiverAffirmationProof`), and so does a mediator (`AccountKeys.mediatorAffirmationProof`). Once the settlement has executed, the receiver claims (`receiverClaimProof`) and the sender updates its counter (`senderCounterUpdateProof`), each through the same `transact` step. [Flows](README.md#flows) lists the other transactions, and [Pending state](README.md#pending-state-commit-or-discard) states the rule for `PolymeshSigner`'s error codes.

The repository's examples run this flow against a local development chain: [`examples/node-example.js`](https://github.com/PolymeshAssociation/confidential-assets-wasm/blob/main/examples/node-example.js) (mint, affirm, claim, counter update) and [`examples/node-example-instant-and-revert.js`](https://github.com/PolymeshAssociation/confidential-assets-wasm/blob/main/examples/node-example-instant-and-revert.js) (instant affirmations, a revert, and a refused transaction whose pending state is discarded), and [`examples/node-example-instant-settlement.js`](https://github.com/PolymeshAssociation/confidential-assets-wasm/blob/main/examples/node-example-instant-settlement.js) (instant settlements, created and settled in one transaction). They use the `PolymeshClient` build from source; [DEVELOPMENT.md](https://github.com/PolymeshAssociation/confidential-assets-wasm/blob/main/DEVELOPMENT.md#integration-tests-against-a-local-chain) explains how to run them.

## Next steps

- [README.md](README.md): the rules every integration follows, [troubleshooting](README.md#troubleshooting), and the [examples](README.md#examples).
- [`docs/RECOVERY.md`](docs/RECOVERY.md): rebuilding a lost account state from the chain.
- [`docs/KEY_FILE_FORMAT.md`](docs/KEY_FILE_FORMAT.md): the encrypted key file.
- [MIGRATION.md](MIGRATION.md): upgrading from DART v0.1.
- The [P-DART paper](https://assets.polymesh.network/P-DART-v1.pdf): the protocol.
- [GitHub Issues](https://github.com/PolymeshAssociation/confidential-assets-wasm/issues): questions and bugs.
