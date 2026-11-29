use crate::WasmError;
use bounded_collections::{BoundedBTreeMap, BoundedBTreeSet, TryCollect};

use crate::polymesh_api::{
    types::{
        polymesh_primitives::{
            identity_claim::{Claim, Scope},
            secondary_key::KeyRecord,
        },
        runtime::{events::*, RuntimeEvent},
    },
    Api, WrappedCall,
};
#[cfg(feature = "dev-helpers")]
use polymesh_api_client::AccountId;
use polymesh_api_client::{BlockHash, DefaultSigner, IdentityId, Signer, TransactionResults};
use polymesh_dart::{
    AssetKeys as NativeAssetKeys, AssetState as NativeAssetState,
    BatchedAccountAssetRegistrationProof, SettlementRef,
};
use wasm_bindgen::prelude::*;

use crate::convert::{
    block_hash_to_js, did_to_js, parse_account_public_keys, parse_asset_data, parse_bool,
    parse_did, parse_encryption_public_key, parse_list, parse_roles, parse_string, parse_u32,
    parse_u8, settlement_ref_to_js,
};
use crate::core::codec::hex_encode;
use crate::error::Error;
use crate::polymesh_api::types::polymesh_dart::bp::account::AccountStateCommitment;
use crate::WasmResult;
use crate::{asset::AssetState, DidLike, MediatorAffirmationProof, TextOrBytes};
use crate::{
    keys::AccountRegistrationProof, AccountAssetRegistrationProof, InstantReceiverAffirmationProof,
    InstantSenderAffirmationProof, InstantSettlementProof, ReceiverAffirmationProof,
    ReceiverClaimProof, ReceiverRevertAffirmationProof, SenderAffirmationProof,
    SenderCounterUpdateProof, SenderRevertAffirmationProof, SettlementProof,
};
use crate::{scale_convert, AssetMintingProof};
use codec::Encode;

use super::from_chain;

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
/// By default, all transactions wait for finalization. This can be disabled via the `finalize` setter
/// for faster testing (transactions return as soon as they're included in a block).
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
/// const proof = keys.registerAccountProof(did);
/// await signer.registerAccount(proof);
/// ```
#[wasm_bindgen]
pub struct PolymeshSigner {
    pub(crate) signer: DefaultSigner,
    pub(crate) api: Api,
    pub(crate) finalize: bool,
}

impl PolymeshSigner {
    /// Create a new `PolymeshSigner` from a keypair, API connection, and finalization preference.
    ///
    /// # Arguments
    /// * `signer` - A `DefaultSigner` containing the keypair for signing transactions.
    /// * `api` - A reference to the `Api` connection to the Polymesh node.
    /// * `finalize` - Whether to wait for transaction finalization (true) or just block inclusion (false).
    ///
    /// # Returns
    /// A new `PolymeshSigner` instance ready to submit transactions.
    pub fn new(signer: DefaultSigner, api: &Api, finalize: bool) -> Self {
        PolymeshSigner {
            signer,
            api: api.clone(),
            finalize,
        }
    }

    /// Create a signer for the dev chain's Alice account.
    ///
    /// This is a convenience method for testing on development chains. Alice is a well-known
    /// development account with elevated privileges (e.g., sudo access for onboarding).
    ///
    /// # Arguments
    /// * `api` - A reference to the `Api` connection to the Polymesh node.
    /// * `finalize` - Whether to wait for transaction finalization.
    ///
    /// # Returns
    /// A `PolymeshSigner` for Alice's account.
    #[cfg(feature = "dev-helpers")]
    pub fn alice(api: &Api, finalize: bool) -> Self {
        Self::new(polymesh_api_client::dev::alice(), api, finalize)
    }

    /// Submit a call and watch for its inclusion in a block or finalization.
    ///
    /// Internal method that submits a transaction to the network and waits for confirmation.
    /// The method respects the `finalize` flag to determine whether to wait for finalization
    /// or just block inclusion.
    ///
    /// # Arguments
    /// * `call` - A `WrappedCall` representing the transaction to submit.
    ///
    /// # Returns
    /// Transaction results containing events and block information.
    ///
    /// # Errors
    /// * Throws if the transaction submission fails.
    /// * Throws if waiting for finalization/inclusion fails.
    pub(crate) async fn submit_and_watch(
        &mut self,
        call: WrappedCall,
    ) -> Result<TransactionResults<Api>, Error> {
        let mut res = call
            .submit_and_watch(&mut self.signer)
            .await
            .map_err(Error::from)?;

        // Wait for the call to execute.
        if self.finalize {
            res.wait_finalized().await?;
        } else {
            res.wait_in_block().await?;
        }

        Ok(res)
    }

    /// Onboard a new account to the blockchain (development/test chains only).
    ///
    /// This is an internal utility method used by `PolymeshClient.onboardSigner()`.
    /// It performs the necessary steps to add a new account to a dev chain:
    /// 1. Registers a CDD (Customer Due Diligence) identity for the account
    /// 2. Funds the account with POLYX tokens for transaction fees
    ///
    /// This method uses sudo access and is only available on development chains.
    ///
    /// # Arguments
    /// * `account_id` - The blockchain account ID to onboard.
    ///
    /// # Returns
    /// OK if successful.
    ///
    /// # Errors
    /// * Throws if the account is already onboarded.
    /// * Throws if the sudo call fails (not available on production).
    #[cfg(feature = "dev-helpers")]
    pub(crate) async fn onboard_signer(&mut self, account_id: AccountId) -> Result<(), Error> {
        // Use a batch call to onboard the new signer.
        let mut res = self
            .submit_and_watch(
                self.api
                    .call()
                    .utility()
                    .batch(vec![
                        // Onboard the new signer with a DID and CDD.
                        self.api
                            .call()
                            .identity()
                            .cdd_register_did_with_cdd(account_id, vec![], None)
                            .map_err(Error::from)?
                            .into(),
                        // Fund the new signer with some POLYX for fees.
                        self.api
                            .call()
                            .sudo()
                            .sudo(
                                self.api
                                    .call()
                                    .balances()
                                    .force_set_balance(
                                        account_id.into(),
                                        100_000_000_000, // Free balance: 100,000 POLYX
                                    )
                                    .map_err(Error::from)?
                                    .into(),
                            )
                            .map_err(Error::from)?
                            .into(),
                    ])
                    .map_err(Error::from)?,
            )
            .await?;

        // Check if the transaction was successful
        res.ok().await.map_err(Error::from)?;

        Ok(())
    }

    /// Add a `KnowYourCustomer(Custom(scope))` claim to `did` for each scope, issued by this
    /// signer's identity.
    pub(crate) async fn add_custom_kyc_claims(
        &mut self,
        did: IdentityId,
        scopes: Vec<Vec<u8>>,
    ) -> Result<(), Error> {
        let mut calls = Vec::with_capacity(scopes.len());
        for scope in scopes {
            calls.push(
                self.api
                    .call()
                    .identity()
                    .add_claim(did, Claim::KnowYourCustomer(Scope::Custom(scope)), None)
                    .map_err(Error::from)?
                    .into(),
            );
        }
        let mut res = self
            .submit_and_watch(
                self.api
                    .call()
                    .utility()
                    .batch_all(calls)
                    .map_err(Error::from)?,
            )
            .await?;
        res.ok().await.map_err(Error::from)?;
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
    pub async fn get_did(&self) -> Result<Option<IdentityId>, JsValue> {
        let account_id = self.signer.account();
        let key_records = self
            .api
            .query()
            .identity()
            .key_records(account_id)
            .await
            .map_err(|e| WasmError::chain(format!("Failed to query identity: {}", e)))?;

        match key_records {
            Some(KeyRecord::PrimaryKey(did) | KeyRecord::SecondaryKey(did)) => Ok(Some(did)),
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
    /// The account ID as an SS58 address string (e.g., `"5GrwvaEF..."`).
    ///
    /// # Example
    /// ```javascript
    /// const signer = client.newSigner("//TestAccount");
    /// console.log('Account ID:', signer.accountId());
    /// ```
    #[wasm_bindgen(js_name = accountId, unchecked_return_type = "string")]
    pub fn account_id(&self) -> JsValue {
        let account_id = self.signer.account();
        JsValue::from_str(&account_id.to_string())
    }

    /// Get the signer's 32-byte account ID, the `submitter` for proofs bundled into a transaction
    /// this signer submits.
    #[wasm_bindgen(js_name = accountIdBytes)]
    pub fn account_id_bytes(&self) -> Vec<u8> {
        AsRef::<[u8; 32]>::as_ref(&self.signer.account()).to_vec()
    }

    /// Set whether to finalize transactions.
    ///
    /// When set to `true` (default), transactions wait for finalization before returning.
    /// When set to `false`, transactions return after being included in a block (faster but weaker guarantees).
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
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "boolean")] finalize: JsValue,
    ) -> Result<(), JsValue> {
        self.finalize = parse_bool(&finalize, "finalize")?;
        Ok(())
    }

    /// Query the signer's Polymesh identity DID (Decentralized Identifier), if any.
    ///
    /// An account can be associated with a Polymesh identity (DID) which is used for
    /// legal/compliance identity on the blockchain. This method retrieves the DID associated
    /// with this signer's account. If no DID is found, `null` is returned.
    ///
    /// # Returns
    /// A hexadecimal string representing the DID (e.g., `"0x1234..."`), or `null` if not found.
    ///
    /// # Errors
    /// * Throws an error if querying the blockchain identity fails.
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
    /// * Throws `InvalidInput` if `did` is malformed, or `roles` isn't an array of strings, is
    ///   empty, or holds an unknown role.
    /// * Throws `Chain` if the transaction fails.
    ///
    /// # Example
    /// ```javascript
    /// const trustedIssuer = client.newSigner(issuerMnemonic);
    /// await trustedIssuer.addConfidentialRoleClaims(assetIssuerDid, ["AssetCreator"]);
    /// ```
    #[wasm_bindgen(js_name = addConfidentialRoleClaims)]
    pub async fn add_confidential_role_claims(
        &mut self,
        did: DidLike,
        #[wasm_bindgen(unchecked_param_type = "string[]")] roles: JsValue,
    ) -> Result<(), JsValue> {
        let did = parse_did(&did)?;
        let scopes = role_claim_scopes(&parse_roles(&roles)?)?;
        self.add_custom_kyc_claims(did, scopes)
            .await
            .map_err(|e| WasmError::chain(format!("Failed to add role claims: {}", e)))?;
        Ok(())
    }

    /// Register DART account keys and link them to this signer's Polymesh identity.
    ///
    /// This transaction registers the confidential account keys on-chain, creating a mapping
    /// between the account's public key and the signer's Polymesh identity (DID).
    /// After registration, the account can participate in confidential asset transactions.
    ///
    /// # Arguments
    /// * `proof` - An `AccountRegistrationProof` generated from `AccountKeys.registerAccountProof()`.
    ///
    /// # Returns
    /// A hexadecimal string representing the block hash where the transaction was included, or
    /// `null` if the node's status updates ended before reporting a block.
    ///
    /// # Errors
    /// * Throws an error if the proof validation fails on-chain.
    /// * Throws an error if the transaction submission fails.
    /// * Throws an error if the transaction reverts on-chain.
    ///
    /// # Example
    /// ```javascript
    /// const keys = MasterSeed.fromMnemonic(mnemonic).deriveAccountKeys(0);
    /// const proof = keys.registerAccountProof(myDid);
    /// const blockHash = await signer.registerAccount(proof);
    /// console.log('Account registered at block:', blockHash);
    /// ```
    #[wasm_bindgen(js_name = registerAccount, unchecked_return_type = "string | null")]
    pub async fn register_account(
        &mut self,
        proof: &AccountRegistrationProof,
    ) -> Result<JsValue, JsValue> {
        let mut res = self
            .submit_and_watch(
                self.api
                    .call()
                    .confidential_assets()
                    .register_accounts(scale_convert(&proof.inner)?)
                    .map_err(|e| {
                        WasmError::chain(format!("Failed to create register account call: {}", e))
                    })?,
            )
            .await
            .map_err(|e| {
                WasmError::chain(format!("Failed to submit register account call: {}", e))
            })?;

        // Check if the transaction was successful
        res.ok()
            .await
            .map_err(|e| WasmError::chain(format!("Register account call failed: {}", e)))?;

        // Get the block hash.
        let hash = res.wait_in_block().await.map_err(|e| {
            WasmError::chain(format!(
                "Failed to wait for register account call to be included: {}",
                e
            ))
        })?;
        Ok(block_hash_to_js(hash))
    }

    /// Create a new confidential asset on-chain.
    ///
    /// This transaction creates a new DART (Decentralized Autonomous Reserved Token) confidential asset.
    /// The asset can be minted, transferred, and traded while maintaining confidentiality.
    /// Only the specified mediators and auditors can decrypt transaction details.
    ///
    /// # Arguments
    /// * `name` - The name of the asset (string). A value that isn't a string throws `InvalidInput`.
    /// * `symbol` - The ticker symbol for the asset (string). A value that isn't a string throws
    ///   `InvalidInput`.
    /// * `decimals` - The number of decimal places for the asset: a `number` that is an integer
    ///   from 0 to 255. Anything else throws `InvalidInput` naming `decimals`.
    /// * `mediators` - Array of `AccountPublicKeys` (`keys.publicKeys()`), one per mediator: the
    ///   account public key affirms the asset's legs and the encryption public key decrypts them.
    ///   Each element may be any `AccountPublicKeysLike`. Pass an empty array if no mediators are
    ///   needed.
    /// * `auditors` - Array of `EncryptionPublicKey` for auditors (each any
    ///   `EncryptionPublicKeyLike`). Auditors can decrypt and verify all transactions for this
    ///   asset. Pass an empty array if no auditors are needed.
    /// * `data` - Asset metadata/descriptor, stored on chain as bytes. Accepts:
    ///   - A string starting with `0x` or `0X`: hex-decoded (e.g., `"0x1234"` is the two bytes `12 34`).
    ///     Only one prefix is stripped, so `"0x0x12"` throws.
    ///   - Any other string: its UTF-8 bytes. Unprefixed hex is text, so `"cafe"` is the four
    ///     bytes `63 61 66 65`, not `ca fe`.
    ///   - A `Uint8Array`: the raw bytes.
    ///   Invalid hex after a `0x`/`0X` prefix, numbers, arrays and other values throw `InvalidInput`.
    ///
    /// The key objects in `mediators` and `auditors` are read, not consumed: they stay usable after
    /// the call. A `mediators` or `auditors` that isn't an array throws `InvalidInput`. An element
    /// that isn't a key throws the key parser's error: `InvalidInput`, or `DecodeFailed` for bytes
    /// or hex that don't decode to a key.
    ///
    /// # Returns
    /// A `CreateAssetResult` containing:
    /// - The created asset's state (ID, mediators, auditors)
    /// - The block hash where the asset was created
    ///
    /// # Errors
    /// * Throws an error if mediators or auditors arrays exceed system limits.
    /// * Throws an error if the transaction submission fails.
    /// * Throws an error if no `AssetCreated` event is found in transaction output.
    ///
    /// # Example
    /// ```javascript
    /// const issuer = client.newSigner("//TestIssuer");
    ///
    /// // Create asset with mediator and auditor
    /// const mediatorKeys = new AccountPublicKeys({
    ///   accountPublicKey: "0x1234...",
    ///   encryptionPublicKey: "0x5678..."
    /// });
    /// const auditorKey = new EncryptionPublicKey("0x5678...");
    /// const mediators = []; // No mediators
    /// const auditors = [auditorKey]; // Auditor key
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
        &mut self,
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
        let mediators: BoundedBTreeMap<_, _, _> = mediators
            .into_iter()
            .map(|k| (k.acct, k.enc))
            .try_collect()
            .map_err(|e| WasmError::invalid_input(format!("Too many asset mediators: {}", e)))?;
        let auditors: BoundedBTreeSet<_, _> = auditors
            .into_iter()
            .try_collect()
            .map_err(|e| WasmError::invalid_input(format!("Too many asset auditors: {}", e)))?;

        // Return the Create Asset result.
        let asset_keys =
            NativeAssetKeys::new_bounded::<()>(&mediators, &auditors).map_err(|e| {
                WasmError::chain(format!(
                    "Failed to create AssetState from event data: {}",
                    e
                ))
            })?;

        // `data` is a `Uint8Array`, a `0x` hex string, or any other string as UTF-8.
        let data = parse_asset_data(&data)?;

        let mut res = self
            .submit_and_watch(
                self.api
                    .call()
                    .confidential_assets()
                    .create_asset(
                        scale_convert(&name)?,
                        scale_convert(&symbol)?,
                        decimals,
                        scale_convert(&mediators)?,
                        scale_convert(&auditors)?,
                        data,
                    )
                    .map_err(|e| {
                        WasmError::chain(format!("Failed to create create asset call: {}", e))
                    })?,
            )
            .await
            .map_err(|e| WasmError::chain(format!("Failed to submit create asset call: {}", e)))?;

        // Check if the transaction was successful
        res.ok()
            .await
            .map_err(|e| WasmError::chain(format!("Create asset call failed: {}", e)))?;

        // Get the block hash.
        let block_hash = res
            .wait_in_block()
            .await
            .map_err(|e| WasmError::chain(format!("Failed to finalize create asset call: {}", e)))?
            .ok_or_else(|| {
                WasmError::chain("Create asset transaction finalized without success")
            })?;

        // Process events to find the AssetCreated event.
        let events = res
            .events()
            .await
            .map_err(|e| WasmError::chain(format!("Failed to fetch events: {}", e)))?;
        if let Some(events) = events {
            for event in &events.0 {
                if let RuntimeEvent::ConfidentialAssets(ConfidentialAssetsEvent::AssetCreated {
                    asset_id,
                    ..
                }) = event.event
                {
                    // Return the Create Asset result.
                    let asset_state = NativeAssetState {
                        asset_id,
                        frozen: false,
                        keys: asset_keys,
                    };
                    return Ok(CreateAssetResult {
                        asset_state: AssetState { inner: asset_state },
                        block_hash,
                    });
                }
            }
        }

        // Transaction must have failed if we reach here.
        Err(
            WasmError::chain("Create asset transaction finalized without AssetCreated event")
                .into(),
        )
    }

    /// Register an account with a confidential asset.
    ///
    /// This transaction registers a confidential account for a specific asset, allowing the account
    /// to participate in that asset's transactions (minting, transfers, etc.). Each account must be
    /// registered for each asset separately.
    ///
    /// # Arguments
    /// * `proof` - An `AccountAssetRegistrationProof` generated from
    ///   `AccountKeys.registerAccountAssetProof(assetId, did)`.
    ///
    /// # Returns
    /// An `AccountStateResult` containing:
    /// - The leaf index where the account's state was inserted in the account curve tree
    /// - The block hash where the registration was confirmed
    ///
    /// # Errors
    /// * Throws an error if the proof validation fails.
    /// * Throws an error if the asset doesn't exist.
    /// * Throws an error if the account is already registered for this asset.
    ///
    /// # Example
    /// ```javascript
    /// const accountKeys = MasterSeed.fromMnemonic(mnemonic).deriveAccountKeys(0);
    /// const registration = accountKeys.registerAccountAssetProof(assetId, myDid);
    /// const proof = registration.getProof();
    ///
    /// const results = await issuer.registerAccountAsset(proof);
    /// console.log('Account registered at leaf index:', results.leafIndex());
    ///
    /// // Track the state locally. A registration has no pending state, so set the leaf index.
    /// const accountState = registration.getAccountAssetState();
    /// accountState.setLeafIndex(results.leafIndex());
    /// ```
    #[wasm_bindgen(js_name = registerAccountAsset)]
    pub async fn register_account_asset(
        &mut self,
        proof: &AccountAssetRegistrationProof,
    ) -> Result<AccountStateResult, JsValue> {
        // Wrap the proof in a batched proof.
        let proof = BatchedAccountAssetRegistrationProof::<()> {
            proofs: vec![proof.inner.clone()].try_into().map_err(|_| {
                WasmError::invalid_input("Too many account asset registration proofs")
            })?,
        };

        let res = self
            .submit_and_watch(
                self.api
                    .call()
                    .confidential_assets()
                    .register_account_assets(scale_convert(&proof)?)
                    .map_err(|e| {
                        WasmError::chain(format!(
                            "Failed to create register account asset call: {}",
                            e
                        ))
                    })?,
            )
            .await
            .map_err(|e| {
                WasmError::chain(format!(
                    "Failed to submit register account asset call: {}",
                    e
                ))
            })?;

        Ok(
            AccountStateResult::from_tx(
                res,
                "Failed to process register account asset transaction",
            )
            .await?,
        )
    }

    /// Mint confidential asset tokens to an account.
    ///
    /// This transaction creates new tokens of a confidential asset and adds them to the account's balance.
    /// Only authorized issuers (typically the asset creator) can mint. The minting amount is hidden
    /// within the zero-knowledge proof.
    ///
    /// # Arguments
    /// * `proof` - An `AssetMintingProof` generated from
    ///   `AccountAssetState.assetMintingProof(keys, path, amount)`.
    ///
    /// # Returns
    /// An `AccountStateResult` containing:
    /// - The new leaf index where the updated account state was inserted
    /// - The block hash where the minting was confirmed
    ///
    /// # Errors
    /// * Throws an error if the proof validation fails.
    /// * Throws an error if the account is not registered for the asset.
    /// * Throws an error if proof generation failed (e.g., invalid path).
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
    /// const mintingProof = accountState.assetMintingProof(keys, leafPath, mintAmount);
    ///
    /// // Submit the minting transaction
    /// const results = await issuer.mintAsset(mintingProof);
    /// console.log('Minted at block:', results.blockHash());
    ///
    /// // Update the account state with the new leaf index
    /// accountState.commitPendingState(results.leafIndex());
    /// console.log('New balance:', accountState.balance());
    /// ```
    #[wasm_bindgen(js_name = mintAsset)]
    pub async fn mint_asset(
        &mut self,
        proof: &AssetMintingProof,
    ) -> Result<AccountStateResult, JsValue> {
        let res = self
            .submit_and_watch(
                self.api
                    .call()
                    .confidential_assets()
                    .mint_asset(scale_convert(&proof.inner)?)
                    .map_err(|e| {
                        WasmError::chain(format!("Failed to create mint asset call: {}", e))
                    })?,
            )
            .await
            .map_err(|e| WasmError::chain(format!("Failed to submit mint asset call: {}", e)))?;

        Ok(AccountStateResult::from_tx(res, "Failed to process mint asset transaction").await?)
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
    /// # Returns
    /// A `CreateSettlementResult` containing:
    /// - The settlement reference (a unique identifier for this settlement)
    /// - The block hash where the settlement was created
    ///
    /// # Errors
    /// * Throws an error if the proof validation fails.
    /// * Throws an error if the proof references assets that don't exist.
    /// * Throws an error if transaction submission fails.
    /// * Throws an error if no `SettlementCreated` event is found.
    ///
    /// # Example
    /// ```javascript
    /// // Build the settlement proof
    /// const settlementBuilder = new SettlementBuilder("My settlement", blockNumber, assetTreeRoot);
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
        &mut self,
        proof: &SettlementProof,
    ) -> Result<CreateSettlementResult, JsValue> {
        let res = self
            .submit_and_watch(
                self.api
                    .call()
                    .confidential_assets()
                    .create_settlement(scale_convert(&proof.inner)?)
                    .map_err(|e| {
                        WasmError::chain(format!("Failed to create settlement call: {}", e))
                    })?,
            )
            .await
            .map_err(|e| WasmError::chain(format!("Failed to submit settlement call: {}", e)))?;

        Ok(
            CreateSettlementResult::from_tx(res, "Failed to process create settlement transaction")
                .await?,
        )
    }

    /// Creates and settles a settlement in one transaction.
    ///
    /// # Arguments
    /// * `proof` - An `InstantSettlementProof` from `InstantSettlementProofBuilder.build()`.
    ///
    /// # Returns
    /// An `InstantSettlementResult` with the block hash, the settlement reference and the new
    /// account leaf index of every leg's sender and receiver.
    ///
    /// # Errors
    /// * Throws an error if the settlement or an affirmation proof is invalid, or the settlement
    ///   doesn't finalize.
    ///
    /// # Example
    /// ```javascript
    /// const results = await issuer.executeInstantSettlement(builder.build());
    /// senderState.commitPendingState(results.senderLeafIndex(0));
    /// receiverState.commitPendingState(results.receiverLeafIndex(0));
    /// ```
    #[wasm_bindgen(js_name = executeInstantSettlement)]
    pub async fn execute_instant_settlement(
        &mut self,
        proof: &InstantSettlementProof,
    ) -> Result<InstantSettlementResult, JsValue> {
        let res = self
            .submit_and_watch(
                self.api
                    .call()
                    .confidential_assets()
                    .execute_instant_settlement(scale_convert(&proof.inner)?)
                    .map_err(|e| {
                        WasmError::chain(format!("Failed to create instant settlement call: {}", e))
                    })?,
            )
            .await
            .map_err(|e| {
                WasmError::chain(format!("Failed to submit instant settlement call: {}", e))
            })?;

        InstantSettlementResult::from_tx(res)
            .await
            .map_err(|e| {
                WasmError::chain(format!(
                    "Failed to process instant settlement transaction: {}",
                    e
                ))
            })
            .map_err(JsValue::from)
    }

    /// Sender affirmation of a settlement leg.
    ///
    /// This transaction allows the sender (issuer/payer) of a settlement leg to affirm their
    /// commitment to the transfer. After a sender affirms, their confidential balance is deducted
    /// and the assets are held in a pending state until the receiver claims them.
    ///
    /// # Arguments
    /// * `proof` - A `SenderAffirmationProof` generated from
    ///   `AccountAssetState.senderAffirmProof(keys, path, settlementRef, legId, encryptedLeg, assetId, amount)`.
    ///
    /// # Returns
    /// An `AccountStateResult` containing:
    /// - The new leaf index where the sender's updated account state was inserted
    /// - The block hash where the affirmation was confirmed
    ///
    /// # Errors
    /// * Throws an error if the proof validation fails.
    /// * Throws an error if the sender doesn't have sufficient balance.
    /// * Throws an error if the settlement or leg doesn't exist.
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
    /// const proof = senderState.senderAffirmProof(
    ///     senderKeys,
    ///     senderPath,
    ///     settlementRef,
    ///     0,  // leg_id
    ///     encryptedLeg,
    ///     assetId,
    ///     null  // amount (pass null to use the amount from the encrypted leg)
    /// );
    ///
    /// // Submit affirmation
    /// const results = await signer.senderAffirmation(proof);
    /// senderState.commitPendingState(results.leafIndex());
    /// console.log('Sender affirmed at block:', results.blockHash());
    /// ```
    #[wasm_bindgen(js_name = senderAffirmation)]
    pub async fn sender_affirmation(
        &mut self,
        proof: &SenderAffirmationProof,
    ) -> Result<AccountStateResult, JsValue> {
        let res = self
            .submit_and_watch(
                self.api
                    .call()
                    .confidential_assets()
                    .sender_affirmation(scale_convert(&proof.inner)?)
                    .map_err(|e| {
                        WasmError::chain(format!("Failed to create sender affirmation call: {}", e))
                    })?,
            )
            .await
            .map_err(|e| {
                WasmError::chain(format!("Failed to submit sender affirmation call: {}", e))
            })?;

        Ok(
            AccountStateResult::from_tx(res, "Failed to process sender affirmation transaction")
                .await?,
        )
    }

    /// Sender counter update.
    ///
    /// This transaction updates the sender's transaction counter. The counter is a monotonically
    /// increasing value used to prevent replay attacks and maintain transaction ordering for a sender.
    /// This is typically called after each settlement transaction by the sender.
    ///
    /// # Arguments
    /// * `proof` - A `SenderCounterUpdateProof` generated from
    ///   `AccountAssetState.senderCounterUpdateProof(keys, path, newCounter)`.
    ///
    /// # Returns
    /// An `AccountStateResult` containing:
    /// - The new leaf index where the updated account state was inserted
    /// - The block hash where the update was confirmed
    ///
    /// # Errors
    /// * Throws an error if the proof validation fails.
    /// * Throws an error if the new counter is not greater than the current counter.
    /// * Throws an error if the account is not registered.
    ///
    /// # Example
    /// ```javascript
    /// // After a settlement, update the counter
    /// const newCounter = senderState.counter() + 1;
    ///
    /// const accountCurveTree = await client.getAccountCurveTree();
    /// const path = await accountCurveTree.getLeafPathAndRoot(senderState.leafIndex());
    ///
    /// const proof = senderState.senderCounterUpdateProof(
    ///     senderKeys,
    ///     path,
    ///     newCounter
    /// );
    ///
    /// const results = await signer.senderCounterUpdate(proof);
    /// senderState.commitPendingState(results.leafIndex());
    /// ```
    #[wasm_bindgen(js_name = senderCounterUpdate)]
    pub async fn sender_counter_update(
        &mut self,
        proof: &SenderCounterUpdateProof,
    ) -> Result<AccountStateResult, JsValue> {
        let res = self
            .submit_and_watch(
                self.api
                    .call()
                    .confidential_assets()
                    .sender_update_counter(scale_convert(&proof.inner)?)
                    .map_err(|e| {
                        WasmError::chain(format!(
                            "Failed to create sender update counter call: {}",
                            e
                        ))
                    })?,
            )
            .await
            .map_err(|e| {
                WasmError::chain(format!(
                    "Failed to submit sender update counter call: {}",
                    e
                ))
            })?;

        Ok(
            AccountStateResult::from_tx(res, "Failed to process sender counter update transaction")
                .await?,
        )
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
    ///   `AccountAssetState.senderRevertProof(keys, path, settlementRef, legId, legEnc, assetId, amount)`.
    ///
    /// # Returns
    /// An `AccountStateResult` containing:
    /// - The new leaf index where the sender's restored account state was inserted
    /// - The block hash where the reversal was confirmed
    ///
    /// # Errors
    /// Throws `Chain` `Failed to create sender revert call: ...` or `Failed to submit sender
    /// revert call: ...` if the transaction can't be built or submitted, and `Failed to process
    /// sender revert transaction: ...` if it fails, for example when the chain refuses it.
    ///
    /// # Example
    /// ```javascript
    /// // Revert a previously affirmed leg
    /// const accountCurveTree = await client.getAccountCurveTree();
    /// const path = await accountCurveTree.getLeafPathAndRoot(senderState.leafIndex());
    ///
    /// const proof = senderState.senderRevertProof(
    ///     senderKeys,
    ///     path,
    ///     settlementRef,
    ///     0,  // leg_id
    ///     encryptedLeg,
    ///     assetId,
    ///     null
    /// );
    ///
    /// try {
    ///     const results = await signer.senderRevert(proof);
    ///     senderState.commitPendingState(results.leafIndex());
    ///     console.log('Sender reverted at block:', results.blockHash());
    /// } catch (err) {
    ///     // Refused by the chain (a dispatch error such as `SettlementAlreadyExecuted`):
    ///     // nothing changed on chain, so drop the pending state. If the outcome is unknown (a
    ///     // client-side failure after the transaction may have landed), keep it: look up
    ///     // `proof.nullifier()` and resync with `applyObservedTransition` if it landed, or call
    ///     // `discardPendingState()` once you know it didn't. `isChainRefusal` stands for that
    ///     // test.
    ///     if (isChainRefusal(err)) {
    ///         senderState.discardPendingState();
    ///     }
    ///     throw err;
    /// }
    /// ```
    #[wasm_bindgen(js_name = senderRevert)]
    pub async fn sender_revert(
        &mut self,
        proof: &SenderRevertAffirmationProof,
    ) -> Result<AccountStateResult, JsValue> {
        let res = self
            .submit_and_watch(
                self.api
                    .call()
                    .confidential_assets()
                    .sender_revert_affirmation(scale_convert(&proof.inner)?)
                    .map_err(|e| {
                        WasmError::chain(format!("Failed to create sender revert call: {}", e))
                    })?,
            )
            .await
            .map_err(|e| WasmError::chain(format!("Failed to submit sender revert call: {}", e)))?;

        Ok(AccountStateResult::from_tx(res, "Failed to process sender revert transaction").await?)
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
    ///   `AccountAssetState.receiverRevertProof(keys, path, settlementRef, legId, legEnc, assetId, amount)`.
    ///
    /// # Returns
    /// An `AccountStateResult` containing:
    /// - The new leaf index where the receiver's account state was inserted
    /// - The block hash where the revert was confirmed
    ///
    /// # Errors
    /// Throws `Chain` `Failed to create receiver revert call: ...` or `Failed to submit receiver
    /// revert call: ...` if the transaction can't be built or submitted, and `Failed to process
    /// receiver revert transaction: ...` if it fails, for example when the chain refuses it.
    ///
    /// # Example
    /// ```javascript
    /// const accountCurveTree = await client.getAccountCurveTree();
    /// const path = await accountCurveTree.getLeafPathAndRoot(receiverState.leafIndex());
    ///
    /// const proof = receiverState.receiverRevertProof(
    ///     receiverKeys,
    ///     path,
    ///     settlementRef,
    ///     0,  // leg_id
    ///     encryptedLeg,
    ///     assetId,
    ///     null
    /// );
    ///
    /// try {
    ///     const results = await signer.receiverRevert(proof);
    ///     receiverState.commitPendingState(results.leafIndex());
    /// } catch (err) {
    ///     // Refused by the chain (a dispatch error such as `SettlementAlreadyExecuted`):
    ///     // nothing changed on chain, so drop the pending state. If the outcome is unknown (a
    ///     // client-side failure after the transaction may have landed), keep it: look up
    ///     // `proof.nullifier()` and resync with `applyObservedTransition` if it landed, or call
    ///     // `discardPendingState()` once you know it didn't. `isChainRefusal` stands for that
    ///     // test.
    ///     if (isChainRefusal(err)) {
    ///         receiverState.discardPendingState();
    ///     }
    ///     throw err;
    /// }
    /// ```
    #[wasm_bindgen(js_name = receiverRevert)]
    pub async fn receiver_revert(
        &mut self,
        proof: &ReceiverRevertAffirmationProof,
    ) -> Result<AccountStateResult, JsValue> {
        let res = self
            .submit_and_watch(
                self.api
                    .call()
                    .confidential_assets()
                    .receiver_revert_affirmation(scale_convert(&proof.inner)?)
                    .map_err(|e| {
                        WasmError::chain(format!("Failed to create receiver revert call: {}", e))
                    })?,
            )
            .await
            .map_err(|e| {
                WasmError::chain(format!("Failed to submit receiver revert call: {}", e))
            })?;

        Ok(
            AccountStateResult::from_tx(res, "Failed to process receiver revert transaction")
                .await?,
        )
    }

    /// Receiver affirmation of a settlement leg.
    ///
    /// This transaction allows the receiver (beneficiary) of a settlement leg to affirm their
    /// commitment to receive the assets. After affirming, the receiver is ready to claim the
    /// assets. Both parties (sender and receiver) must affirm before assets can be claimed.
    ///
    /// # Arguments
    /// * `proof` - A `ReceiverAffirmationProof` generated from
    ///   `AccountAssetState.receiverAffirmProof(keys, path, settlementRef, legId, encryptedLeg, assetId, amount)`.
    ///
    /// # Returns
    /// An `AccountStateResult` containing:
    /// - The new leaf index where the receiver's updated account state was inserted
    /// - The block hash where the affirmation was confirmed
    ///
    /// # Errors
    /// * Throws an error if the proof validation fails.
    /// * Throws an error if the receiver's account is not registered for the asset.
    /// * Throws an error if the settlement or leg doesn't exist.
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
    /// const proof = receiverState.receiverAffirmProof(
    ///     receiverKeys,
    ///     receiverPath,
    ///     settlementRef,
    ///     0,  // leg_id
    ///     encryptedLeg,
    ///     assetId,
    ///     null  // amount (pass null to use the amount from the encrypted leg)
    /// );
    ///
    /// // Submit affirmation
    /// const results = await signer.receiverAffirmation(proof);
    /// receiverState.commitPendingState(results.leafIndex());
    /// console.log('Receiver affirmed at block:', results.blockHash());
    /// ```
    #[wasm_bindgen(js_name = receiverAffirmation)]
    pub async fn receiver_affirmation(
        &mut self,
        proof: &ReceiverAffirmationProof,
    ) -> Result<AccountStateResult, JsValue> {
        let res = self
            .submit_and_watch(
                self.api
                    .call()
                    .confidential_assets()
                    .receiver_affirmation(scale_convert(&proof.inner)?)
                    .map_err(|e| {
                        WasmError::chain(format!(
                            "Failed to create receiver affirmation call: {}",
                            e
                        ))
                    })?,
            )
            .await
            .map_err(|e| {
                WasmError::chain(format!("Failed to submit receiver affirmation call: {}", e))
            })?;

        Ok(
            AccountStateResult::from_tx(res, "Failed to process receiver affirmation transaction")
                .await?,
        )
    }

    /// Receiver claim of a settlement leg.
    ///
    /// This transaction allows the receiver to claim (finalize receipt of) the confidential assets
    /// from a settlement leg. After claiming, the receiver's balance increases by the transferred amount.
    /// Both the sender and receiver must have affirmed the settlement before claiming is possible.
    ///
    /// # Arguments
    /// * `proof` - A `ReceiverClaimProof` generated from
    ///   `AccountAssetState.receiverClaimProof(keys, path, settlementRef, legId, encryptedLeg, assetId, amount)`.
    ///
    /// # Returns
    /// An `AccountStateResult` containing:
    /// - The new leaf index where the receiver's account state with increased balance was inserted
    /// - The block hash where the claim was confirmed
    ///
    /// # Errors
    /// * Throws an error if the proof validation fails.
    /// * Throws an error if the sender has not affirmed the settlement.
    /// * Throws an error if the receiver has not affirmed the settlement.
    /// * Throws an error if the receiver has already claimed the assets.
    ///
    /// # Example
    /// ```javascript
    /// // After both sender and receiver have affirmed, receiver can claim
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
    ///     settlementRef,
    ///     0,  // leg_id
    ///     encryptedLeg,
    ///     assetId,
    ///     null  // amount (pass null to use the amount from the encrypted leg)
    /// );
    ///
    /// // Submit the claim
    /// const results = await signer.receiverClaim(proof);
    /// receiverState.commitPendingState(results.leafIndex());
    /// console.log('Receiver claimed assets at block:', results.blockHash());
    /// console.log('New balance:', receiverState.balance());
    /// ```
    #[wasm_bindgen(js_name = receiverClaim)]
    pub async fn receiver_claim(
        &mut self,
        proof: &ReceiverClaimProof,
    ) -> Result<AccountStateResult, JsValue> {
        let res = self
            .submit_and_watch(
                self.api
                    .call()
                    .confidential_assets()
                    .receiver_claim(scale_convert(&proof.inner)?)
                    .map_err(|e| {
                        WasmError::chain(format!("Failed to create receiver claim call: {}", e))
                    })?,
            )
            .await
            .map_err(|e| {
                WasmError::chain(format!("Failed to submit receiver claim call: {}", e))
            })?;

        Ok(
            AccountStateResult::from_tx(res, "Failed to process receiver claim transaction")
                .await?,
        )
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
    /// `AccountAssetState.instantSenderAffirmProof()`.
    ///
    /// The returned leaf is this account's: at Polymesh v8.2.1 the transaction inserts only the
    /// affirming account's state (one `AccountStateUpdated` event), and executing the settlement
    /// inserts none.
    ///
    /// # Arguments
    /// * `proof` - An `InstantSenderAffirmationProof` generated from
    ///   `AccountAssetState.instantSenderAffirmProof(keys, path, settlementRef, legId, legEnc, assetId, amount)`.
    ///
    /// # Returns
    /// An `AccountStateResult` containing:
    /// - The new leaf index where the sender's updated account state was inserted
    /// - The block hash where the affirmation was confirmed
    ///
    /// # Errors
    /// Throws `Chain` `Failed to create instant sender affirmation call: ...` or
    /// `Failed to submit instant sender affirmation call: ...` if the transaction can't be
    /// built or submitted, and
    /// `Failed to process instant sender affirmation transaction: ...` if it fails, for example
    /// when the chain refuses it.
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
    ///     // `senderAffirmProof()` instead), or this account has already affirmed the leg.
    ///     throw new Error(
    ///         "An instant affirmation would be refused: not the settlement's last pending " +
    ///         'affirmation for this sender'
    ///     );
    /// }
    ///
    /// const accountCurveTree = await client.getAccountCurveTree();
    /// const path = await accountCurveTree.getLeafPathAndRoot(senderState.leafIndex());
    /// const proof = senderState.instantSenderAffirmProof(
    ///     senderKeys,
    ///     path,
    ///     settlementRef,
    ///     0,  // leg_id
    ///     encryptedLeg,
    ///     assetId,
    ///     null
    /// );
    ///
    /// try {
    ///     const results = await signer.instantSenderAffirmation(proof);
    ///     senderState.commitPendingState(results.leafIndex());
    /// } catch (err) {
    ///     // Refused by the chain (a dispatch error such as `NotLastPendingAffirmation`):
    ///     // nothing changed on chain, so drop the pending state. If the outcome is unknown (a
    ///     // client-side failure after the transaction may have landed), keep it: look up
    ///     // `proof.nullifier()` and resync with `applyObservedTransition` if it landed, or call
    ///     // `discardPendingState()` once you know it didn't. `isChainRefusal` stands for that
    ///     // test.
    ///     if (isChainRefusal(err)) {
    ///         senderState.discardPendingState();
    ///     }
    ///     throw err;
    /// }
    /// ```
    #[wasm_bindgen(js_name = instantSenderAffirmation)]
    pub async fn instant_sender_affirmation(
        &mut self,
        proof: &InstantSenderAffirmationProof,
    ) -> Result<AccountStateResult, JsValue> {
        let res = self
            .submit_and_watch(
                self.api
                    .call()
                    .confidential_assets()
                    .instant_sender_affirmation(scale_convert(&proof.inner)?)
                    .map_err(|e| {
                        WasmError::chain(format!(
                            "Failed to create instant sender affirmation call: {}",
                            e
                        ))
                    })?,
            )
            .await
            .map_err(|e| {
                WasmError::chain(format!(
                    "Failed to submit instant sender affirmation call: {}",
                    e
                ))
            })?;

        Ok(AccountStateResult::from_tx(
            res,
            "Failed to process instant sender affirmation transaction",
        )
        .await?)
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
    /// `AccountAssetState.instantReceiverAffirmProof()`.
    ///
    /// The returned leaf is this account's: at Polymesh v8.2.1 the transaction inserts only the
    /// affirming account's state (one `AccountStateUpdated` event), and executing the settlement
    /// inserts none.
    ///
    /// # Arguments
    /// * `proof` - An `InstantReceiverAffirmationProof` generated from
    ///   `AccountAssetState.instantReceiverAffirmProof(keys, path, settlementRef, legId, legEnc, assetId, amount)`.
    ///
    /// # Returns
    /// An `AccountStateResult` containing:
    /// - The new leaf index where the receiver's updated account state was inserted
    /// - The block hash where the affirmation was confirmed
    ///
    /// # Errors
    /// Throws `Chain` `Failed to create instant receiver affirmation call: ...` or
    /// `Failed to submit instant receiver affirmation call: ...` if the transaction can't be
    /// built or submitted, and
    /// `Failed to process instant receiver affirmation transaction: ...` if it fails, for
    /// example when the chain refuses it.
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
    ///     // `receiverAffirmProof()` instead), or this account has already affirmed the leg.
    ///     throw new Error(
    ///         "An instant affirmation would be refused: not the settlement's last pending " +
    ///         'affirmation for this receiver'
    ///     );
    /// }
    ///
    /// const accountCurveTree = await client.getAccountCurveTree();
    /// const path = await accountCurveTree.getLeafPathAndRoot(receiverState.leafIndex());
    /// const proof = receiverState.instantReceiverAffirmProof(
    ///     receiverKeys,
    ///     path,
    ///     settlementRef,
    ///     0,  // leg_id
    ///     encryptedLeg,
    ///     assetId,
    ///     null
    /// );
    ///
    /// try {
    ///     const results = await signer.instantReceiverAffirmation(proof);
    ///     receiverState.commitPendingState(results.leafIndex());
    /// } catch (err) {
    ///     // Refused by the chain (a dispatch error such as `NotLastPendingAffirmation`):
    ///     // nothing changed on chain, so drop the pending state. If the outcome is unknown (a
    ///     // client-side failure after the transaction may have landed), keep it: look up
    ///     // `proof.nullifier()` and resync with `applyObservedTransition` if it landed, or call
    ///     // `discardPendingState()` once you know it didn't. `isChainRefusal` stands for that
    ///     // test.
    ///     if (isChainRefusal(err)) {
    ///         receiverState.discardPendingState();
    ///     }
    ///     throw err;
    /// }
    /// ```
    #[wasm_bindgen(js_name = instantReceiverAffirmation)]
    pub async fn instant_receiver_affirmation(
        &mut self,
        proof: &InstantReceiverAffirmationProof,
    ) -> Result<AccountStateResult, JsValue> {
        let res = self
            .submit_and_watch(
                self.api
                    .call()
                    .confidential_assets()
                    .instant_receiver_affirmation(scale_convert(&proof.inner)?)
                    .map_err(|e| {
                        WasmError::chain(format!(
                            "Failed to create instant receiver affirmation call: {}",
                            e
                        ))
                    })?,
            )
            .await
            .map_err(|e| {
                WasmError::chain(format!(
                    "Failed to submit instant receiver affirmation call: {}",
                    e
                ))
            })?;

        Ok(AccountStateResult::from_tx(
            res,
            "Failed to process instant receiver affirmation transaction",
        )
        .await?)
    }

    /// Mediator affirmation of a settlement leg.
    ///
    /// This transaction allows a mediator to affirm their role in a settlement leg.
    ///
    /// # Arguments
    /// * `proof` - A `MediatorAffirmationProof` generated from
    ///   `mediatorKey.mediatorAffirmationProof(settlementRef, legId, encryptedLeg, accept, assetId, amount)`.
    ///
    /// # Returns
    /// A hexadecimal string representing the block hash where the affirmation was included, or
    /// `null` if the node's status updates ended before reporting a block.
    ///
    /// # Errors
    /// * Throws an error if the proof validation fails.
    /// * Throws an error if the settlement or leg doesn't exist.
    /// * Throws an error if the transaction submission fails.
    ///
    /// # Example
    /// ```javascript
    /// // As a mediator, affirm your role in the settlement leg
    /// const legs = await client.getSettlementLegs(settlementRef);
    /// const encryptedLeg = legs.getLeg(0);
    ///
    /// // Generate mediator affirmation proof
    /// const proof = mediatorKey.mediatorAffirmationProof(
    ///    settlementRef,
    ///    0,  // leg_id
    ///    encryptedLeg,
    ///    true,  // accept the leg
    ///    assetId,
    ///    null  // amount (pass null to use the amount from the encrypted leg)
    /// );
    ///
    /// // Submit the affirmation
    /// const blockHash = await signer.mediatorAffirmation(proof);
    /// console.log('Mediator affirmed at block:', blockHash);
    /// ```
    #[wasm_bindgen(js_name = mediatorAffirmation, unchecked_return_type = "string | null")]
    pub async fn mediator_affirmation(
        &mut self,
        proof: &MediatorAffirmationProof,
    ) -> Result<JsValue, JsValue> {
        let mut res = self
            .submit_and_watch(
                self.api
                    .call()
                    .confidential_assets()
                    .mediator_affirmation(scale_convert(&proof.inner)?)
                    .map_err(|e| {
                        WasmError::chain(format!(
                            "Failed to create mediator affirmation call: {}",
                            e
                        ))
                    })?,
            )
            .await
            .map_err(|e| {
                WasmError::chain(format!("Failed to submit mediator affirmation call: {}", e))
            })?;

        // Check if the transaction was successful
        res.ok()
            .await
            .map_err(|e| WasmError::chain(format!("Mediator affirmation call failed: {}", e)))?;

        // Get the block hash.
        let hash = res.wait_in_block().await.map_err(|e| {
            WasmError::chain(format!(
                "Failed to wait for mediator affirmation call to be included: {}",
                e
            ))
        })?;
        Ok(block_hash_to_js(hash))
    }
}

/// Transaction results for creating a settlement on-chain.
///
/// This type contains the settlement reference and block hash resulting from a successful
/// settlement creation transaction. The settlement reference can be used to retrieve the
/// settlement details and legs from the blockchain.
///
/// # Example
/// ```javascript
/// const result = await issuer.createSettlement(proof);
/// const settlementRef = result.settlementRef();
/// const blockHash = result.blockHash();
///
/// // Use the settlement reference to retrieve legs
/// const legs = await client.getSettlementLegs(settlementRef);
/// ```
#[wasm_bindgen]
#[derive(Clone, Debug)]
pub struct CreateSettlementResult {
    pub(crate) block_hash: BlockHash,
    pub(crate) settlement_ref: Option<SettlementRef>,
}

impl CreateSettlementResult {
    /// The result of a settlement-creating transaction. Each error's message starts with
    /// `{context}: `.
    pub async fn from_tx(mut res: TransactionResults<Api>, context: &str) -> WasmResult<Self> {
        let fail = |e: Error| e.with_context(context);
        // Check if the transaction was successful
        res.ok().await.map_err(|e| fail(e.into()))?;

        // Get the block hash.
        let block_hash = res
            .wait_in_block()
            .await
            .map_err(|e| fail(e.into()))?
            .ok_or_else(|| {
                fail(Error::other(
                    "Settlement transaction finalized without success",
                ))
            })?;

        // Process events to find the SettlementCreated event.
        let mut settlement_ref = None;
        let events = res.events().await.map_err(|e| fail(e.into()))?;
        if let Some(events) = events {
            for event in &events.0 {
                if let RuntimeEvent::ConfidentialAssets(
                    ConfidentialAssetsEvent::SettlementCreated {
                        settlement_ref: s_ref,
                        ..
                    },
                ) = &event.event
                {
                    settlement_ref = Some(from_chain(s_ref).map_err(|e| fail(e.into()))?);
                }
            }
        }

        Ok(CreateSettlementResult {
            block_hash,
            settlement_ref,
        })
    }
}

#[wasm_bindgen]
impl CreateSettlementResult {
    /// Get the block hash where the settlement was created.
    ///
    /// # Returns
    /// A hexadecimal string representing the block hash (e.g., `"0x1234..."`).
    ///
    /// # Example
    /// ```javascript
    /// const blockHash = result.blockHash();
    /// console.log('Settlement created at block:', blockHash);
    /// ```
    #[wasm_bindgen(js_name = blockHash, unchecked_return_type = "string")]
    pub fn block_hash(&self) -> JsValue {
        block_hash_to_js(Some(self.block_hash))
    }

    /// Get the settlement reference, if available.
    ///
    /// The settlement reference is a unique identifier for this settlement and is used to
    /// retrieve settlement legs and perform operations on the settlement.
    ///
    /// # Returns
    /// A hexadecimal string representing the settlement reference (e.g., `"0x1234..."`),
    /// or `null` if the settlement reference could not be determined.
    ///
    /// # Example
    /// ```javascript
    /// const settlementRef = result.settlementRef();
    /// if (settlementRef !== null) {
    ///     const legs = await client.getSettlementLegs(settlementRef);
    /// }
    /// ```
    #[wasm_bindgen(js_name = settlementRef, unchecked_return_type = "string | null")]
    pub fn settlement_ref(&self) -> JsValue {
        match &self.settlement_ref {
            Some(s_ref) => settlement_ref_to_js(s_ref),
            None => JsValue::NULL,
        }
    }
}

/// Transaction results for executing an instant settlement.
///
/// Every leg inserts the sender's and then the receiver's new account leaf, so the leaf indices
/// are in that order.
#[wasm_bindgen]
#[derive(Clone, Debug)]
pub struct InstantSettlementResult {
    pub(crate) block_hash: BlockHash,
    pub(crate) settlement_ref: Option<SettlementRef>,
    pub(crate) leaf_indices: Vec<u64>,
}

impl InstantSettlementResult {
    pub async fn from_tx(mut res: TransactionResults<Api>) -> Result<Self, Error> {
        res.ok().await?;
        let block_hash = res.wait_in_block().await?.ok_or_else(|| {
            Error::other("Instant settlement transaction finalized without success")
        })?;

        let mut settlement_ref = None;
        let mut leaf_indices = Vec::new();
        if let Some(events) = res.events().await? {
            for event in &events.0 {
                match &event.event {
                    RuntimeEvent::ConfidentialAssets(
                        ConfidentialAssetsEvent::SettlementCreated {
                            settlement_ref: s_ref,
                            ..
                        },
                    ) => settlement_ref = Some(scale_convert(s_ref)?),
                    RuntimeEvent::ConfidentialAssets(
                        ConfidentialAssetsEvent::AccountStateLeafInserted { leaf_index, .. },
                    ) => leaf_indices.push(*leaf_index),
                    _ => {}
                }
            }
        }

        Ok(InstantSettlementResult {
            block_hash,
            settlement_ref,
            leaf_indices,
        })
    }

    fn leaf_index(&self, position: usize) -> Result<u64, JsValue> {
        self.leaf_indices.get(position).copied().ok_or_else(|| {
            WasmError::invalid_input(format!(
                "Instant settlement inserted only {} account leaves",
                self.leaf_indices.len()
            ))
            .into()
        })
    }
}

#[wasm_bindgen]
impl InstantSettlementResult {
    /// Gets the block hash where the settlement executed.
    #[wasm_bindgen(js_name = blockHash)]
    pub fn block_hash(&self) -> JsValue {
        block_hash_to_js(Some(self.block_hash))
    }

    /// Gets the settlement reference, or `null` if the event was not found.
    #[wasm_bindgen(js_name = settlementRef)]
    pub fn settlement_ref(&self) -> JsValue {
        match &self.settlement_ref {
            Some(s_ref) => settlement_ref_to_js(s_ref),
            None => JsValue::NULL,
        }
    }

    /// Gets every new account leaf index, the sender's then the receiver's for each leg.
    #[wasm_bindgen(js_name = leafIndices)]
    pub fn leaf_indices(&self) -> Vec<u64> {
        self.leaf_indices.clone()
    }

    /// Gets the sender's new account leaf index for leg `leg_id`.
    ///
    /// # Errors
    /// * Throws an `InvalidInput` error if `leg_id` is not an integer from 0 to 2^32 - 1, or the
    ///   transaction has no leaf for that leg.
    #[wasm_bindgen(js_name = senderLeafIndex)]
    pub fn sender_leaf_index(
        &self,
        #[wasm_bindgen(unchecked_param_type = "number")] leg_id: JsValue,
    ) -> Result<u64, JsValue> {
        let leg_id = parse_u32(&leg_id, "legId")?;
        self.leaf_index(2 * leg_id as usize)
    }

    /// Gets the receiver's new account leaf index for leg `leg_id`.
    ///
    /// # Errors
    /// * Throws an `InvalidInput` error if `leg_id` is not an integer from 0 to 2^32 - 1, or the
    ///   transaction has no leaf for that leg.
    #[wasm_bindgen(js_name = receiverLeafIndex)]
    pub fn receiver_leaf_index(
        &self,
        #[wasm_bindgen(unchecked_param_type = "number")] leg_id: JsValue,
    ) -> Result<u64, JsValue> {
        let leg_id = parse_u32(&leg_id, "legId")?;
        self.leaf_index(2 * leg_id as usize + 1)
    }
}

/// Transaction results for creating a confidential asset on-chain.
///
/// This type contains the created asset's state and the block hash where the asset was created.
/// The asset state includes the asset ID, mediators, and auditors configured for the asset.
///
/// # Example
/// ```javascript
/// const result = await issuer.createAsset("My Asset", "MYA", 6, [], [auditorKey], "My Confidential Asset");
/// const assetId = result.assetId();
/// const assetState = result.assetState();
/// const blockHash = result.blockHash();
///
/// console.log('Asset ID:', assetId);
/// console.log('Created at:', blockHash);
/// ```
#[wasm_bindgen]
#[derive(Clone, Debug)]
pub struct CreateAssetResult {
    pub(crate) asset_state: AssetState,
    pub(crate) block_hash: BlockHash,
}

#[wasm_bindgen]
impl CreateAssetResult {
    /// Get the created asset state.
    ///
    /// # Returns
    /// An `AssetState` object containing the asset ID, mediators, and auditors.
    ///
    /// # Example
    /// ```javascript
    /// const assetState = result.assetState();
    /// console.log('Asset ID:', assetState.assetId());
    /// console.log('Mediators:', assetState.mediatorCount());
    /// console.log('Auditors:', assetState.auditorCount());
    /// ```
    #[wasm_bindgen(js_name = assetState)]
    pub fn asset_state(&self) -> AssetState {
        self.asset_state.clone()
    }

    /// Get the asset ID.
    ///
    /// # Returns
    /// The numeric ID of the created asset.
    ///
    /// # Example
    /// ```javascript
    /// const assetId = result.assetId();
    /// console.log('Created asset ID:', assetId);
    /// ```
    #[wasm_bindgen(js_name = assetId)]
    pub fn asset_id(&self) -> u32 {
        self.asset_state.asset_id()
    }

    /// Get the block hash where the asset was created.
    ///
    /// # Returns
    /// A hexadecimal string representing the block hash (e.g., `"0x1234..."`).
    ///
    /// # Example
    /// ```javascript
    /// const blockHash = result.blockHash();
    /// console.log('Asset created at block:', blockHash);
    /// ```
    #[wasm_bindgen(js_name = blockHash, unchecked_return_type = "string")]
    pub fn block_hash(&self) -> JsValue {
        block_hash_to_js(Some(self.block_hash))
    }
}

/// Account state transaction results.
///
/// This type is returned for transactions that create or modify account states (registration,
/// minting, affirmations, claims, etc.). It contains the leaf index where the account's new state
/// was inserted in the account curve tree, that state's commitment, and the block hash where the
/// transaction was confirmed. Both come from the transaction's `AccountStateUpdated` event; a
/// transaction without one throws `Chain`.
///
/// # Usage
/// After a successful account state transaction, use the `leafIndex()` to update your local
/// `AccountAssetState`: `setLeafIndex(leafIndex)` after a registration,
/// `commitPendingState(leafIndex)` after the other transactions. This keeps your local state
/// synchronized with the on-chain state.
///
/// # Example
/// ```javascript
/// const results = await issuer.mintAsset(proof);
/// const blockHash = results.blockHash();
/// const newLeafIndex = results.leafIndex();
///
/// // Update local state
/// accountState.commitPendingState(newLeafIndex);
///
/// console.log('Transaction confirmed at block:', blockHash);
/// console.log('New account leaf index:', newLeafIndex);
/// console.log('Updated balance:', accountState.balance());
/// ```
#[wasm_bindgen]
#[derive(Clone, Debug)]
pub struct AccountStateResult {
    pub(crate) block_hash: BlockHash,
    pub(crate) leaf_index: u64,
    pub(crate) commitment: String,
}

impl AccountStateResult {
    /// The result of an account-state transaction. Each error's message starts with
    /// `{context}: `.
    pub async fn from_tx(mut res: TransactionResults<Api>, context: &str) -> WasmResult<Self> {
        let fail = |e: Error| e.with_context(context);
        // Check if the transaction was successful
        res.ok().await.map_err(|e| fail(e.into()))?;

        // Get the block hash.
        let block_hash = res
            .wait_in_block()
            .await
            .map_err(|e| fail(e.into()))?
            .ok_or_else(|| {
                fail(Error::other(
                    "Account state transaction finalized without success",
                ))
            })?;

        // Read the new account state from the `AccountStateUpdated` event.
        let events: Vec<RuntimeEvent> = res
            .events()
            .await
            .map_err(|e| fail(e.into()))?
            .map(|events| events.0.iter().map(|record| record.event.clone()).collect())
            .unwrap_or_default();
        let (leaf_index, commitment) =
            account_state_from_events(&events, &block_hash).map_err(|e| fail(e.into()))?;

        Ok(AccountStateResult {
            block_hash,
            leaf_index,
            commitment,
        })
    }
}

/// The leaf index and commitment of the account state a transaction inserted, both from its last
/// `ConfidentialAssets.AccountStateUpdated` event. The commitment is `0x` + the lowercase hex of
/// its SCALE encoding (as `AccountAssetState.commitment()`). The deprecated
/// `AccountStateLeafInserted` event is not read.
///
/// No `AccountStateUpdated` event is `Chain`. The transaction was included in `block_hash` all the
/// same, which the message names.
pub(crate) fn account_state_from_events(
    events: &[RuntimeEvent],
    block_hash: &BlockHash,
) -> WasmResult<(u64, String)> {
    events
        .iter()
        .rev()
        .find_map(|event| match event {
            RuntimeEvent::ConfidentialAssets(ConfidentialAssetsEvent::AccountStateUpdated {
                leaf_index,
                account_commitment,
                ..
            }) => Some((*leaf_index, commitment_hex(account_commitment))),
            _ => None,
        })
        .ok_or_else(|| {
            WasmError::chain(format!(
                "No AccountStateUpdated event in the transaction's events (the transaction was \
                 included in block {}; is the node Polymesh v8.2.1?)",
                hex_encode(&block_hash.0)
            ))
        })
}

fn commitment_hex(commitment: &AccountStateCommitment) -> String {
    hex_encode(&commitment.encode())
}

#[wasm_bindgen]
impl AccountStateResult {
    /// Get the block hash where the account state was modified.
    ///
    /// # Returns
    /// A hexadecimal string representing the block hash (e.g., `"0x1234..."`).
    ///
    /// # Example
    /// ```javascript
    /// const blockHash = results.blockHash();
    /// console.log('Transaction included in block:', blockHash);
    /// ```
    #[wasm_bindgen(js_name = blockHash, unchecked_return_type = "string")]
    pub fn block_hash(&self) -> JsValue {
        block_hash_to_js(Some(self.block_hash))
    }

    /// Get the leaf index of the account state in the account curve tree.
    ///
    /// After a successful transaction, use this value to update your local `AccountAssetState`:
    /// `accountState.setLeafIndex(leafIndex)` after a registration (which leaves no pending
    /// state), `accountState.commitPendingState(leafIndex)` after the other transactions. This
    /// keeps your local state synchronized with the on-chain account tree.
    ///
    /// # Returns
    /// The leaf index as a `bigint`, from the transaction's `AccountStateUpdated` event.
    ///
    /// # Example
    /// ```javascript
    /// const results = await signer.registerAccountAsset(proof);
    /// const leafIndex = results.leafIndex();
    ///
    /// // A registration leaves no pending state: set the leaf index, don't commit
    /// accountState.setLeafIndex(leafIndex);
    /// console.log('Account is now at leaf index:', leafIndex);
    ///
    /// // After a mint, affirmation, claim, etc.: commit the pending state
    /// const minted = await signer.mintAsset(mintingProof);
    /// accountState.commitPendingState(minted.leafIndex());
    /// ```
    #[wasm_bindgen(js_name = leafIndex)]
    pub fn leaf_index(&self) -> u64 {
        self.leaf_index
    }

    /// Get the commitment of the new account state, from the same `AccountStateUpdated` event as
    /// `leafIndex()`.
    ///
    /// # Returns
    /// `0x` + the lowercase hex of the SCALE-encoded `AccountStateCommitment` (32 bytes), the form
    /// `AccountAssetState.commitment()` returns. After `commitPendingState(leafIndex)` (or
    /// `setLeafIndex` after a registration), the local state's `commitment()` equals it.
    ///
    /// # Example
    /// ```javascript
    /// const results = await signer.mintAsset(mintingProof);
    /// accountState.commitPendingState(results.leafIndex());
    /// console.assert(accountState.commitment() === results.commitment());
    /// ```
    #[wasm_bindgen(js_name = commitment)]
    pub fn commitment(&self) -> String {
        self.commitment.clone()
    }
}

/// Map role names to the custom scopes of their default DART claims. No roles, or an unknown role,
/// is `InvalidInput`.
pub(crate) fn role_claim_scopes(roles: &[String]) -> WasmResult<Vec<Vec<u8>>> {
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
    use crate::polymesh_api::types::polymesh_dart::bp::account::{
        AccountStateCommitment, AccountStateUpdateAction,
    };
    use codec::Decode;

    /// A generated chain type decoded from repeated `byte`s.
    fn decoded<T: Decode>(byte: u8) -> T {
        T::decode(&mut &[byte; 64][..]).unwrap()
    }

    fn commitment(byte: u8) -> AccountStateCommitment {
        decoded(byte)
    }

    /// The event v8.2.1 emits for each new account state.
    fn updated(leaf_index: u64, byte: u8) -> RuntimeEvent {
        RuntimeEvent::ConfidentialAssets(ConfidentialAssetsEvent::AccountStateUpdated {
            leaf_index,
            account_commitment: commitment(byte),
            update_action: AccountStateUpdateAction::SenderAffirmation {
                nullifier: decoded(9),
                leg_ref: decoded(3),
            },
        })
    }

    /// The deprecated event v8.2.1 still emits alongside `AccountStateUpdated`.
    fn leaf_inserted(leaf_index: u64, byte: u8) -> RuntimeEvent {
        RuntimeEvent::ConfidentialAssets(ConfidentialAssetsEvent::AccountStateLeafInserted {
            leaf_index,
            account_commitment: commitment(byte),
        })
    }

    /// The block the test transactions are included in.
    fn block() -> BlockHash {
        BlockHash::repeat_byte(0xab)
    }

    #[test]
    fn leaf_index_from_updated_event() {
        // The chain emits the deprecated event first, then `AccountStateUpdated`.
        let events = [leaf_inserted(7, 1), updated(7, 1)];
        assert_eq!(
            account_state_from_events(&events, &block()),
            Ok((7, format!("0x{}", "01".repeat(32))))
        );
        // A registration's `AccountAssetRegistration` action reads the same.
        let registration = [RuntimeEvent::ConfidentialAssets(
            ConfidentialAssetsEvent::AccountStateUpdated {
                leaf_index: 0,
                account_commitment: commitment(2),
                update_action: AccountStateUpdateAction::AccountAssetRegistration {
                    account: decoded(4),
                    asset_id: 1,
                    counter: 0,
                },
            },
        )];
        assert_eq!(
            account_state_from_events(&registration, &block()),
            Ok((0, format!("0x{}", "02".repeat(32))))
        );
        // With several, the leaf index and the commitment both come from the last.
        let events = [updated(3, 5), leaf_inserted(9, 6), updated(9, 6)];
        assert_eq!(
            account_state_from_events(&events, &block()),
            Ok((9, format!("0x{}", "06".repeat(32))))
        );
    }

    #[test]
    fn leaf_index_missing_event_errors() {
        let e = account_state_from_events(&[], &block()).unwrap_err();
        assert_eq!(e.code, ErrorCode::Chain);
        assert_eq!(
            e.message,
            format!(
                "No AccountStateUpdated event in the transaction's events (the transaction was \
                 included in block 0x{}; is the node Polymesh v8.2.1?)",
                "ab".repeat(32)
            )
        );
    }

    #[test]
    fn leaf_index_ignores_deprecated_event_only() {
        let events = [leaf_inserted(7, 1)];
        let e = account_state_from_events(&events, &block()).unwrap_err();
        assert_eq!(e.code, ErrorCode::Chain);
        assert!(e.message.starts_with("No AccountStateUpdated event"));
    }

    /// An instant affirmation executes the settlement in the same transaction, but at v8.2.1 only
    /// the affirming party's state is inserted: `handle_account_state_update_proof` emits one
    /// `AccountStateUpdated`, and executing or finalizing the settlement emits only
    /// `SettlementStatusUpdated`. So the result is this party's leaf, whichever events come
    /// before or after it.
    #[test]
    fn instant_affirmation_reads_the_affirming_partys_leaf() {
        use crate::polymesh_api::types::pallet_confidential_assets::settlement::SettlementStatus;

        // The events of an instant sender affirmation that executes and finalizes the
        // settlement. This is not v8.2.1's order: v8.2.1 emits `SettlementStatusUpdated`
        // (`Executed`, then `Finalized`) before `LeafInserted` and `AccountStateUpdated`. The
        // result doesn't depend on the order.
        let events = [
            leaf_inserted(12, 4),
            RuntimeEvent::ConfidentialAssets(ConfidentialAssetsEvent::AccountStateUpdated {
                leaf_index: 12,
                account_commitment: commitment(4),
                update_action: AccountStateUpdateAction::InstantSenderAffirmation {
                    nullifier: decoded(9),
                    leg_ref: decoded(3),
                },
            }),
            RuntimeEvent::ConfidentialAssets(ConfidentialAssetsEvent::SettlementStatusUpdated {
                settlement_ref: decoded(3),
                status: SettlementStatus::Executed,
            }),
            RuntimeEvent::ConfidentialAssets(ConfidentialAssetsEvent::SettlementStatusUpdated {
                settlement_ref: decoded(3),
                status: SettlementStatus::Finalized,
            }),
            RuntimeEvent::ConfidentialAssets(ConfidentialAssetsEvent::SenderAffirmed {
                leg_ref: decoded(3),
            }),
            RuntimeEvent::ConfidentialAssets(ConfidentialAssetsEvent::SenderCounterUpdated {
                leg_ref: decoded(3),
            }),
        ];
        assert_eq!(
            account_state_from_events(&events, &block()),
            Ok((12, format!("0x{}", "04".repeat(32))))
        );
    }

    /// The proofs the new signer calls submit convert, with `scale_convert`, into the generated
    /// call arguments without losing a byte.
    #[test]
    fn revert_and_instant_proofs_convert_to_call_arguments() {
        use crate::polymesh_api::types::polymesh_dart::bp::affirmation_proofs as chain;
        use crate::test_support::{mint, settle, setup};
        use crate::AccountAssetState as WasmAccountAssetState;
        use polymesh_dart::ReceiverAffirmationProof as NativeReceiverAffirmationProof;

        /// `native` converts into `T`, and `T` encodes back to the same bytes.
        fn lossless<N: Encode, T: Encode + codec::Decode>(native: &N) {
            let converted: T = scale_convert(native).expect("converts");
            assert_eq!(converted.encode(), native.encode());
        }

        let (mut ledger, asset, mut sender, mut receiver) = setup("sender", "receiver");
        let minting = mint(&ledger, &mut sender, 100);
        sender.commit(&mut ledger, &minting);
        let (leg_ref, leg_enc) = settle(&ledger, &sender, &receiver, &asset, 40);

        let mut state = WasmAccountAssetState::new(sender.state.clone());
        let path = ledger.account_path(sender.leaf_index);
        let instant_send = state
            .instant_sender_affirm(
                &sender.keys,
                &path,
                &leg_ref,
                &leg_enc,
                asset.asset_id,
                None,
                &[],
            )
            .expect("instant sender affirmation proof");
        lossless::<_, chain::InstantSenderAffirmationProof>(&instant_send);

        let mut state = WasmAccountAssetState::new(receiver.state.clone());
        let path = ledger.account_path(receiver.leaf_index);
        let instant_receive = state
            .instant_receiver_affirm(
                &receiver.keys,
                &path,
                &leg_ref,
                &leg_enc,
                asset.asset_id,
                None,
                &[],
            )
            .expect("instant receiver affirmation proof");
        lossless::<_, chain::InstantReceiverAffirmationProof>(&instant_receive);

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
            .receiver_revert(
                &receiver.keys,
                &path,
                &leg_ref,
                &leg_enc,
                asset.asset_id,
                None,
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
}
