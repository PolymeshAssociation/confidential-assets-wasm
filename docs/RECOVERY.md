# Recovering an account asset state

An `AccountAssetState` is the only record of an account's confidential balance for one asset, and the chain stores only commitments to it. A host that loses it (a cleared browser, a new device, bytes saved by a pre-v1 build, which `AccountAssetState.fromBytes` rejects with `UnsupportedStateVersion`) can rebuild it from the account keys and the chain's public state updates. This guide walks through that loop with the library's APIs. The design behind it, and what the indexer must store, is the recovery design: `docs/ACCOUNT_STATE_RECOVERY.md` in the `confidential-assets-ui` repository, sections 1.4, 2 and 3. The library's native test `src/recovery/walkthrough_tests.rs` runs the same loop over real proofs.

## What the host needs

- The account's `AccountKeys` (from the mnemonic: `MasterSeed.fromMnemonic(mnemonic).deriveAccountKeys(account)`, or from an encrypted key file).
- The asset ID, the identity (DID) the account registered for the asset with, and the registration's nullifier counter (`0` unless the host passed another `counter` to `accountAssetRegistration`).
- A source of the chain's account state updates, normally an indexer, with for each update: the nullifier it spent, its `ConfidentialAccountStateUpdateKind`, the leaf (commitment) it inserted and that leaf's index, and the amount for a mint or the encrypted leg for a settlement update.
- A way to read the chain's account leaf at an index and whether a nullifier is spent (an RPC node, or the indexer if it is current).

The functions `indexer.*` and `chain.*` below stand for those sources; they are not part of the library.

**Hex form.** The library returns nullifiers and commitments as `0x` followed by lowercase hex (`nullifier()`, `commitment()`, `upcomingNullifiers`), and the host's lookups compare them as plain strings. Store them in that form in the indexer, or convert before comparing: `0xAB…` or a bare `ab…` won't match. `tests/vectors/recovery-v1.json` pins the nullifiers, prefixes and commitments of five derived states, for indexers to test against.

## Step 1: derive the registration state

`deriveAccountAssetState` returns, from the keys alone, the state the registration created: the same state `accountAssetRegistration(assetId, did, counter)` returned, with no pending state and no leaf index. Its commitment is the leaf the registration inserted, so the host finds that leaf on chain and sets its index.

```javascript
import { nullifierPrefix, SettlementLegEncrypted } from '@polymesh/dart-wasm';

const state = keys.deriveAccountAssetState(assetId, did, counter); // counter: usually 0
const registration = await indexer.findLeafByCommitment(state.commitment());
if (registration === undefined) throw new Error('This account was never registered for the asset');
state.setLeafIndex(BigInt(registration.leafIndex)); // leaf indices are bigints
```

## Step 2: replay the updates, in order

Every later state is spent by a nullifier that depends only on the keys and the registration, so the host can compute the next nullifiers before it knows anything else about the account's history: `state.upcomingNullifiers(count)` returns the current state's nullifier and the next `count - 1` (`count` from 1 to 256), whatever the updates were. The host looks the updates up by those nullifiers and replays each one with `applyObservedTransition`, which accepts an update only if applying it to the state reproduces the update's commitment exactly.

```javascript
const BATCH = 32;

for (;;) {
  const upcoming = state.upcomingNullifiers(BATCH);
  // Privacy: asking a service you don't run for exact nullifiers tells its operator which
  // updates, and which future transactions, are yours. Fetch whole 16-bit buckets instead.
  const prefixes = [...new Set(upcoming.map(nullifierPrefix))];
  const bucket = new Map(
    (await indexer.updatesByNullifierPrefix(prefixes)).map((u) => [u.nullifier, u]),
  );

  let replayed = 0;
  for (const nullifier of upcoming) {
    const update = bucket.get(nullifier);
    if (update === undefined) break; // no update spent this state: it is the latest
    state.applyObservedTransition({
      kind: update.kind,                     // 'AssetMinting', 'SenderAffirmation', ...
      amount: amountOf(update),              // see below
      newCommitment: update.newCommitment,   // the leaf the update inserted
      leafIndex: BigInt(update.leafIndex),
    });
    replayed++;
  }
  if (replayed < upcoming.length) break; // the loop found the latest state
}
```

`amount` is the amount the update moved, or nothing for the kinds that move none:

| `kind` | `amount` |
|---|---|
| `AssetMinting` | The minted amount |
| `SenderAffirmation`, `ReceiverClaim`, `SenderRevertAffirmation`, `InstantSenderAffirmation`, `InstantReceiverAffirmation` | The leg's amount, decrypted with the account's keys |
| `ReceiverAffirmation`, `SenderUpdateCounter`, `ReceiverRevertAffirmation` | None: leave it out (or pass `null`) |

```javascript
function amountOf(update) {
  switch (update.kind) {
    case 'AssetMinting':
      return BigInt(update.mintAmount);
    case 'ReceiverAffirmation':
    case 'SenderUpdateCounter':
    case 'ReceiverRevertAffirmation':
      return undefined;
    default: {
      // Indexers usually store the leg's bare payload; fromHex reads the SCALE encoding.
      const leg = SettlementLegEncrypted.fromBareHex(update.encryptedLeg).tryDecrypt(keys);
      if (leg === undefined) throw new Error('The update names a leg this account is not a party to');
      return leg.amount; // a bigint
    }
  }
}
```

**What is verified.** An update is accepted only if it reproduces its commitment, so the recovered balance, counter and randomness are right: a wrong or malicious indexer can stop recovery but can't make the host adopt a wrong state. On any error nothing changes. Stop and investigate on:

- `CommitmentMismatch`: the update doesn't follow the state (a wrong kind or amount, an update out of order, or a corrupt row).
- `UnknownTransitionKind`: a `kind` this library doesn't know (a newer chain).
- `InvalidInput`: a field of the wrong type (a `number` leaf index, a missing or forbidden `amount`) or an `AccountAssetRegistration` row, which step 1 already covers.
- `DecodeFailed`: a commitment that isn't 32 bytes of hex.

**What is not verified.** The leaf index is taken as given. A wrong one can't move funds (the next proof against it fails), but step 3 checks it before the state is saved.

## Step 3: check before persisting

When no update matches the next nullifier, the state is the latest one the source knows. Before saving it:

```javascript
// The latest state must be unspent. If the indexer is behind the chain, wait and retry.
if (await chain.isNullifierSpent(state.nullifier())) throw new Error('The indexer is behind: retry');
// The chain's leaf at the recovered index must be this state's commitment.
if ((await chain.accountLeaf(state.leafIndex())) !== state.commitment()) {
  throw new Error('The leaf index is wrong');
}
save(state.toBytes()); // AccountAssetState.fromBytes restores it
```

`state.balance()` (a `bigint`) and `state.counter()` (the legs this account affirmed and hasn't finished) now match the chain.

## Step 4: incoming legs the account hasn't acted on

Updates exist only for what the account did. A leg sent to the account that it hasn't affirmed yet left no update under its nullifiers, so the host scans the open settlements' legs for its own. `identifyRole` decrypts only a leg's sender and receiver keys, which costs the same whatever the amount, so the host calls `tryDecrypt` (whose discrete-log search grows with the amount) only for its own legs:

```javascript
for (const row of await indexer.openLegs(assetId)) {
  let encrypted, role;
  try {
    encrypted = SettlementLegEncrypted.fromBareHex(row.encryptedLeg);
    role = encrypted.identifyRole(keys);
  } catch (e) {
    continue; // DecodeFailed: a malformed leg; catch per leg so one bad row doesn't stop the scan
  }
  if (role === undefined) continue; // not a party (a mediator or auditor of the leg is neither)
  const leg = encrypted.tryDecrypt(keys);
  pending.push({ settlementRef: row.settlementRef, legId: row.legId, role, amount: leg?.amount });
}
```

`identifyRole` returns `"Sender"` when the account is both sender and receiver, because DART checks the sender first. Such a leg owes the receiver's actions too: `tryDecrypt` gives the account's encryption key as both `leg.sender` and `leg.receiver`. A mediator finds its legs with `tryDecryptAsMediatorOrAuditor(keys.encryptionKeyPair(), { affirmationKey })` or `mediatorIndex`.

## Trustee recovery

An account that registers with a trustee key (`accountAssetRegistration(assetId, did, counter, trusteeKey)`) escrows its registration state's `rho` and `randomness` to the asset's trustee, the holder of the matching `sk_T`. The trustee rebuilds the state without the account's keys, in four steps:

1. **Get the registration proof.** Take it from a registration the chain accepted: it is the argument of the chain's `registerAccountAssets` extrinsic, and `BatchedAccountAssetRegistrationProof.fromHex(hex).proofs()` splits a batched argument into single proofs. `proof.hasTrusteeEscrow()` says whether a proof holds an escrow. `recoverAccountAssetState` doesn't verify the proof.
2. **Decrypt `rho` and `randomness`.** `trusteeKeyPair.recoverAccountAssetState(proof, did)` decrypts the escrow and checks that the rebuilt state opens the proof's commitment. It returns a `TrusteeRecovery`: `recovery.rho()` and `recovery.randomness()` are the scalars as hex, and `recovery.accountAssetState()` is the registration state they open, with no leaf index. A proof with no escrow throws `InvalidInput`, an escrow to another key `DecryptFailed`, and a wrong DID `CommitmentMismatch`.
3. **Set the leaf index.** The registration event (`AccountAssetRegistered`) names the leaf the proof inserted: `state.setLeafIndex(BigInt(leafIndex))`, and `state.commitment()` must equal that leaf's commitment.
4. **Replay the updates** (step 2 above), finding each by its nullifier under `state.upcomingNullifiers`. Mint amounts are public. A settlement update's amount is inside the encrypted leg: the trustee needs one of the leg's auditors or mediators to decrypt it, once per leg:

```javascript
const leg = SettlementLegEncrypted.fromBareHex(update.encryptedLeg)
  .tryDecryptAsMediatorOrAuditor(auditorKeyPair, {});
amount = leg.amount; // a bigint
```

With every amount in hand, `applyObservedTransition` replays the updates exactly as for the account's own keys, and step 3's checks apply unchanged: the recovered state's next nullifier is unspent and the chain leaf at its index is its commitment.

## Fee accounts

A fee account state recovers the same way, with no decryption: top-up and payment amounts are public in the updates.

1. **Derive the registration state.** `keys.deriveFeeAccountState(amount, did)` returns the state `feeAccountRegistration(amount, did)` created, where `amount` is the registration's initial balance, from its `FeeAccountStateUpdated` event. Its commitment is the fee tree leaf the registration inserted: find it and `setLeafIndex`.
2. **Replay the updates.** `feeState.upcomingNullifiers(count)` gives the nullifiers the next updates publish, entry 0 being `feeState.nullifier()`. Look each update up by nullifier and replay it with `applyObservedTransition`, whose kinds are `"FeeAccountTopup"` and `"FeePayment"` and whose `amount` is the update's public amount:

```javascript
const upcoming = feeState.upcomingNullifiers(32);
for (const update of updates) {
  feeState.applyObservedTransition({
    kind: update.kind, // 'FeeAccountTopup' or 'FeePayment'
    amount: update.amount,
    newCommitment: update.newCommitment,
    leafIndex: BigInt(update.leafIndex),
  });
}
```

An update is accepted only if it reproduces its commitment, as in step 2 above; on any error nothing changes. The checks of step 3 apply unchanged, against the fee tree leaf at the state's index.

## Resyncing a pending state

The same replay fixes a state whose transaction landed but was never committed, for example after a client-side failure that left the outcome unknown ([Pending state](../README.md#pending-state-commit-or-discard) says which outcomes those are). The proof says what update it makes: `proof.nullifier()` is the nullifier it spends and `proof.updatedCommitment()` the leaf it inserts. Look the nullifier up; if the update is there with that commitment, replay it with `applyObservedTransition` (which drops the pending state), and if the chain never recorded it, call `discardPendingState()`.

```javascript
const update = await indexer.updateByNullifier(proof.nullifier());
if (update === undefined) {
  state.discardPendingState(); // only once you know the transaction didn't land
} else {
  state.applyObservedTransition({
    kind: proof.updateKind(),
    amount: amountOf(update),
    newCommitment: update.newCommitment, // equals proof.updatedCommitment()
    leafIndex: BigInt(update.leafIndex),
  });
}
```
