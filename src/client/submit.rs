//! Submitting a transaction and classifying its outcome: the one path every `PolymeshSigner`
//! transaction takes.
//!
//! The codes are what a caller's pending-state rule depends on (README "Pending state"):
//! * `Internal`: the call couldn't be built. Nothing was submitted.
//! * `TransactionRefused`: the transaction is in a block and the chain refused it (an
//!   `ExtrinsicFailed` event with a dispatch error), so it changed nothing but the fee.
//! * `Chain`: anything else after the call was built, from a failed submission to a block
//!   without the transaction's result. The transaction may or may not have landed.
//!
//! On success the transaction is in a block (a finalized one if the signer finalizes), and
//! [`Included`] holds that block's hash and the transaction's events.

use crate::polymesh_api::{types::runtime::RuntimeEvent, Api, WrappedCall};
use crate::{WasmError, WasmResult};
use polymesh_api_client::{
    BlockHash, EnumInfo, ExtrinsicResult, Signer, TransactionResults, TransactionStatus,
};

use super::PolymeshSigner;
use crate::core::codec::hex_encode;

/// A transaction the chain executed successfully.
#[derive(Debug)]
pub(crate) struct Included {
    /// What the transaction does, as the error messages name it (`"mint asset"`).
    pub(crate) what: &'static str,
    /// The block it is in: the finalized block if the signer finalizes.
    pub(crate) block_hash: BlockHash,
    /// The transaction's own events, in order.
    pub(crate) events: Vec<RuntimeEvent>,
}

impl Included {
    /// `e` with its message prefixed by `Failed to process {what} transaction: `, for an error in
    /// reading the transaction's events. The code is kept.
    pub(crate) fn fail(&self, e: WasmError) -> WasmError {
        e.with_context(&process_context(self.what))
    }

    /// The `Chain` error for a successful transaction without its expected `event`. The
    /// transaction is in [`Self::block_hash`] all the same, which the message names.
    pub(crate) fn missing_event(&self, event: &str) -> WasmError {
        self.fail(WasmError::chain(format!(
            "No {} event in the transaction's events (the transaction was included in block \
             {}; is the node Polymesh v8.2.1?)",
            event,
            hex_encode(&self.block_hash.0)
        )))
    }

    /// The `Chain` error for a successful transaction whose expected `event` holds a value that
    /// doesn't convert to its DART type (`cause`). Not `DecodeFailed`: the transaction is in
    /// [`Self::block_hash`], which the message names, and only `Chain` and `TransactionRefused`
    /// tell a caller that something was submitted.
    pub(crate) fn bad_event(&self, event: &str, cause: &str) -> WasmError {
        self.fail(WasmError::chain(format!(
            "The {} event doesn't convert: {} (the transaction was included in block {})",
            event,
            cause,
            hex_encode(&self.block_hash.0)
        )))
    }

    /// The last event `f` picks out. A transaction that emits the event more than once is
    /// read the same way for every event: the last one counts.
    pub(crate) fn last_event<T>(&self, f: impl Fn(&RuntimeEvent) -> Option<T>) -> Option<T> {
        last_event(&self.events, f)
    }
}

/// The last of `events` that `f` picks out.
pub(crate) fn last_event<T>(
    events: &[RuntimeEvent],
    f: impl Fn(&RuntimeEvent) -> Option<T>,
) -> Option<T> {
    events.iter().rev().find_map(f)
}

fn process_context(what: &str) -> String {
    format!("Failed to process {} transaction", what)
}

/// The `Chain` error for a transaction whose outcome is unknown.
fn unknown(what: &str, cause: impl std::fmt::Display) -> WasmError {
    WasmError::chain(format!("{}: {}", process_context(what), cause))
}

/// The status line of an unknown outcome: the node's last status for the transaction.
fn last_status(status: Option<&TransactionStatus>) -> String {
    match status {
        Some(status) => format!("last status {:?}", status),
        None => "no status".to_string(),
    }
}

/// The outcome of a transaction in `block_hash`, from its `ExtrinsicSuccess` or
/// `ExtrinsicFailed` event (`None`: neither was found). Only a dispatch error is a refusal;
/// without a result the outcome is unknown, so it is `Chain`.
pub(crate) fn check_result(
    what: &str,
    block_hash: &BlockHash,
    result: Option<&ExtrinsicResult<Api>>,
) -> WasmResult<()> {
    match result {
        Some(ExtrinsicResult::Success(_)) => Ok(()),
        Some(ExtrinsicResult::Failed(_, error)) => {
            let name = error.as_name();
            let doc = error.as_docs().first().copied().unwrap_or_default();
            let doc = if doc.is_empty() {
                String::new()
            } else {
                format!(" ({})", doc.trim())
            };
            Err(WasmError::refused(
                name,
                format!(
                    "{}: refused by the chain in block {}: {}{}",
                    process_context(what),
                    hex_encode(&block_hash.0),
                    name,
                    doc
                ),
            ))
        }
        None => Err(unknown(
            what,
            format!(
                "the transaction's result isn't in the events of block {}",
                hex_encode(&block_hash.0)
            ),
        )),
    }
}

impl PolymeshSigner {
    /// Submit `call` and wait for its outcome: inclusion in a block, then finalization if the
    /// signer finalizes. `what` names the transaction in the error messages: `Failed to create
    /// {what} call: ...` (`Internal`), `Failed to submit {what} call: ...` (`Chain`) and `Failed
    /// to process {what} transaction: ...` (`Chain`, or `TransactionRefused`). See the module
    /// docs for what each code means.
    ///
    /// The signer is held from signing until the transaction is in a block, so concurrent calls
    /// on one `PolymeshSigner` run one after another and take sequential nonces. If the
    /// submission fails or the transaction doesn't reach a block, the signer forgets its nonce,
    /// so the next call reads it from the chain instead of reusing it or leaving a gap.
    pub(crate) async fn submit(
        &self,
        what: &'static str,
        call: polymesh_api_client::Result<WrappedCall>,
    ) -> WasmResult<Included> {
        let call = call
            .map_err(|e| WasmError::internal(format!("Failed to create {} call: {}", what, e)))?;

        let (mut res, in_block) = {
            let mut signer = self.signer.lock().await;
            let mut res: TransactionResults<Api> = match call.submit_and_watch(&mut *signer).await {
                Ok(res) => res,
                Err(e) => {
                    // The node may have taken it before the connection failed.
                    signer.set_nonce(0).await;
                    return Err(WasmError::chain(format!(
                        "Failed to submit {} call: {}",
                        what, e
                    )));
                }
            };
            match res.wait_in_block().await {
                Ok(Some(block)) => (res, block),
                outcome => {
                    signer.set_nonce(0).await;
                    return Err(match outcome {
                        Err(e) => unknown(what, e),
                        _ => unknown(
                            what,
                            format!(
                                "the node stopped reporting the transaction before it was in a \
                                 block ({})",
                                last_status(res.status())
                            ),
                        ),
                    });
                }
            }
        };

        let block_hash = if self.finalize.get() {
            match res.wait_finalized().await {
                Ok(Some(block)) => block,
                Err(e) => return Err(unknown(what, e)),
                Ok(None) => {
                    return Err(unknown(
                        what,
                        format!(
                            "the transaction was in block {} but the node stopped reporting it \
                             before it was finalized ({})",
                            hex_encode(&in_block.0),
                            last_status(res.status())
                        ),
                    ))
                }
            }
        } else {
            in_block
        };

        let result = res
            .extrinsic_result()
            .await
            .map_err(|e| unknown(what, e))?
            .cloned();
        check_result(what, &block_hash, result.as_ref())?;
        let events = res
            .events()
            .await
            .map_err(|e| unknown(what, e))?
            .map(|events| events.0.iter().map(|record| record.event.clone()).collect())
            .unwrap_or_default();
        Ok(Included {
            what,
            block_hash,
            events,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorCode;
    use crate::polymesh_api::types::{
        pallet_confidential_assets::pallet::ConfidentialAssetsError,
        sp_runtime::{DispatchError, ModuleError, RuntimeError},
    };
    use codec::Decode;

    fn block() -> BlockHash {
        BlockHash::repeat_byte(0xab)
    }

    fn info() -> <Api as polymesh_api_client::ChainApi>::DispatchInfo {
        Decode::decode(&mut &[0u8; 64][..]).unwrap()
    }

    fn failed(error: DispatchError) -> ExtrinsicResult<Api> {
        ExtrinsicResult::Failed(info(), error)
    }

    /// A dispatch error is `TransactionRefused`, with the pallet and error name in
    /// `dispatch_error` and in the message, after the call's prefix and the block.
    #[test]
    fn a_dispatch_error_is_refused() {
        let result = failed(DispatchError::Module(ModuleError(
            RuntimeError::ConfidentialAssets(ConfidentialAssetsError::SettlementAlreadyExecuted),
        )));
        let e = check_result("sender revert", &block(), Some(&result)).unwrap_err();
        assert_eq!(e.code, ErrorCode::TransactionRefused);
        assert_eq!(
            e.dispatch_error.as_deref(),
            Some("ConfidentialAssets.SettlementAlreadyExecuted")
        );
        let prefix = format!(
            "Failed to process sender revert transaction: refused by the chain in block 0x{}: \
             ConfidentialAssets.SettlementAlreadyExecuted",
            "ab".repeat(32)
        );
        assert!(e.message.starts_with(&prefix), "{}", e.message);

        // A dispatch error outside a pallet is named by its variant.
        let e = check_result(
            "mint asset",
            &block(),
            Some(&failed(DispatchError::BadOrigin)),
        )
        .unwrap_err();
        assert_eq!(e.code, ErrorCode::TransactionRefused);
        assert_eq!(e.dispatch_error.as_deref(), Some("BadOrigin"));
        assert!(
            e.message.ends_with(": BadOrigin (A bad origin.)"),
            "{}",
            e.message
        );
    }

    #[test]
    fn success_is_ok() {
        let result = ExtrinsicResult::<Api>::Success(info());
        assert_eq!(check_result("mint asset", &block(), Some(&result)), Ok(()));
    }

    /// Without an `ExtrinsicSuccess` or `ExtrinsicFailed` event the outcome is unknown: `Chain`,
    /// never `TransactionRefused`, so the caller keeps its pending state.
    #[test]
    fn no_result_is_an_unknown_outcome() {
        let e = check_result("mint asset", &block(), None).unwrap_err();
        assert_eq!(e.code, ErrorCode::Chain);
        assert_eq!(e.dispatch_error, None);
        assert_eq!(
            e.message,
            format!(
                "Failed to process mint asset transaction: the transaction's result isn't in the \
                 events of block 0x{}",
                "ab".repeat(32)
            )
        );
    }

    /// A polymesh-api-client error while waiting for the outcome, such as a closed connection, is
    /// an unknown outcome too.
    #[test]
    fn client_errors_after_submission_are_unknown_outcomes() {
        let e = unknown(
            "receiver claim",
            polymesh_api_client::Error::RpcClient("gone".into()),
        );
        assert_eq!(e.code, ErrorCode::Chain);
        assert_eq!(e.dispatch_error, None);
        assert!(e
            .message
            .starts_with("Failed to process receiver claim transaction: "));
        assert_eq!(
            last_status(Some(&TransactionStatus::Dropped)),
            "last status Dropped"
        );
        assert_eq!(last_status(None), "no status");
    }
}
