use crate::WasmError;
use bounded_collections::{BoundedBTreeMap, BoundedBTreeSet, TryCollect};
use std::cell::Cell;

use crate::polymesh_api::{
    types::polymesh_primitives::{
        identity_claim::{Claim, Scope},
        secondary_key::KeyRecord,
    },
    Api,
};
use futures_util::lock::Mutex;
use polymesh_api_client::{AccountId, DefaultSigner, Signer};
use polymesh_dart::{
    curve_tree::FeeAccountTreeConfig, AccountPublicKey as NativeAccountPublicKey,
    AssetKeys as NativeAssetKeys, BatchCompressedCurveTreeRoots,
    BatchedAccountAssetRegistrationProof, EncryptionPublicKey as NativeEncryptionPublicKey,
    FEE_ACCOUNT_TREE_L, FEE_ACCOUNT_TREE_M,
};
use wasm_bindgen::prelude::*;

use crate::convert::{
    block_hash_to_js, did_to_js, parse_account_public_keys, parse_asset_data, parse_bool,
    parse_did, parse_encryption_public_key, parse_list, parse_string, parse_u8,
};
use crate::AssetMintingProof;
use crate::WasmResult;
use crate::{
    keys::AccountRegistrationProof, AccountAssetRegistrationProof,
    BatchedFeeAccountRegistrationProof, BatchedFeeAccountTopupProof, BatchedProofs,
    FeePaymentWithBatchedProofs, InstantReceiverAffirmationProof, InstantSenderAffirmationProof,
    InstantSettlementProof, ReceiverAffirmationProof, ReceiverClaimProof,
    ReceiverRevertAffirmationProof, SenderAffirmationProof, SenderCounterUpdateProof,
    SenderRevertAffirmationProof, SettlementProof,
};
use crate::{DidLike, IdentityId, MediatorAffirmationProof, TextOrBytes};

use super::curve_tree::FeeAccountTreeRoot;
use super::results::{
    AccountStateResult, CreateAssetResult, CreateSettlementResult, FeeAccountStateResult,
    InstantSettlementResult, RelayerSubmitResult,
};
use super::{from_chain, to_chain};

/// A signer for submitting transactions to the Polymesh blockchain.
///
/// This type manages signing transactions and submitting them to the Polymesh network.
/// It uses a keypair derived from a seed phrase to sign transactions and associate them
/// with a blockchain account. The signer can be used to:
/// - Query the associated account identity (DID)
/// - Register confidential account keys
/// - Create and manage confidential assets
/// - Mint assets
/// - Create and affirm settlements
/// - Claim assets from settlements
///
/// # Finalization
/// By default, all transactions wait for finalization. This can be disabled via the `finalize`
/// setter for faster testing (transactions return as soon as they're included in a block).
///
/// # Concurrent calls
/// Transactions from one `PolymeshSigner` run one at a time: a call made while another is pending
/// waits until the earlier transaction is in a block, then submits with the next nonce. Waiting
/// calls go in no guaranteed order, so await each call when the order matters. A transaction that
/// never reaches a block holds up the signer's later calls until the node drops it. Calls from
/// different signers, or from two `PolymeshSigner`s of the same account, don't wait for each
/// other; two signers of one account can take the same nonce.
///
/// # Errors
/// A transaction rejects with one of three codes, which say what to do with a pending account state
/// (README "Pending state"):
/// * `TransactionRefused`: the chain refused it (a dispatch error, named by the error's
///   `dispatchError`, such as `'ConfidentialAssets.SettlementAlreadyExecuted'`). It is in a block
///   but changed nothing on chain apart from the fee: discard the pending state.
/// * `Chain`: the outcome is unknown. The submission failed, the connection closed, or the node
///   stopped reporting the transaction before it was in a block (or finalized), so it may or may
///   not have landed: keep the pending state and look the proof's `nullifier()` up. A missing
///   result event is `Chain` too, naming the block the transaction is in.
/// * Any other code (`Internal`, or the argument parsers' `InvalidInput` and `DecodeFailed`):
///   nothing was submitted, so discard the pending state.
///
/// Both outcomes in a block are final only when the signer finalizes (`finalize`, the default).
/// With `finalize = false`, the block can still be retracted, and the transaction can then land,
/// or be refused, in another block.
///
/// # Example
/// ```javascript
/// const client = await PolymeshClient.connect("ws://localhost:9944");
/// let signer = client.newSigner("//TestAccount");
///
/// // Check the signer's account ID
/// console.log('Account:', signer.accountId());
///
/// // Query or create the identity
/// let did = await signer.identity();
/// if (did === null) {
///     await client.onboardSigner(signer); // development chains, `dev-helpers` builds only
///     did = await signer.identity();
/// }
/// console.log('DID:', did);
///
/// // Register confidential account keys
/// const keys = MasterSeed.fromMnemonic(mnemonic).deriveAccountKeys(0);
/// const proof = keys.accountRegistrationProof(did);
/// await signer.registerAccount(proof);
/// ```
#[wasm_bindgen]
pub struct PolymeshSigner {
    /// Held from signing until the transaction is in a block (see `submit`), so concurrent
    /// calls take sequential nonces.
    pub(crate) signer: Mutex<DefaultSigner>,
    pub(crate) account: AccountId,
    pub(crate) api: Api,
    /// A `Cell`, so that every binding takes `&self`: wasm-bindgen holds a binding's borrow for
    /// as long as its future runs, and a binding taking `self` mutably, called while another is
    /// pending, throws its uncoded "recursive use of an object" error.
    pub(crate) finalize: Cell<bool>,
}

impl PolymeshSigner {
    /// Create a new `PolymeshSigner` from a keypair, API connection, and finalization preference.
    ///
    /// # Arguments
    /// * `signer` - A `DefaultSigner` containing the keypair for signing transactions.
    /// * `api` - A reference to the `Api` connection to the Polymesh node.
    /// * `finalize` - Whether to wait for transaction finalization (true) or just block inclusion
    ///   (false).
    ///
    /// # Returns
    /// A new `PolymeshSigner` instance ready to submit transactions.
    pub fn new(signer: DefaultSigner, api: &Api, finalize: bool) -> Self {
        PolymeshSigner {
            account: signer.account(),
            signer: Mutex::new(signer),
            api: api.clone(),
            finalize: Cell::new(finalize),
        }
    }

    /// Onboard a new account to the blockchain (development/test chains only).
    ///
    /// This is an internal utility method used by `PolymeshClient.onboardSigner()`, signed by
    /// Alice, the development chain's CDD provider. It performs the necessary steps to add a new
    /// account to a dev chain:
    /// 1. Registers a CDD (Customer Due Diligence) identity for the account
    /// 2. Funds the account with 100,000 POLYX for transaction fees, transferred from this signer
    ///
    /// The two calls go in one `utility.batch_all`, so they land together or not at all: a failed
    /// inner call fails the transaction, as `TransactionRefused` naming the inner call's dispatch
    /// error (`Identity.AlreadyLinked` for an account that already has an identity). The funding
    /// is a plain transfer, not a `sudo.sudo(balances.force_set_balance(..))`: `sudo` reports
    /// success even when its inner call fails, so a batch holding it could land without funding
    /// the account.
    ///
    /// # Arguments
    /// * `account_id` - The blockchain account ID to onboard.
    ///
    /// # Errors
    /// * `TransactionRefused` if the chain refuses the batch or one of its calls, `Chain` if the
    ///   outcome is unknown, and `Internal` if a call couldn't be built.
    #[cfg(feature = "dev-helpers")]
    pub(crate) async fn onboard_signer(&self, account_id: AccountId) -> WasmResult<()> {
        let call = (|| {
            let calls = vec![
                // Onboard the new signer with a DID and CDD.
                self.api
                    .call()
                    .identity()
                    .cdd_register_did_with_cdd(account_id, vec![], None)?
                    .into(),
                // Fund the new signer with some POLYX for fees.
                self.api
                    .call()
                    .balances()
                    .transfer_keep_alive(
                        account_id.into(),
                        100_000_000_000, // 100,000 POLYX
                    )?
                    .into(),
            ];
            self.api.call().utility().batch_all(calls)
        })();
        self.submit("onboard signer", call).await?;
        Ok(())
    }

    /// Add a `KnowYourCustomer(Custom(scope))` claim to `did` for each scope, issued by this
    /// signer's identity, in one `utility.batch_all`. A call that can't be built is `Internal`.
    pub(crate) async fn add_custom_kyc_claims(
        &self,
        did: IdentityId,
        scopes: Vec<Vec<u8>>,
    ) -> WasmResult<()> {
        let call = (|| {
            let calls = scopes
                .into_iter()
                .map(|scope| {
                    Ok(self
                        .api
                        .call()
                        .identity()
                        .add_claim(
                            did.into(),
                            Claim::KnowYourCustomer(Scope::Custom(scope)),
                            None,
                        )?
                        .into())
                })
                .collect::<polymesh_api_client::Result<Vec<_>>>()?;
            self.api.call().utility().batch_all(calls)
        })();
        self.submit("role claims", call).await?;
        Ok(())
    }

    /// Query the Polymesh identity (DID) associated with this signer's account.
    ///
    /// Internal utility method that checks the blockchain to see if this account
    /// has an associated Polymesh identity (DID). Returns `None` if the account
    /// hasn't been onboarded yet.
    ///
    /// # Returns
    /// `Some(did)` if the account has an identity, `None` otherwise.
    ///
    /// # Errors
    /// * Throws if the blockchain query fails.
    pub async fn get_did(&self) -> WasmResult<Option<IdentityId>> {
        let key_records = self
            .api
            .query()
            .identity()
            .key_records(self.account)
            .await
            .map_err(|e| WasmError::chain(format!("Failed to query identity: {}", e)))?;

        match key_records {
            Some(KeyRecord::PrimaryKey(did) | KeyRecord::SecondaryKey(did)) => Ok(Some(did.into())),
            _ => Ok(None),
        }
    }
}

#[wasm_bindgen]
impl PolymeshSigner {
    /// Get the signer's account ID.
    ///
    /// The account ID is the blockchain address derived from the signer's keypair.
    /// This is used to sign transactions and is distinct from the Polymesh identity (DID).
    ///
    /// # Returns
    /// The account ID as an SS58 address (e.g., `"5GrwvaEF..."`).
    ///
    /// # Example
    /// ```javascript
    /// const signer = client.newSigner("//TestAccount");
    /// console.log('Account ID:', signer.accountId());
    /// ```
    #[wasm_bindgen(js_name = accountId, unchecked_return_type = "string")]
    pub fn account_id(&self) -> JsValue {
        JsValue::from_str(&self.account.to_string())
    }

    /// Get the signer's account ID as its 32 bytes: the `submitter` to build the proofs of an
    /// `InstantSettlementProof` with when this signer submits it.
    ///
    /// # Example
    /// ```javascript
    /// const submitter = signer.accountIdBytes();
    /// const settlement = settlementBuilder.build(submitter);
    /// ```
    #[wasm_bindgen(js_name = accountIdBytes)]
    pub fn account_id_bytes(&self) -> Vec<u8> {
        self.account.0.to_vec()
    }

    /// Set whether to finalize transactions.
    ///
    /// When set to `true` (default), transactions wait for finalization before returning.
    /// When set to `false`, transactions return after being included in a block (faster but
    /// weaker guarantees).
    ///
    /// The setting applies to the calls made after it is set. A call already pending keeps the
    /// setting it was made with.
    ///
    /// # Arguments
    /// * `finalize` - Boolean value indicating whether to wait for finalization. Anything but a
    ///   `boolean`, such as `"false"`, `0` or a Polkadot.js `bool` Codec, throws `InvalidInput`
    ///   naming `finalize`, and the setting is unchanged.
    ///
    /// # Example
    /// ```javascript
    /// signer.finalize = false; // Return after block inclusion (faster for testing)
    /// signer.finalize = true;  // Wait for finalization (safer for production)
    /// ```
    #[wasm_bindgen(setter)]
    pub fn set_finalize(
        &self,
        #[wasm_bindgen(unchecked_param_type = "boolean")] finalize: JsValue,
    ) -> Result<(), JsValue> {
        self.finalize.set(parse_bool(&finalize, "finalize")?);
        Ok(())
    }

    /// Query the signer's Polymesh identity DID (Decentralized Identifier), if any.
    ///
    /// An account can be associated with a Polymesh identity (DID) which is used for
    /// legal/compliance identity on the blockchain. This method retrieves the DID associated
    /// with this signer's account.
    ///
    /// # Returns
    /// The DID as `0x` hex, or `null` if the account has no identity.
    ///
    /// # Errors
    /// * Rejects with `Chain` if the query fails.
    ///
    /// # Example
    /// ```javascript
    /// let did = await signer.identity();
    /// if (did === null) {
    ///     console.log('Account has no identity, onboarding...');
    ///     await client.onboardSigner(signer); // development chains, `dev-helpers` builds only
    ///     did = await signer.identity();
    /// }
    /// console.log('Identity DID:', did);
    /// ```
    #[wasm_bindgen(js_name = identity, unchecked_return_type = "string | null")]
    pub async fn identity(&self) -> Result<JsValue, JsValue> {
        let did = self.get_did().await?;
        match did {
            Some(did) => Ok(did_to_js(&did)),
            _ => Ok(JsValue::NULL),
        }
    }

    /// Add the default DART role claims to an identity, issued by this signer's identity.
    ///
    /// Adds `KnowYourCustomer(Custom("DART:<Role>"))` for each role. The pallet only counts claims
    /// from the role's trusted issuers, so this signer's identity must be one of them. Each role's
    /// required claim and trusted issuers are stored in `confidentialAssets.requiredClaims(role)`.
    /// If `requiredClaims(Mediator)` is unset, mediators are checked against
    /// `requiredClaims(Auditor)`, so they need the `"Auditor"` claim.
    ///
    /// # Arguments
    /// * `did` - The identity receiving the claims, as a hex string or 32-byte array.
    /// * `roles` - Any of `"AssetCreator"`, `"Auditor"` and `"Mediator"`.
    ///
    /// # Errors
    /// * Rejects with `InvalidInput` if `did` is malformed, or `roles` isn't an array of strings,
    ///   is empty, or holds an unknown role.
    /// * Rejects with `TransactionRefused` if the chain refuses the transaction, and `Chain` if its
    ///   outcome is unknown; messages start `Failed to add role claims: `.
    ///
    /// # Example
    /// ```javascript
    /// const trustedIssuer = client.newSigner(issuerMnemonic);
    /// await trustedIssuer.addConfidentialRoleClaims(assetIssuerDid, ["AssetCreator"]);
    /// ```
    #[wasm_bindgen(js_name = addConfidentialRoleClaims)]
    pub async fn add_confidential_role_claims(
        &self,
        did: DidLike,
        #[wasm_bindgen(unchecked_param_type = "string[]")] roles: JsValue,
    ) -> Result<(), JsValue> {
        let did = parse_did(&did)?;
        let scopes = parse_role_claim_scopes(&roles)?;
        self.add_custom_kyc_claims(did, scopes)
            .await
            .map_err(|e| e.with_context("Failed to add role claims"))?;
        Ok(())
    }

    /// Register DART account keys and link them to this signer's Polymesh identity.
    ///
    /// This transaction registers the confidential account keys on-chain, creating a mapping
    /// between the account's public key and the signer's Polymesh identity (DID).
    /// After registration, the account can participate in confidential asset transactions.
    ///
    /// # Arguments
    /// * `proof` - An `AccountRegistrationProof` generated from
    ///   `AccountKeys.accountRegistrationProof()`.
    ///
    /// # Returns
    /// The hash, as `0x` hex, of the block the transaction is in: the finalized block if the
    /// signer finalizes.
    ///
    /// # Errors
    /// * Rejects with `TransactionRefused` if the chain refuses it, for example when the proof
    ///   doesn't verify.
    /// * Rejects with `Chain` if the submission fails or the outcome is unknown.
    ///
    /// # Example
    /// ```javascript
    /// const keys = MasterSeed.fromMnemonic(mnemonic).deriveAccountKeys(0);
    /// const proof = keys.accountRegistrationProof(myDid);
    /// const blockHash = await signer.registerAccount(proof);
    /// console.log('Account registered at block:', blockHash);
    /// ```
    #[wasm_bindgen(js_name = registerAccount, unchecked_return_type = "string")]
    pub async fn register_account(
        &self,
        proof: &AccountRegistrationProof,
    ) -> Result<JsValue, JsValue> {
        let call = self
            .api
            .call()
            .confidential_assets()
            .register_accounts(to_chain(&proof.inner)?);
        let tx = self.submit("register account", call).await?;
        Ok(block_hash_to_js(&tx.block_hash))
    }

    /// Create a new confidential asset on-chain.
    ///
    /// This transaction creates a new DART confidential asset.
    /// The asset can be minted, transferred, and traded while maintaining confidentiality.
    /// Only the specified mediators and auditors can decrypt transaction details.
    ///
    /// # Arguments
    /// * `name` - The name of the asset (string). A value that isn't a string rejects with
    ///   `InvalidInput`.
    /// * `symbol` - The ticker symbol for the asset (string). A value that isn't a string rejects
    ///   with `InvalidInput`.
    /// * `decimals` - The number of decimal places for the asset: a `number` that is an integer
    ///   from 0 to 255. Anything else rejects with `InvalidInput` naming `decimals`.
    /// * `mediators` - Array of `AccountPublicKeys` (`keys.publicKeys()`), one per mediator: the
    ///   account public key affirms the asset's legs and the encryption public key decrypts them.
    ///   Each element may be any `AccountPublicKeysLike`. Pass an empty array if no mediators are
    ///   needed.
    /// * `auditors` - Array of `EncryptionPublicKey` for auditors (each any
    ///   `EncryptionPublicKeyLike`). Auditors can decrypt and verify all transactions for this
    ///   asset. Pass an empty array if no auditors are needed.
    /// * `data` - Asset metadata/descriptor, stored on chain as bytes. Accepts:
    ///   - A string starting with `0x` or `0X`: hex-decoded (e.g., `"0x1234"` is the two bytes
    ///     `12 34`). Only one prefix is stripped, so `"0x0x12"` rejects.
    ///   - Any other string: its UTF-8 bytes. Unprefixed hex is text, so `"cafe"` is the four
    ///     bytes `63 61 66 65`, not `ca fe`.
    ///   - A `Uint8Array`: the raw bytes.
    ///   Invalid hex after a `0x`/`0X` prefix, numbers, arrays and other values reject with
    ///   `InvalidInput`.
    ///
    /// The key objects in `mediators` and `auditors` are read, not consumed: they stay usable after
    /// the call. A `mediators` or `auditors` that isn't an array rejects with `InvalidInput`. An
    /// element that isn't a key rejects with the key parser's error: `InvalidInput`, or
    /// `DecodeFailed` for bytes or hex that don't decode to a key.
    ///
    /// # Errors
    /// * Rejects with `InvalidInput`, before anything is submitted, for too many mediators (`Too
    ///   many asset mediators: ...`) or auditors (`Too many asset auditors: ...`), or for more
    ///   encryption keys in all than an asset takes (`Invalid asset keys: ...`).
    /// * Rejects with `TransactionRefused` if the chain refuses it, for example `NameTooLong` for a
    ///   name over 100 bytes or `SymbolTooLong` for a symbol over 20.
    /// * Rejects with `Chain` if the submission fails or the outcome is unknown, or if the
    ///   transaction has no `AssetCreated` event (the message names its block).
    ///
    /// # Example
    /// ```javascript
    /// const issuer = client.newSigner("//TestIssuer");
    ///
    /// // Create an asset with one mediator and one auditor
    /// const mediatorKeys = new AccountPublicKeys({
    ///   accountPublicKey: "0x1234...",
    ///   encryptionPublicKey: "0x5678..."
    /// });
    /// const auditorKey = new EncryptionPublicKey("0x9abc...");
    /// const mediators = [mediatorKeys];
    /// const auditors = [auditorKey];
    /// const data = new TextEncoder().encode("My Confidential Asset"); // or "0x..." hex
    /// const result = await issuer.createAsset("My Asset", "MYA", 6, mediators, auditors, data);
    ///
    /// const assetId = result.assetId();
    /// const assetState = result.assetState();
    /// console.log('Asset ID:', assetId);
    /// console.log('Created at block:', result.blockHash());
    /// ```
    #[wasm_bindgen(js_name = createAsset)]
    pub async fn create_asset(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] name: JsValue,
        #[wasm_bindgen(unchecked_param_type = "string")] symbol: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number")] decimals: JsValue,
        #[wasm_bindgen(unchecked_param_type = "AccountPublicKeysLike[]")] mediators: JsValue,
        #[wasm_bindgen(unchecked_param_type = "EncryptionPublicKeyLike[]")] auditors: JsValue,
        data: TextOrBytes,
    ) -> Result<CreateAssetResult, JsValue> {
        let name = parse_string(&name, "name")?;
        let symbol = parse_string(&symbol, "symbol")?;
        let decimals = parse_u8(&decimals, "decimals")?;
        let mediators = parse_list(
            &mediators,
            "mediators",
            "AccountPublicKeys",
            parse_account_public_keys,
        )?;
        let auditors = parse_list(
            &auditors,
            "auditors",
            "EncryptionPublicKey",
            parse_encryption_public_key,
        )?;
        let (mediators, auditors, asset_keys) = bounded_asset_keys(
            mediators.into_iter().map(|k| (k.acct, k.enc)).collect(),
            auditors,
        )?;

        // `data` is a `Uint8Array`, a `0x` hex string, or any other string as UTF-8.
        let data = parse_asset_data(&data)?;

        // The chain's `Name` and `Symbol` are unbounded strings, so these conversions can't fail;
        // the pallet refuses a name over 100 bytes or a symbol over 20 (`NameTooLong`,
        // `SymbolTooLong`), as `TransactionRefused`.
        let call = self.api.call().confidential_assets().create_asset(
            to_chain(&name)?,
            to_chain(&symbol)?,
            decimals,
            to_chain(&mediators)?,
            to_chain(&auditors)?,
            data,
        );
        let tx = self.submit("create asset", call).await?;
        Ok(CreateAssetResult::from_included(&tx, asset_keys)?)
    }

    /// Register an account with a confidential asset.
    ///
    /// This transaction registers a confidential account for a specific asset, allowing the account
    /// to participate in that asset's transactions (minting, transfers, etc.). Each account must be
    /// registered for each asset separately.
    ///
    /// # Arguments
    /// * `proof` - An `AccountAssetRegistrationProof` generated from
    ///   `AccountKeys.accountAssetRegistration(assetId, did)`.
    ///
    /// # Errors
    /// * Rejects with `TransactionRefused` if the chain refuses it: the proof doesn't verify, the
    ///   asset doesn't exist, or the account is already registered for this asset.
    /// * Rejects with `Chain` if the submission fails or the outcome is unknown.
    ///
    /// # Example
    /// ```javascript
    /// const accountKeys = MasterSeed.fromMnemonic(mnemonic).deriveAccountKeys(0);
    /// const registration = accountKeys.accountAssetRegistration(assetId, myDid);
    /// const proof = registration.proof();
    ///
    /// const results = await issuer.registerAccountAsset(proof);
    /// console.log('Account registered at leaf index:', results.leafIndex());
    ///
    /// // Track the state locally. A registration has no pending state, so set the leaf index.
    /// const accountState = registration.accountAssetState();
    /// accountState.setLeafIndex(results.leafIndex());
    /// ```
    #[wasm_bindgen(js_name = registerAccountAsset)]
    pub async fn register_account_asset(
        &self,
        proof: &AccountAssetRegistrationProof,
    ) -> Result<AccountStateResult, JsValue> {
        // Wrap the proof in a batched proof.
        let proof = BatchedAccountAssetRegistrationProof::<()> {
            proofs: bounded_collections::BoundedVec::truncate_from(vec![proof.inner.clone()]),
        };
        let call = self
            .api
            .call()
            .confidential_assets()
            .register_account_assets(to_chain(&proof)?);
        let tx = self.submit("register account asset", call).await?;
        Ok(AccountStateResult::from_included(&tx)?)
    }

    /// Register fee accounts on-chain, funding each by its proof's amount.
    ///
    /// # Arguments
    /// * `batch` - A `BatchedFeeAccountRegistrationProof` from
    ///   `AccountKeys.feeAccountRegistration(amount, did)`, whose `batchedProof()` gives one
    ///   holding that single proof, merged with
    ///   `BatchedFeeAccountRegistrationProof.merge(...)` for several accounts.
    ///
    /// # Returns
    /// One `FeeAccountStateResult` per proof, in order: set each fee state's leaf index from
    /// its result (`feeAccountState.setLeafIndex(results[i].leafIndex())`).
    ///
    /// # Errors
    /// * Rejects with `TransactionRefused` if the chain refuses it: a proof doesn't verify
    ///   for this signer's identity, or a fee account is already registered.
    /// * Rejects with `Chain` if the submission fails or the outcome is unknown, or if the
    ///   transaction has no `FeeAccountStateUpdated` event for a proof (the message names its
    ///   block).
    #[wasm_bindgen(js_name = registerFeeAccounts)]
    pub async fn register_fee_accounts(
        &self,
        batch: &BatchedFeeAccountRegistrationProof,
    ) -> Result<Vec<FeeAccountStateResult>, JsValue> {
        let call = self
            .api
            .call()
            .confidential_assets()
            .register_fee_accounts(to_chain(&batch.inner)?);
        let tx = self.submit("register fee accounts", call).await?;
        Ok(FeeAccountStateResult::list_from_included(&tx)?)
    }

    /// Top up fee accounts on-chain, funding each by its proof's amount.
    ///
    /// # Arguments
    /// * `batch` - A `BatchedFeeAccountTopupProof` from `FeeAccountState.topupProof(...)`,
    ///   merged with `BatchedFeeAccountTopupProof.merge(...)` for several accounts.
    ///
    /// # Returns
    /// One `FeeAccountStateResult` per proof, in order: commit each fee state's pending state
    /// with its result.
    ///
    /// # Errors
    /// * Rejects with `TransactionRefused` if the chain refuses it: a proof doesn't verify for
    ///   this signer's identity, or a fee account isn't registered to it.
    /// * Rejects with `Chain` if the submission fails or the outcome is unknown, or if the
    ///   transaction has no `FeeAccountStateUpdated` event (the message names its block).
    #[wasm_bindgen(js_name = topupFeeAccounts)]
    pub async fn topup_fee_accounts(
        &self,
        batch: &BatchedFeeAccountTopupProof,
    ) -> Result<Vec<FeeAccountStateResult>, JsValue> {
        let call = self
            .api
            .call()
            .confidential_assets()
            .topup_fee_accounts(to_chain(&batch.inner)?);
        let tx = self.submit("fee account top-up", call).await?;
        Ok(FeeAccountStateResult::list_from_included(&tx)?)
    }

    /// Submit a batch of proofs in one transaction, signed by this signer.
    ///
    /// Every proof must have been built with `submitter` set to this signer's account
    /// (`accountId()` or `accountIdBytes()`), as the chain verifies the batch against it.
    ///
    /// # Arguments
    /// * `batch` - A `BatchedProofs` from `BatchedProofsBuilder`.
    ///
    /// # Returns
    /// An `AccountStateResult` per account state update the batch inserted, in order; empty
    /// for a batch of mediator affirmations alone.
    ///
    /// # Errors
    /// * Rejects with `TransactionRefused` if the chain refuses it: a proof doesn't verify for
    ///   this signer, or one of its settlements, legs or nullifiers is refused on chain.
    /// * Rejects with `Chain` if the submission fails or the outcome is unknown.
    #[wasm_bindgen(js_name = submitBatchedProofs)]
    pub async fn submit_batched_proofs(
        &self,
        batch: &BatchedProofs,
    ) -> Result<Vec<AccountStateResult>, JsValue> {
        let call = self
            .api
            .call()
            .confidential_assets()
            .submit_batched_proofs(to_chain(&batch.inner)?);
        let tx = self.submit("submit batched proofs", call).await?;
        Ok(AccountStateResult::list_from_included(&tx)?)
    }

    /// Submit a fee-paid batch as its relayer, and collect the payment from the fee account.
    ///
    /// Before submitting, it verifies the payment for this signer against the fee tree root at
    /// the payment's root block, read from the chain: a payment made out to another relayer
    /// (or a broadcast payment checked against the wrong account) rejects with `ProofFailed`
    /// and nothing is submitted, since the chain would charge this signer for a bad payment.
    ///
    /// # Arguments
    /// * `payment` - A `FeePaymentWithBatchedProofs` from `FeeAccountState.feePaymentProof(...)`,
    ///   naming this signer as its `relayer` (or a broadcast payment).
    ///
    /// # Returns
    /// A `RelayerSubmitResult`: the fee state to commit either way, whether the batch's proofs
    /// landed, and their account states when they did.
    ///
    /// # Errors
    /// * Rejects with `ProofFailed` if the payment doesn't verify for this signer.
    /// * Rejects with `TransactionRefused` if the chain refuses the extrinsic itself (for
    ///   example the fee nullifier was already spent).
    /// * Rejects with `Chain` if the root query fails or the chain has no fee tree root at
    ///   the payment's root block (the message names the block), if the submission fails, or
    ///   the outcome is unknown. `DecodeFailed` if the chain's fee root doesn't decode.
    #[wasm_bindgen(js_name = relayerSubmitBatchedProofs)]
    pub async fn relayer_submit_batched_proofs(
        &self,
        payment: &FeePaymentWithBatchedProofs,
    ) -> Result<RelayerSubmitResult, JsValue> {
        // Verify the fee payment for this signer before submitting, as the chain charges the
        // relayer for a bad one.
        let identity = (!payment.inner.is_broadcast).then_some(self.account.0);
        let root_block = payment.inner.fee_payment.root_block;
        let root = self
            .api
            .query()
            .confidential_assets()
            .fee_account_curve_tree_roots(root_block)
            .await
            .map_err(|e| {
                WasmError::chain(format!("Failed to query fee account tree root: {}", e))
            })?;
        let Some(root) = root else {
            return Err(WasmError::chain(format!(
                "The chain has no fee account tree root at block {}: build the fee payment from a current fee tree path",
                root_block
            ))
            .into());
        };
        let mut roots = BatchCompressedCurveTreeRoots::<
            FEE_ACCOUNT_TREE_L,
            FEE_ACCOUNT_TREE_M,
            FeeAccountTreeConfig,
        >::new();
        let root: FeeAccountTreeRoot = from_chain(&root.root)?;
        roots.push_root(root_block, &root).map_err(|e| {
            WasmError::proof_failed(format!(
                "The fee payment doesn't verify for this signer: {}",
                e
            ))
        })?;
        payment
            .inner
            .verify_fee_payment(
                &mut rand::rngs::OsRng,
                identity.as_ref().map(|a| &a[..]),
                roots,
            )
            .map_err(|e| {
                WasmError::proof_failed(format!(
                    "The fee payment doesn't verify for this signer: {}",
                    e
                ))
            })?;

        let call = self
            .api
            .call()
            .confidential_assets()
            .relayer_submit_batched_proofs(to_chain(&payment.inner)?);
        let tx = self.submit("relayer submit batched proofs", call).await?;
        Ok(RelayerSubmitResult::from_included(&tx)?)
    }

    /// Mint confidential asset tokens to an account.
    ///
    /// This transaction creates new tokens of a confidential asset and adds them to the account's
    /// balance. Only authorized issuers (typically the asset creator) can mint. The minting amount
    /// is hidden within the zero-knowledge proof.
    ///
    /// # Arguments
    /// * `proof` - An `AssetMintingProof` generated from
    ///   `AccountAssetState.assetMintingProof(keys, path, did, amount)`.
    ///
    /// # Errors
    /// * Rejects with `TransactionRefused` if the chain refuses it: the proof doesn't verify, or
    ///   the account is not registered for the asset.
    /// * Rejects with `Chain` if the submission fails or the outcome is unknown.
    ///
    /// # Example
    /// ```javascript
    /// const mintAmount = 1000000n; // BigInt for large amounts
    ///
    /// // Get the current leaf path
    /// const accountCurveTree = await client.getAccountCurveTree();
    /// const leafPath = await accountCurveTree.getLeafPathAndRoot(accountState.leafIndex());
    ///
    /// // Generate the minting proof
    /// const mintingProof = accountState.assetMintingProof(keys, leafPath, issuerDid, mintAmount);
    ///
    /// // Submit the minting transaction
    /// const results = await issuer.mintAsset(mintingProof);
    /// console.log('Minted at block:', results.blockHash());
    ///
    /// // Update the account state with the new leaf index
    /// accountState.commitPendingState(results.leafIndex(), results.commitment());
    /// console.log('New balance:', accountState.balance());
    /// ```
    #[wasm_bindgen(js_name = mintAsset)]
    pub async fn mint_asset(
        &self,
        proof: &AssetMintingProof,
    ) -> Result<AccountStateResult, JsValue> {
        let call = self
            .api
            .call()
            .confidential_assets()
            .mint_asset(to_chain(&proof.inner)?);
        let tx = self.submit("mint asset", call).await?;
        Ok(AccountStateResult::from_included(&tx)?)
    }

    /// Create a settlement from a settlement proof.
    ///
    /// This transaction creates a new settlement on-chain, which represents a proposed transfer
    /// (or multiple transfers across legs) of confidential assets. After creation, all parties
    /// involved (senders and receivers) must affirm their participation in the settlement,
    /// and then receivers can claim their assets.
    ///
    /// # Arguments
    /// * `proof` - A `SettlementProof` generated from `SettlementBuilder.build()`.
    ///
    /// # Errors
    /// * Rejects with `TransactionRefused` if the chain refuses it: the proof doesn't verify, or it
    ///   references assets that don't exist.
    /// * Rejects with `Chain` if the submission fails or the outcome is unknown, or if the
    ///   transaction has no `SettlementCreated` event (the message names its block).
    ///
    /// # Example
    /// ```javascript
    /// // Build the settlement proof
    /// const settlementBuilder =
    ///   new SettlementBuilder("My settlement", blockNumber, assetTreeRoot);
    /// settlementBuilder.addAssetPath(assetId, assetPath);
    ///
    /// const legBuilder = new LegBuilder(senderKeys, receiverKeys, assetState, transferAmount);
    /// settlementBuilder.addLeg(legBuilder);
    ///
    /// const proof = settlementBuilder.build();
    ///
    /// // Create the settlement on-chain
    /// const result = await issuer.createSettlement(proof);
    /// const settlementRef = result.settlementRef();
    /// console.log('Settlement created:', settlementRef);
    ///
    /// // Later, retrieve and affirm the settlement legs
    /// const legs = await client.getSettlementLegs(settlementRef);
    /// ```
    #[wasm_bindgen(js_name = createSettlement)]
    pub async fn create_settlement(
        &self,
        proof: &SettlementProof,
    ) -> Result<CreateSettlementResult, JsValue> {
        let call = self
            .api
            .call()
            .confidential_assets()
            .create_settlement(to_chain(&proof.inner)?);
        let tx = self.submit("create settlement", call).await?;
        Ok(CreateSettlementResult::from_included(&tx)?)
    }

    /// Sender affirmation of a settlement leg.
    ///
    /// This transaction allows the sender (issuer/payer) of a settlement leg to affirm their
    /// commitment to the transfer. After a sender affirms, their confidential balance is deducted
    /// and the assets are held in a pending state until the receiver claims them.
    ///
    /// # Arguments
    /// * `proof` - A `SenderAffirmationProof` generated from
    ///   `AccountAssetState.senderAffirmationProof(keys, path, legRef, legEnc, check)`.
    ///
    /// # Errors
    /// * Rejects with `TransactionRefused` if the chain refuses it: the proof doesn't verify, or
    ///   the settlement or leg doesn't exist.
    /// * Rejects with `Chain` if the submission fails or the outcome is unknown.
    ///
    /// # Example
    /// ```javascript
    /// // Retrieve the settlement legs
    /// const legs = await client.getSettlementLegs(settlementRef);
    /// const encryptedLeg = legs.getLeg(0);
    ///
    /// // Get the sender's current state and path
    /// const accountCurveTree = await client.getAccountCurveTree();
    /// const senderPath = await accountCurveTree.getLeafPathAndRoot(senderState.leafIndex());
    ///
    /// // Generate sender affirmation proof
    /// const proof = senderState.senderAffirmationProof(
    ///     senderKeys,
    ///     senderPath,
    ///     { settlementRef, legId: 0 },
    ///     encryptedLeg,
    ///     { assetId }, // no amount: take the leg's
    /// );
    ///
    /// // Submit affirmation
    /// const results = await signer.senderAffirmation(proof);
    /// senderState.commitPendingState(results.leafIndex(), results.commitment());
    /// console.log('Sender affirmed at block:', results.blockHash());
    /// ```
    #[wasm_bindgen(js_name = senderAffirmation)]
    pub async fn sender_affirmation(
        &self,
        proof: &SenderAffirmationProof,
    ) -> Result<AccountStateResult, JsValue> {
        let call = self
            .api
            .call()
            .confidential_assets()
            .sender_affirmation(to_chain(&proof.inner)?);
        let tx = self.submit("sender affirmation", call).await?;
        Ok(AccountStateResult::from_included(&tx)?)
    }

    /// Sender counter update.
    ///
    /// After the settlement has executed, the sender finishes its leg with this transaction: it
    /// takes away the pending transaction counter that the sender's affirmation added
    /// (`AccountAssetState.counter()`). The balance is unchanged: the affirmation already took the
    /// leg amount.
    ///
    /// # Arguments
    /// * `proof` - A `SenderCounterUpdateProof` generated from
    ///   `AccountAssetState.senderCounterUpdateProof(keys, path, legRef, legEnc, check)`.
    ///
    /// # Errors
    /// * Rejects with `TransactionRefused` if the chain refuses it: the proof doesn't verify, or
    ///   the account is not registered.
    /// * Rejects with `Chain` if the submission fails or the outcome is unknown.
    ///
    /// # Example
    /// ```javascript
    /// // After the settlement has executed, finish the sender's leg
    /// const accountCurveTree = await client.getAccountCurveTree();
    /// const path = await accountCurveTree.getLeafPathAndRoot(senderState.leafIndex());
    ///
    /// const proof = senderState.senderCounterUpdateProof(
    ///     senderKeys,
    ///     path,
    ///     { settlementRef, legId: 0 },
    ///     encryptedLeg,
    ///     { assetId }, // no amount: take the leg's
    /// );
    ///
    /// const results = await signer.senderCounterUpdate(proof);
    /// senderState.commitPendingState(results.leafIndex(), results.commitment());
    /// ```
    #[wasm_bindgen(js_name = senderCounterUpdate)]
    pub async fn sender_counter_update(
        &self,
        proof: &SenderCounterUpdateProof,
    ) -> Result<AccountStateResult, JsValue> {
        let call = self
            .api
            .call()
            .confidential_assets()
            .sender_update_counter(to_chain(&proof.inner)?);
        let tx = self.submit("sender counter update", call).await?;
        Ok(AccountStateResult::from_included(&tx)?)
    }

    /// Sender revert of an affirmation of a settlement leg.
    ///
    /// Submits a `SenderRevertAffirmationProof` (`confidentialAssets.senderRevertAffirmation`).
    /// It takes back the leg amount that the sender's affirmation took from the balance, and
    /// takes away the pending transaction counter that the affirmation added.
    ///
    /// The chain accepts the revert only if this account has affirmed this leg as sender, and
    /// only while the settlement is pending or after it was rejected:
    /// * On a pending settlement, the revert **rejects the whole settlement**, and this leg's
    ///   sender status becomes final, so it can't be affirmed again. It is not a harmless undo.
    /// * On a rejected settlement, it takes the amount back (and finalizes the settlement once
    ///   every party has finished).
    /// * Once the settlement has executed, the chain refuses the revert
    ///   (`SettlementAlreadyExecuted`): update the counter with `senderCounterUpdate()` instead.
    ///   If this account hasn't affirmed the leg, it fails with
    ///   `InvalidAffirmationStatusTransition`.
    ///
    /// The chain's refusals (dispatch errors, Polymesh v8.2.1), for the sender:
    /// * `SettlementAlreadyExecuted` - the settlement is neither pending nor rejected: it has
    ///   executed, or it was rejected and has since been finalized.
    /// * `AlreadyFinalized` - this account already reverted the leg, or affirmed it with an
    ///   instant affirmation.
    /// * `InvalidAffirmationStatusTransition` - this account never affirmed the leg.
    /// * `LegNotFound` - the settlement has no leg `legId`.
    /// * `SettlementNotFound`, `NullifierAlreadyUsed` (the state was already spent: resync it),
    ///   `CurveTreeRootNotFound` (the path's root expired: rebuild with a fresh path) and
    ///   `InvalidProof`.
    ///
    /// `AlreadyRejected` doesn't occur, although the pallet's documentation lists it: the chain
    /// sets a rejected status only on a mediator that rejects the leg, never on the sender.
    ///
    /// # Arguments
    /// * `proof` - A `SenderRevertAffirmationProof` generated from
    ///   `AccountAssetState.senderRevertAffirmationProof(keys, path, legRef, legEnc, check)`.
    ///
    /// # Errors
    /// Rejects with `TransactionRefused` `Failed to process sender revert transaction: refused by
    /// the chain in block 0x...: ConfidentialAssets.<Error> ...` when the chain refuses it (the
    /// refusals above), with `dispatchError` the `ConfidentialAssets.<Error>` name. Rejects with
    /// `Chain` `Failed to submit sender revert call: ...` or `Failed to process sender revert
    /// transaction: ...` when the submission fails or the outcome is unknown.
    ///
    /// # Example
    /// ```javascript
    /// // Revert a previously affirmed leg
    /// const accountCurveTree = await client.getAccountCurveTree();
    /// const path = await accountCurveTree.getLeafPathAndRoot(senderState.leafIndex());
    ///
    /// const proof = senderState.senderRevertAffirmationProof(
    ///     senderKeys,
    ///     path,
    ///     { settlementRef, legId: 0 },
    ///     encryptedLeg,
    ///     { assetId }, // no amount: take the leg's
    /// );
    ///
    /// let results;
    /// try {
    ///     results = await signer.senderRevert(proof);
    /// } catch (err) {
    ///     // Any code but `Chain` means nothing changed on chain (README "Pending state").
    ///     if (err.code !== 'Chain') senderState.discardPendingState();
    ///     throw err;
    /// }
    /// senderState.commitPendingState(results.leafIndex(), results.commitment());
    /// console.log('Sender reverted at block:', results.blockHash());
    /// ```
    #[wasm_bindgen(js_name = senderRevert)]
    pub async fn sender_revert(
        &self,
        proof: &SenderRevertAffirmationProof,
    ) -> Result<AccountStateResult, JsValue> {
        let call = self
            .api
            .call()
            .confidential_assets()
            .sender_revert_affirmation(to_chain(&proof.inner)?);
        let tx = self.submit("sender revert", call).await?;
        Ok(AccountStateResult::from_included(&tx)?)
    }

    /// Receiver revert of an affirmation of a settlement leg.
    ///
    /// Submits a `ReceiverRevertAffirmationProof`
    /// (`confidentialAssets.receiverRevertAffirmation`). The receiver's balance is unchanged;
    /// the proof takes away the pending transaction counter that the affirmation added.
    ///
    /// The chain accepts the revert only if this account has affirmed this leg as receiver, and
    /// only while the settlement is pending or after it was rejected:
    /// * On a pending settlement, the revert **rejects the whole settlement**, and this leg's
    ///   receiver status becomes final, so it can't be affirmed again. It is not a harmless undo.
    /// * On a rejected settlement, it releases the receiver's affirmation (and finalizes the
    ///   settlement once every party has).
    /// * Once the settlement has executed, the chain refuses the revert
    ///   (`SettlementAlreadyExecuted`): claim the leg with `receiverClaim()` instead. If this
    ///   account hasn't affirmed the leg, it fails with `InvalidAffirmationStatusTransition`.
    ///
    /// The chain's refusals (dispatch errors, Polymesh v8.2.1), for the receiver:
    /// * `SettlementAlreadyExecuted` - the settlement is neither pending nor rejected: it has
    ///   executed, or it was rejected and has since been finalized.
    /// * `AlreadyFinalized` - this account already reverted the leg, or affirmed it with an
    ///   instant affirmation.
    /// * `InvalidAffirmationStatusTransition` - this account never affirmed the leg.
    /// * `LegNotFound` - the settlement has no leg `legId`.
    /// * `SettlementNotFound`, `NullifierAlreadyUsed` (the state was already spent: resync it),
    ///   `CurveTreeRootNotFound` (the path's root expired: rebuild with a fresh path) and
    ///   `InvalidProof`.
    ///
    /// `AlreadyRejected` doesn't occur, although the pallet's documentation lists it: the chain
    /// sets a rejected status only on a mediator that rejects the leg, never on the receiver.
    ///
    /// # Arguments
    /// * `proof` - A `ReceiverRevertAffirmationProof` generated from
    ///   `AccountAssetState.receiverRevertAffirmationProof(keys, path, legRef, legEnc, check)`.
    ///
    /// # Errors
    /// Rejects with `TransactionRefused` `Failed to process receiver revert transaction: refused by
    /// the chain in block 0x...: ConfidentialAssets.<Error> ...` when the chain refuses it (the
    /// refusals above), with `dispatchError` the `ConfidentialAssets.<Error>` name. Rejects with
    /// `Chain` `Failed to submit receiver revert call: ...` or `Failed to process receiver revert
    /// transaction: ...` when the submission fails or the outcome is unknown.
    ///
    /// # Example
    /// ```javascript
    /// const accountCurveTree = await client.getAccountCurveTree();
    /// const path = await accountCurveTree.getLeafPathAndRoot(receiverState.leafIndex());
    ///
    /// const proof = receiverState.receiverRevertAffirmationProof(
    ///     receiverKeys,
    ///     path,
    ///     { settlementRef, legId: 0 },
    ///     encryptedLeg,
    ///     { assetId }, // no amount: take the leg's
    /// );
    ///
    /// let results;
    /// try {
    ///     results = await signer.receiverRevert(proof);
    /// } catch (err) {
    ///     // Any code but `Chain` means nothing changed on chain (README "Pending state").
    ///     if (err.code !== 'Chain') receiverState.discardPendingState();
    ///     throw err;
    /// }
    /// receiverState.commitPendingState(results.leafIndex(), results.commitment());
    /// ```
    #[wasm_bindgen(js_name = receiverRevert)]
    pub async fn receiver_revert(
        &self,
        proof: &ReceiverRevertAffirmationProof,
    ) -> Result<AccountStateResult, JsValue> {
        let call = self
            .api
            .call()
            .confidential_assets()
            .receiver_revert_affirmation(to_chain(&proof.inner)?);
        let tx = self.submit("receiver revert", call).await?;
        Ok(AccountStateResult::from_included(&tx)?)
    }

    /// Receiver affirmation of a settlement leg.
    ///
    /// This transaction allows the receiver (beneficiary) of a settlement leg to affirm their
    /// commitment to receive the assets. After affirming, the receiver is ready to claim the
    /// assets once the settlement has executed, which takes every party of every leg, mediators
    /// included, to affirm.
    ///
    /// # Arguments
    /// * `proof` - A `ReceiverAffirmationProof` generated from
    ///   `AccountAssetState.receiverAffirmationProof(keys, path, legRef, legEnc, check)`.
    ///
    /// # Errors
    /// * Rejects with `TransactionRefused` if the chain refuses it: the proof doesn't verify, the
    ///   receiver's account is not registered for the asset, or the settlement or leg doesn't
    ///   exist.
    /// * Rejects with `Chain` if the submission fails or the outcome is unknown.
    ///
    /// # Example
    /// ```javascript
    /// // Retrieve the settlement legs
    /// const legs = await client.getSettlementLegs(settlementRef);
    /// const encryptedLeg = legs.getLeg(0);
    ///
    /// // Get the receiver's current state and path
    /// const accountCurveTree = await client.getAccountCurveTree();
    /// const receiverPath = await accountCurveTree.getLeafPathAndRoot(receiverState.leafIndex());
    ///
    /// // Generate receiver affirmation proof
    /// const proof = receiverState.receiverAffirmationProof(
    ///     receiverKeys,
    ///     receiverPath,
    ///     { settlementRef, legId: 0 },
    ///     encryptedLeg,
    ///     { assetId }, // no amount: take the leg's
    /// );
    ///
    /// // Submit affirmation
    /// const results = await signer.receiverAffirmation(proof);
    /// receiverState.commitPendingState(results.leafIndex(), results.commitment());
    /// console.log('Receiver affirmed at block:', results.blockHash());
    /// ```
    #[wasm_bindgen(js_name = receiverAffirmation)]
    pub async fn receiver_affirmation(
        &self,
        proof: &ReceiverAffirmationProof,
    ) -> Result<AccountStateResult, JsValue> {
        let call = self
            .api
            .call()
            .confidential_assets()
            .receiver_affirmation(to_chain(&proof.inner)?);
        let tx = self.submit("receiver affirmation", call).await?;
        Ok(AccountStateResult::from_included(&tx)?)
    }

    /// Receiver claim of a settlement leg.
    ///
    /// This transaction allows the receiver to claim (finalize receipt of) the confidential assets
    /// from a settlement leg. After claiming, the receiver's balance increases by the transferred
    /// amount. The settlement must have executed: every party of every leg, mediators included,
    /// has affirmed.
    ///
    /// # Arguments
    /// * `proof` - A `ReceiverClaimProof` generated from
    ///   `AccountAssetState.receiverClaimProof(keys, path, legRef, legEnc, check)`.
    ///
    /// # Errors
    /// * Rejects with `TransactionRefused` if the chain refuses it: the proof doesn't verify, the
    ///   sender or the receiver has not affirmed the settlement, or the receiver has already
    ///   claimed the assets.
    /// * Rejects with `Chain` if the submission fails or the outcome is unknown.
    ///
    /// # Example
    /// ```javascript
    /// // Once the settlement has executed, the receiver can claim
    /// // First, retrieve the settlement legs
    /// const legs = await client.getSettlementLegs(settlementRef);
    /// const encryptedLeg = legs.getLeg(0);
    ///
    /// // Get the receiver's current state and path
    /// const accountCurveTree = await client.getAccountCurveTree();
    /// const receiverPath = await accountCurveTree.getLeafPathAndRoot(receiverState.leafIndex());
    ///
    /// // Generate receiver claim proof
    /// const proof = receiverState.receiverClaimProof(
    ///     receiverKeys,
    ///     receiverPath,
    ///     { settlementRef, legId: 0 },
    ///     encryptedLeg,
    ///     { assetId }, // no amount: take the leg's
    /// );
    ///
    /// // Submit the claim
    /// const results = await signer.receiverClaim(proof);
    /// receiverState.commitPendingState(results.leafIndex(), results.commitment());
    /// console.log('Receiver claimed assets at block:', results.blockHash());
    /// console.log('New balance:', receiverState.balance());
    /// ```
    #[wasm_bindgen(js_name = receiverClaim)]
    pub async fn receiver_claim(
        &self,
        proof: &ReceiverClaimProof,
    ) -> Result<AccountStateResult, JsValue> {
        let call = self
            .api
            .call()
            .confidential_assets()
            .receiver_claim(to_chain(&proof.inner)?);
        let tx = self.submit("receiver claim", call).await?;
        Ok(AccountStateResult::from_included(&tx)?)
    }

    /// Instant sender affirmation of a settlement leg: affirms the leg and sends its amount
    /// at once.
    ///
    /// Submits an `InstantSenderAffirmationProof`
    /// (`confidentialAssets.instantSenderAffirmation`). The sender's balance goes down by the leg
    /// amount, and its counter is unchanged: unlike `senderAffirmation()`, no
    /// `senderCounterUpdate()` follows.
    ///
    /// The chain accepts it only as the settlement's **last pending affirmation**: every other
    /// party of every leg, mediators included, must have affirmed already, or it fails with
    /// `NotLastPendingAffirmation` (also the error for an unknown, executed or rejected
    /// settlement). The settlement then executes in the same transaction; the parties that
    /// affirmed the ordinary way still finish their own legs. If this account already affirmed
    /// the leg, it fails with `InvalidAffirmationStatusTransition`, and for a wrong leg ID with
    /// `LegNotFound`. A refused affirmation still pays the transaction fee, so check before
    /// building the proof, as the example does. See
    /// `AccountAssetState.instantSenderAffirmationProof()`.
    ///
    /// The returned leaf is this account's: at Polymesh v8.2.1 the transaction inserts only the
    /// affirming account's state (one `AccountStateUpdated` event), and executing the settlement
    /// inserts none.
    ///
    /// # Arguments
    /// * `proof` - An `InstantSenderAffirmationProof` generated from
    ///   `AccountAssetState.instantSenderAffirmationProof(keys, path, legRef, legEnc, check)`.
    ///
    /// # Errors
    /// Rejects with `TransactionRefused` `Failed to process instant sender affirmation transaction:
    /// refused by the chain in block 0x...: ConfidentialAssets.<Error> ...` when the chain refuses
    /// it (such as `NotLastPendingAffirmation`), with `dispatchError` the
    /// `ConfidentialAssets.<Error>` name. Rejects with `Chain` `Failed to submit instant sender
    /// affirmation call: ...` or `Failed to process instant sender affirmation transaction: ...`
    /// when the submission fails or the outcome is unknown.
    ///
    /// # Example
    /// ```javascript
    /// // Before building: is this the settlement's last pending affirmation, and this
    /// // account's? (A snapshot, read with Polkadot.js.)
    /// const pending = await api.query.confidentialAssets.settlementPendingAffirmations(
    ///     settlementRef
    /// );
    /// const status = await api.query.confidentialAssets.legAffirmationStatus(
    ///     settlementRef, 0, 'Sender'
    /// );
    /// if (pending.toNumber() !== 1 || status.isNone || !status.unwrap().isPending) {
    ///     // The settlement isn't pending, other parties have yet to affirm (affirm with
    ///     // `senderAffirmationProof()` instead), or this account has already affirmed the leg.
    ///     throw new Error(
    ///         "An instant affirmation would be refused: not the settlement's last pending " +
    ///         'affirmation for this sender'
    ///     );
    /// }
    ///
    /// const accountCurveTree = await client.getAccountCurveTree();
    /// const path = await accountCurveTree.getLeafPathAndRoot(senderState.leafIndex());
    /// const proof = senderState.instantSenderAffirmationProof(
    ///     senderKeys,
    ///     path,
    ///     { settlementRef, legId: 0 },
    ///     encryptedLeg,
    ///     { assetId }, // no amount: take the leg's
    /// );
    ///
    /// let results;
    /// try {
    ///     results = await signer.instantSenderAffirmation(proof);
    /// } catch (err) {
    ///     // Any code but `Chain` means nothing changed on chain (README "Pending state").
    ///     if (err.code !== 'Chain') senderState.discardPendingState();
    ///     throw err;
    /// }
    /// senderState.commitPendingState(results.leafIndex(), results.commitment());
    /// ```
    #[wasm_bindgen(js_name = instantSenderAffirmation)]
    pub async fn instant_sender_affirmation(
        &self,
        proof: &InstantSenderAffirmationProof,
    ) -> Result<AccountStateResult, JsValue> {
        let call = self
            .api
            .call()
            .confidential_assets()
            .instant_sender_affirmation(to_chain(&proof.inner)?);
        let tx = self.submit("instant sender affirmation", call).await?;
        Ok(AccountStateResult::from_included(&tx)?)
    }

    /// Instant receiver affirmation of a settlement leg: affirms the leg and receives its amount
    /// at once.
    ///
    /// Submits an `InstantReceiverAffirmationProof`
    /// (`confidentialAssets.instantReceiverAffirmation`). The receiver's balance goes up by the
    /// leg amount, and its counter is unchanged: unlike `receiverAffirmation()`, no
    /// `receiverClaim()` follows.
    ///
    /// The chain accepts it only as the settlement's **last pending affirmation**: every other
    /// party of every leg, mediators included, must have affirmed already, or it fails with
    /// `NotLastPendingAffirmation` (also the error for an unknown, executed or rejected
    /// settlement). The settlement then executes in the same transaction; the parties that
    /// affirmed the ordinary way still finish their own legs. If this account already affirmed
    /// the leg, it fails with `InvalidAffirmationStatusTransition`, and for a wrong leg ID with
    /// `LegNotFound`. A refused affirmation still pays the transaction fee, so check before
    /// building the proof, as the example does. See
    /// `AccountAssetState.instantReceiverAffirmationProof()`.
    ///
    /// The returned leaf is this account's: at Polymesh v8.2.1 the transaction inserts only the
    /// affirming account's state (one `AccountStateUpdated` event), and executing the settlement
    /// inserts none.
    ///
    /// # Arguments
    /// * `proof` - An `InstantReceiverAffirmationProof` generated from
    ///   `AccountAssetState.instantReceiverAffirmationProof(keys, path, legRef, legEnc, check)`.
    ///
    /// # Errors
    /// Rejects with `TransactionRefused` `Failed to process instant receiver affirmation
    /// transaction: refused by the chain in block 0x...: ConfidentialAssets.<Error> ...` when the
    /// chain refuses it (such as `NotLastPendingAffirmation`), with `dispatchError` the
    /// `ConfidentialAssets.<Error>` name. Rejects with `Chain` `Failed to submit instant receiver
    /// affirmation call: ...` or `Failed to process instant receiver affirmation transaction: ...`
    /// when the submission fails or the outcome is unknown.
    ///
    /// # Example
    /// ```javascript
    /// // Before building: is this the settlement's last pending affirmation, and this
    /// // account's? (A snapshot, read with Polkadot.js.)
    /// const pending = await api.query.confidentialAssets.settlementPendingAffirmations(
    ///     settlementRef
    /// );
    /// const status = await api.query.confidentialAssets.legAffirmationStatus(
    ///     settlementRef, 0, 'Receiver'
    /// );
    /// if (pending.toNumber() !== 1 || status.isNone || !status.unwrap().isPending) {
    ///     // The settlement isn't pending, other parties have yet to affirm (affirm with
    ///     // `receiverAffirmationProof()` instead), or this account has already affirmed the leg.
    ///     throw new Error(
    ///         "An instant affirmation would be refused: not the settlement's last pending " +
    ///         'affirmation for this receiver'
    ///     );
    /// }
    ///
    /// const accountCurveTree = await client.getAccountCurveTree();
    /// const path = await accountCurveTree.getLeafPathAndRoot(receiverState.leafIndex());
    /// const proof = receiverState.instantReceiverAffirmationProof(
    ///     receiverKeys,
    ///     path,
    ///     { settlementRef, legId: 0 },
    ///     encryptedLeg,
    ///     { assetId }, // no amount: take the leg's
    /// );
    ///
    /// let results;
    /// try {
    ///     results = await signer.instantReceiverAffirmation(proof);
    /// } catch (err) {
    ///     // Any code but `Chain` means nothing changed on chain (README "Pending state").
    ///     if (err.code !== 'Chain') receiverState.discardPendingState();
    ///     throw err;
    /// }
    /// receiverState.commitPendingState(results.leafIndex(), results.commitment());
    /// ```
    #[wasm_bindgen(js_name = instantReceiverAffirmation)]
    pub async fn instant_receiver_affirmation(
        &self,
        proof: &InstantReceiverAffirmationProof,
    ) -> Result<AccountStateResult, JsValue> {
        let call = self
            .api
            .call()
            .confidential_assets()
            .instant_receiver_affirmation(to_chain(&proof.inner)?);
        let tx = self.submit("instant receiver affirmation", call).await?;
        Ok(AccountStateResult::from_included(&tx)?)
    }

    /// Verifies an instant settlement proof as the chain's `executeInstantSettlement` will when
    /// this signer submits it, before it is submitted: the leg references and the mediator
    /// affirmations, the settlement proof against the asset tree, and each leg's mediator,
    /// sender and receiver affirmations, with DART's `InstantSettlementProof::verify_with_context`.
    /// A proof built for another `submitter` than this signer's account fails.
    ///
    /// The tree roots at the proofs' root blocks, and the keys of any asset a leg reveals, are
    /// read from the chain. It doesn't check what the chain's state decides: whether the
    /// settlement or a nullifier was already used, or an asset is frozen.
    ///
    /// # Arguments
    /// * `proof` - An `InstantSettlementProof` from `InstantSettlementProofBuilder.build()`.
    ///
    /// # Errors
    /// * Rejects with `ProofFailed` if the bundle doesn't verify for this signer, naming the
    ///   first check it fails, including a root block the chain has no root for.
    /// * Rejects with `Chain` if a query fails or a revealed asset doesn't exist, and
    ///   `DecodeFailed` if the chain's root or asset keys don't decode.
    ///
    /// # Example
    /// ```javascript
    /// const proof = builder.build();
    /// await signer.verifyInstantSettlement(proof);
    /// const result = await signer.executeInstantSettlement(proof);
    /// ```
    #[wasm_bindgen(js_name = verifyInstantSettlement)]
    pub async fn verify_instant_settlement(
        &self,
        proof: &InstantSettlementProof,
    ) -> Result<(), JsValue> {
        Ok(super::verify_instant_settlement(&self.api, &proof.inner, self.account.0).await?)
    }

    /// Creates and settles a settlement in one transaction
    /// (`confidentialAssets.executeInstantSettlement`).
    ///
    /// The proof bundles the settlement with every leg's instant sender and receiver
    /// affirmations and every mediator's acceptance, each built with this signer's
    /// `accountId()` as its `submitter` (see `InstantSettlementProofBuilder`). The chain verifies
    /// every proof against the signing account, so the bundle fails with `InvalidProof` if a
    /// proof was built for another account: check it first with `verifyInstantSettlement`. The
    /// legs' parties don't affirm again, and no claim or counter update follows: each party's
    /// balance changes in this transaction.
    ///
    /// # Arguments
    /// * `proof` - An `InstantSettlementProof` from `InstantSettlementProofBuilder.build()`.
    ///
    /// # Returns
    /// An `InstantSettlementResult`: the block hash, the settlement reference, and each leg's
    /// sender's and receiver's new account state, to commit their pending states with.
    ///
    /// # Errors
    /// * Rejects with `TransactionRefused` if the chain refuses it, with `dispatchError` the
    ///   `ConfidentialAssets.<Error>` name: `InvalidProof` (a proof doesn't verify, or was built
    ///   for another submitter), `BatchedSettlementInvalidLegRefs` (a leg of a revealed asset
    ///   lacks a mediator's affirmation), `SettlementAlreadyExists`, `NullifierAlreadyUsed` (a
    ///   party's state was already spent: resync it), `CurveTreeRootNotFound` (a path's root
    ///   expired: rebuild with fresh paths) and the others the pallet documents. Every party
    ///   then discards its pending state.
    /// * Rejects with `Chain` if the submission fails or the outcome is unknown, or if the
    ///   transaction lacks a party's `AccountStateUpdated` event (the message names its block).
    ///
    /// # Example
    /// ```javascript
    /// const proof = builder.build();
    /// await signer.verifyInstantSettlement(proof);
    /// const result = await signer.executeInstantSettlement(proof);
    /// const sent = result.senderResult(0);
    /// senderState.commitPendingState(sent.leafIndex(), sent.commitment());
    /// const received = result.receiverResult(0);
    /// receiverState.commitPendingState(received.leafIndex(), received.commitment());
    /// ```
    #[wasm_bindgen(js_name = executeInstantSettlement)]
    pub async fn execute_instant_settlement(
        &self,
        proof: &InstantSettlementProof,
    ) -> Result<InstantSettlementResult, JsValue> {
        let call = self
            .api
            .call()
            .confidential_assets()
            .execute_instant_settlement(to_chain(&proof.inner)?);
        let tx = self.submit("instant settlement", call).await?;
        Ok(InstantSettlementResult::from_included(&tx, &proof.inner)?)
    }

    /// Mediator affirmation of a settlement leg.
    ///
    /// This transaction allows a mediator to affirm their role in a settlement leg.
    ///
    /// # Arguments
    /// * `proof` - A `MediatorAffirmationProof` generated from
    ///   `mediatorKey.mediatorAffirmationProof(legRef, legEnc, accept, check)`.
    ///
    /// # Returns
    /// The hash, as `0x` hex, of the block the transaction is in: the finalized block if the
    /// signer finalizes.
    ///
    /// # Errors
    /// * Rejects with `TransactionRefused` if the chain refuses it: the proof doesn't verify, or
    ///   the settlement or leg doesn't exist.
    /// * Rejects with `Chain` if the submission fails or the outcome is unknown.
    ///
    /// # Example
    /// ```javascript
    /// // As a mediator, affirm your role in the settlement leg
    /// const legs = await client.getSettlementLegs(settlementRef);
    /// const encryptedLeg = legs.getLeg(0);
    ///
    /// // Generate mediator affirmation proof
    /// const proof = mediatorKey.mediatorAffirmationProof(
    ///    { settlementRef, legId: 0 },
    ///    encryptedLeg,
    ///    true, // accept the leg
    ///    { assetId }, // no amount: take the leg's
    /// );
    ///
    /// // Submit the affirmation
    /// const blockHash = await signer.mediatorAffirmation(proof);
    /// console.log('Mediator affirmed at block:', blockHash);
    /// ```
    #[wasm_bindgen(js_name = mediatorAffirmation, unchecked_return_type = "string")]
    pub async fn mediator_affirmation(
        &self,
        proof: &MediatorAffirmationProof,
    ) -> Result<JsValue, JsValue> {
        let call = self
            .api
            .call()
            .confidential_assets()
            .mediator_affirmation(to_chain(&proof.inner)?);
        let tx = self.submit("mediator affirmation", call).await?;
        Ok(block_hash_to_js(&tx.block_hash))
    }
}

/// The asset keys `createAsset` submits: the mediators (account key to encryption key) and
/// auditors, bounded by DART's limits, and the `AssetKeys` they make. Too many mediators, too many
/// auditors, or more encryption keys in all than an asset takes is `InvalidInput`, before
/// anything is submitted.
#[allow(clippy::type_complexity)]
fn bounded_asset_keys(
    mediators: Vec<(NativeAccountPublicKey, NativeEncryptionPublicKey)>,
    auditors: Vec<NativeEncryptionPublicKey>,
) -> WasmResult<(
    BoundedBTreeMap<
        NativeAccountPublicKey,
        NativeEncryptionPublicKey,
        <() as polymesh_dart::DartLimits>::MaxAssetMediators,
    >,
    BoundedBTreeSet<NativeEncryptionPublicKey, <() as polymesh_dart::DartLimits>::MaxAssetAuditors>,
    NativeAssetKeys,
)> {
    let mediators: BoundedBTreeMap<_, _, _> = mediators
        .into_iter()
        .try_collect()
        .map_err(|e| WasmError::invalid_input(format!("Too many asset mediators: {}", e)))?;
    let auditors: BoundedBTreeSet<_, _> = auditors
        .into_iter()
        .try_collect()
        .map_err(|e| WasmError::invalid_input(format!("Too many asset auditors: {}", e)))?;
    let keys = NativeAssetKeys::new_bounded::<()>(&mediators, &auditors)
        .map_err(|e| WasmError::invalid_input(format!("Invalid asset keys: {}", e)))?;
    Ok((mediators, auditors, keys))
}

/// The `roles` argument of `addConfidentialRoleClaims` and `onboardConfidentialRoles`, an array of
/// role names, as the custom scopes of their default DART claims. It is read with
/// [`parse_list`], so a value that isn't an array of strings, including a revoked `Proxy` or one
/// whose trap throws, is `InvalidInput` `Invalid roles: expected an array of strings` (`Invalid
/// role: expected a string` for an element); no roles, or an unknown role, is `InvalidInput` too.
pub(crate) fn parse_role_claim_scopes(roles: &JsValue) -> WasmResult<Vec<Vec<u8>>> {
    role_claim_scopes(&parse_list(roles, "roles", "strings", |role| {
        parse_string(role, "role")
    })?)
}

/// Map role names to the custom scopes of their default DART claims. No roles, or an unknown role,
/// is `InvalidInput`.
fn role_claim_scopes(roles: &[String]) -> WasmResult<Vec<Vec<u8>>> {
    if roles.is_empty() {
        return Err(WasmError::invalid_input("No confidential roles given"));
    }
    roles
        .iter()
        .map(|role| match role.as_str() {
            "AssetCreator" | "Auditor" | "Mediator" => Ok(format!("DART:{role}").into_bytes()),
            _ => Err(WasmError::invalid_input(format!(
                "Unknown confidential role: {role}"
            ))),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorCode;
    use codec::Encode;

    /// The proofs the new signer calls submit convert, with `to_chain`, into the generated
    /// call arguments without losing a byte.
    #[test]
    fn revert_and_instant_proofs_convert_to_call_arguments() {
        use crate::polymesh_api::types::polymesh_dart::bp::affirmation_proofs as chain;
        use crate::polymesh_api::types::polymesh_dart::bp::leg as chain_leg;
        use crate::test_support::{mint, settlement_proof, setup};
        use crate::AccountAssetState as WasmAccountAssetState;
        use crate::LegCheck;
        use polymesh_dart::ReceiverAffirmationProof as NativeReceiverAffirmationProof;

        /// `native` converts into `T`, and `T` encodes back to the same bytes.
        fn lossless<N: Encode, T: Encode + codec::Decode>(native: &N) {
            let converted: T = to_chain(native).expect("converts");
            assert_eq!(converted.encode(), native.encode());
        }

        let (mut ledger, asset, mut sender, mut receiver) = setup("sender", "receiver");
        let minting = mint(&ledger, &mut sender, 100);
        sender.commit(&mut ledger, &minting);
        let settlement = settlement_proof(&ledger, &sender, &receiver, &asset, 40);
        let leg_ref = polymesh_dart::LegRef::new(settlement.settlement_ref(), 0);
        let leg_enc = settlement.legs[0].leg_enc().clone();

        let mut state = WasmAccountAssetState::new(sender.state.clone());
        let path = ledger.account_path(sender.leaf_index);
        let instant_send = state
            .instant_sender_affirmation(
                &sender.keys,
                &path,
                &leg_ref,
                &leg_enc,
                LegCheck {
                    asset_id: asset.asset_id,
                    amount: None,
                },
                &[],
            )
            .expect("instant sender affirmation proof");
        lossless::<_, chain::InstantSenderAffirmationProof>(&instant_send);

        let mut state = WasmAccountAssetState::new(receiver.state.clone());
        let path = ledger.account_path(receiver.leaf_index);
        let instant_receive = state
            .instant_receiver_affirmation(
                &receiver.keys,
                &path,
                &leg_ref,
                &leg_enc,
                LegCheck {
                    asset_id: asset.asset_id,
                    amount: None,
                },
                &[],
            )
            .expect("instant receiver affirmation proof");
        lossless::<_, chain::InstantReceiverAffirmationProof>(&instant_receive);

        // The asset has no mediators, so the bundle needs none. The chain type's parameters are
        // the curve tree configurations, which aren't encoded.
        let bundle = polymesh_dart::InstantSettlementProof::<()> {
            settlement,
            leg_affirmations: vec![polymesh_dart::InstantSettlementLegAffirmations {
                sender: instant_send,
                receiver: instant_receive,
                mediators: Default::default(),
            }]
            .try_into()
            .expect("one leg"),
        };
        lossless::<_, chain_leg::instant::InstantSettlementProof<(), ()>>(&bundle);

        // A receiver revert needs an affirmation to revert.
        let path = ledger.account_path(receiver.leaf_index);
        let affirmation = NativeReceiverAffirmationProof::<()>::new(
            &mut rand::rngs::OsRng,
            &receiver.keys,
            &leg_ref,
            &leg_enc,
            40,
            &mut receiver.state,
            &path,
        )
        .expect("receiver affirmation proof");
        receiver.commit(&mut ledger, &affirmation);
        let mut state = WasmAccountAssetState::new(receiver.state.clone());
        let path = ledger.account_path(receiver.leaf_index);
        let revert = state
            .receiver_revert_affirmation(
                &receiver.keys,
                &path,
                &leg_ref,
                &leg_enc,
                LegCheck {
                    asset_id: asset.asset_id,
                    amount: None,
                },
                &[],
            )
            .expect("receiver revert proof");
        lossless::<_, chain::ReceiverRevertAffirmationProof>(&revert);
    }

    #[test]
    fn empty_roles_rejected() {
        let e = role_claim_scopes(&[]).unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidInput);
        assert_eq!(e.message, "No confidential roles given");
        let e = role_claim_scopes(&["Issuer".to_string()]).unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidInput);
        assert_eq!(
            role_claim_scopes(&["AssetCreator".to_string(), "Mediator".to_string()]),
            Ok(vec![
                b"DART:AssetCreator".to_vec(),
                b"DART:Mediator".to_vec()
            ])
        );
    }

    /// Keys `createAsset` can't submit are `InvalidInput`, before anything is submitted: too many
    /// mediators, too many auditors, or (`Invalid asset keys`) more encryption keys in all than
    /// an asset takes (`PolymeshLimits`: `MaxAssetMediators`, `MaxAssetAuditors` and
    /// `MaxAssetEncryptionKeys`).
    #[test]
    fn asset_keys_over_the_limits_are_invalid_input() {
        use crate::test_support::fixed_keys;

        let keys = |label| {
            let keys = fixed_keys(label).public_keys();
            (keys.acct, keys.enc)
        };
        let (acct, enc) = keys("mediator");
        let (acct2, enc2) = keys("auditor");
        let (_, enc3) = keys("receiver");

        let (_, _, asset_keys) =
            bounded_asset_keys(vec![(acct, enc)], vec![enc2]).expect("two encryption keys");
        assert_eq!(asset_keys.enc_keys.len(), 2);
        assert_eq!(asset_keys.mediators.len(), 1);

        let e = bounded_asset_keys(vec![(acct, enc)], vec![enc, enc2]).unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidInput);
        assert!(
            e.message.starts_with("Invalid asset keys: "),
            "{}",
            e.message
        );

        let e = bounded_asset_keys(vec![], vec![enc, enc2, enc3]).unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidInput);
        assert!(
            e.message.starts_with("Too many asset auditors"),
            "{}",
            e.message
        );
        let e =
            bounded_asset_keys(vec![(acct, enc), (acct2, enc2), (acct2, enc)], vec![]).unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidInput);
        assert!(
            e.message.starts_with("Too many asset mediators"),
            "{}",
            e.message
        );
    }

    /// `roles` is read with `parse_list` (whose `Proxy` handling `tests/wasm_convert.rs` checks)
    /// and then mapped to the claims' scopes: either step's error is `InvalidInput`.
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn roles_are_a_list_of_role_names() {
        let js = |expr: &str| js_sys::eval(expr).unwrap();
        assert_eq!(
            parse_role_claim_scopes(&js(r#"["AssetCreator", "Mediator"]"#)),
            Ok(vec![
                b"DART:AssetCreator".to_vec(),
                b"DART:Mediator".to_vec()
            ])
        );
        let not_array = "Invalid roles: expected an array of strings";
        for (expr, message) in [
            (r#""AssetCreator""#, not_array),
            ("({ length: 1, 0: 'Auditor' })", not_array),
            ("undefined", not_array),
            (r#"["AssetCreator", 5]"#, "Invalid role: expected a string"),
            ("[]", "No confidential roles given"),
            (r#"["Issuer"]"#, "Unknown confidential role: Issuer"),
        ] {
            let e = parse_role_claim_scopes(&js(expr)).unwrap_err();
            assert_eq!(e.code, ErrorCode::InvalidInput, "{}", expr);
            assert_eq!(e.message, message, "{}", expr);
        }
    }

    /// Every `PolymeshSigner` and `PolymeshClient` binding takes `&self`. wasm-bindgen holds a
    /// binding's borrow until its future resolves, so a binding that borrowed mutably would make a
    /// second call, made while the first is pending, throw wasm-bindgen's uncoded "recursive use
    /// of an object" error. With shared borrows, concurrent transactions queue on the signer's
    /// lock instead (`submit`).
    #[test]
    fn bindings_never_borrow_mutably() {
        let mutable = concat!("&mut", " self");
        for (file, source) in [
            ("signer.rs", include_str!("signer.rs")),
            ("client.rs", include_str!("../client.rs")),
            ("submit.rs", include_str!("submit.rs")),
            ("results.rs", include_str!("results.rs")),
        ] {
            assert!(!source.contains(mutable), "{file} borrows mutably");
        }
    }
}
