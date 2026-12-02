use core::ops::{Deref, DerefMut};

use std::{
    collections::BTreeMap,
    sync::{Arc, RwLock},
};

use polymesh_dart::{
    curve_tree::{
        AccountTreeConfig, AssetTreeConfig, AsyncCurveTreeBackend, AsyncCurveTreeWithBackend,
        CompressedCurveTreeRoot, CompressedInner, CompressedLeafValue, CurveTreeConfig,
        CurveTreeParameters, DefaultCurveTreeUpdater, FeeAccountTreeConfig, NodeLocation,
        NodePosition,
    },
    BlockNumber, LeafIndex, NodeLevel, ACCOUNT_TREE_L, ACCOUNT_TREE_M, ASSET_TREE_L, ASSET_TREE_M,
    FEE_ACCOUNT_TREE_L, FEE_ACCOUNT_TREE_M,
};

use crate::polymesh_api::{
    client::BlockHash,
    types::polymesh_dart::curve_tree::common::{
        NodeLocation as ChainNodeLocation, NodePosition as ChainNodePosition,
    },
    Api, ChainApi, QueryApi,
};

use super::{block_hash_at, from_chain};
use crate::{WasmError, WasmResult};

pub type AssetLeaf = CompressedLeafValue<AssetTreeConfig>;
pub type AssetInnerNode = CompressedInner<ASSET_TREE_M, AssetTreeConfig>;
pub type AssetTreeRoot = CompressedCurveTreeRoot<ASSET_TREE_L, ASSET_TREE_M, AssetTreeConfig>;

pub type AccountLeaf = CompressedLeafValue<AccountTreeConfig>;
pub type AccountInnerNode = CompressedInner<ACCOUNT_TREE_M, AccountTreeConfig>;
pub type AccountTreeRoot =
    CompressedCurveTreeRoot<ACCOUNT_TREE_L, ACCOUNT_TREE_M, AccountTreeConfig>;

pub type FeeAccountLeaf = CompressedLeafValue<FeeAccountTreeConfig>;
pub type FeeAccountInnerNode = CompressedInner<FEE_ACCOUNT_TREE_M, FeeAccountTreeConfig>;
pub type FeeAccountTreeRoot =
    CompressedCurveTreeRoot<FEE_ACCOUNT_TREE_L, FEE_ACCOUNT_TREE_M, FeeAccountTreeConfig>;

/// Convert off-chain `NodeLocation` to on-chain `NodeLocation`.
pub fn node_location_to_chain<const L: usize>(location: NodeLocation<L>) -> ChainNodeLocation {
    match location {
        NodeLocation::Leaf(leaf_index) => ChainNodeLocation::Leaf(leaf_index),
        NodeLocation::Odd(NodePosition { level, index }) => {
            ChainNodeLocation::Odd(ChainNodePosition { level, index })
        }
        NodeLocation::Even(NodePosition { level, index }) => {
            ChainNodeLocation::Even(ChainNodePosition { level, index })
        }
    }
}

/// Block hash cache.
#[derive(Clone, Debug, Default)]
pub struct BlockHashCache {
    /// Hashes of finalized blocks, kept for good: at most [`FINALIZED_CACHE_LEN`], the highest
    /// block numbers.
    cache: Arc<RwLock<BTreeMap<BlockNumber, BlockHash>>>,
    /// Hashes of blocks above [`Self::finalized`] when read, with the time they were read (ms).
    provisional: Arc<RwLock<BTreeMap<BlockNumber, (BlockHash, u64)>>>,
    /// The highest block number known to be finalized. Only hashes at or below it are cached:
    /// above it, a reorg can still replace the block a number maps to.
    finalized: Arc<std::sync::atomic::AtomicU32>,
}

impl BlockHashCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// The cached hash of block `block_number` at time `now` (ms): a finalized block's for good,
    /// another's while it is younger than [`PROVISIONAL_TTL_MS`] and its block is still above the
    /// finalized head.
    pub fn get(&self, block_number: &BlockNumber, now: u64) -> Option<BlockHash> {
        let cache = self.cache.read().unwrap_or_else(|e| e.into_inner());
        if let Some(hash) = cache.get(block_number) {
            return Some(*hash);
        }
        let provisional = self.provisional.read().unwrap_or_else(|e| e.into_inner());
        provisional
            .get(block_number)
            .filter(|(_, read)| {
                *block_number > self.finalized() && now.saturating_sub(*read) < PROVISIONAL_TTL_MS
            })
            .map(|(hash, _)| *hash)
    }

    /// Caches `block_hash`, read at time `now` (ms), for `block_number`. `finalized` is the
    /// finalized head known when the hash was read, that is [`Self::finalized`] read before the
    /// hash: the hash is kept for good only if the block was already finalized then, and
    /// provisionally otherwise, even if the finalized head has passed it since. A hash read above
    /// the finalized head can be of a block a reorg has orphaned.
    pub fn insert(
        &self,
        block_number: BlockNumber,
        block_hash: BlockHash,
        finalized: BlockNumber,
        now: u64,
    ) {
        if block_number <= finalized {
            let mut cache = self.cache.write().unwrap_or_else(|e| e.into_inner());
            cache.insert(block_number, block_hash);
            // Drop the lowest block numbers: the oldest roots are the least likely to be read.
            while cache.len() > FINALIZED_CACHE_LEN {
                cache.pop_first();
            }
        } else {
            // Entries are served only while their block is above the current finalized head.
            let finalized = self.finalized();
            let mut provisional = self.provisional.write().unwrap_or_else(|e| e.into_inner());
            // Keep only entries that can still be served.
            provisional.retain(|n, (_, read)| {
                *n > finalized && now.saturating_sub(*read) < PROVISIONAL_TTL_MS
            });
            provisional.insert(block_number, (block_hash, now));
        }
    }

    /// The highest block number known to be finalized (0 before any is known).
    pub fn finalized(&self) -> BlockNumber {
        self.finalized.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Records that block `block_number` is finalized. The number only moves forward.
    pub fn set_finalized(&self, block_number: BlockNumber) {
        self.finalized
            .fetch_max(block_number, std::sync::atomic::Ordering::Relaxed);
    }
}

/// Polymesh Api with block hash caching.
#[derive(Clone)]
pub struct CachedApi {
    pub(crate) api: Api,
    pub(crate) block_hash_cache: BlockHashCache,
}

impl Deref for CachedApi {
    type Target = Api;

    fn deref(&self) -> &Self::Target {
        &self.api
    }
}

impl CachedApi {
    pub fn new(api: &Api) -> Self {
        Self {
            api: api.clone(),
            block_hash_cache: BlockHashCache::new(),
        }
    }

    /// The hash of block `block_number`, as [`block_hash_at`] gives it, cached as
    /// [`BlockHashCache`] keeps it. For a block above the last finalized head known, the finalized
    /// head is read first, then the hash, so that a hash cached for good is the finalized block's.
    async fn get_block_hash(&self, block_number: BlockNumber) -> WasmResult<BlockHash> {
        let now = now_ms();
        if let Some(cached_hash) = self.block_hash_cache.get(&block_number, now) {
            return Ok(cached_hash);
        }
        if block_number > self.block_hash_cache.finalized() {
            self.block_hash_cache
                .set_finalized(finalized_block_number(&self.api).await?);
        }
        // The finalized head as it stood before the read: another call can move it during the
        // read, but that doesn't make this hash the finalized block's.
        let finalized = self.block_hash_cache.finalized();
        let block_hash = block_hash_at(&self.api, block_number).await?;
        self.block_hash_cache
            .insert(block_number, block_hash, finalized, now);
        Ok(block_hash)
    }

    /// The storage queries at block `block_number`, or at the best block without one, as the
    /// client's `query_at_block` picks them, with the block hash cached.
    pub async fn query_at_block(
        &self,
        block_number: Option<BlockNumber>,
    ) -> WasmResult<QueryApi<'_>> {
        Ok(match block_number {
            Some(block_number) => self.api.query_at(self.get_block_hash(block_number).await?),
            None => self.api.query(),
        })
    }
}

/// How long a hash read above the finalized head is reused (ms): about one block. A reorg can
/// orphan the block it named, so it is read again after this.
pub const PROVISIONAL_TTL_MS: u64 = 6_000;

/// How many finalized blocks' hashes [`BlockHashCache`] keeps, so that a long-lived client doesn't
/// grow without bound: about 100 minutes of 6-second blocks, the highest block numbers read.
pub const FINALIZED_CACHE_LEN: usize = 1024;

/// The time, in milliseconds since the Unix epoch.
fn now_ms() -> u64 {
    #[cfg(target_arch = "wasm32")]
    {
        js_sys::Date::now() as u64
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64)
    }
}

/// The number of the node's finalized head: `Chain` if the node doesn't give it.
async fn finalized_block_number(api: &Api) -> WasmResult<BlockNumber> {
    let client = api.client();
    let hash = client
        .get_finalized_block()
        .await
        .map_err(|e| WasmError::chain(format!("Failed to get the finalized block: {}", e)))?;
    let header = client
        .get_block_header(Some(hash))
        .await
        .map_err(|e| WasmError::chain(format!("Failed to get the finalized block: {}", e)))?
        .ok_or_else(|| WasmError::chain("No header for the finalized block"))?;
    Ok(header.number)
}

/// The error of a curve-tree read from the chain, the error type of the three backends.
///
/// The walk runs in DART, which converts its own errors into this type. No proof is involved in
/// a read: a DART error means the chain's tree lacks a root, node or leaf the walk needs, so it
/// is `Chain`, as a failed query is. Any other error keeps its code, such as the `DecodeFailed`
/// of a chain value that doesn't convert.
#[derive(Debug)]
pub struct TreeReadError(WasmError);

type ReadResult<T> = Result<T, TreeReadError>;

impl From<polymesh_dart::Error> for TreeReadError {
    fn from(e: polymesh_dart::Error) -> Self {
        Self(WasmError::chain(e.to_string()))
    }
}

impl From<polymesh_api_client::Error> for TreeReadError {
    fn from(e: polymesh_api_client::Error) -> Self {
        Self(e.into())
    }
}

impl From<WasmError> for TreeReadError {
    fn from(e: WasmError) -> Self {
        Self(e)
    }
}

impl From<TreeReadError> for WasmError {
    fn from(e: TreeReadError) -> Self {
        e.0
    }
}

/// The block of a tree's last root update, from the block number its `...CurveTreeLastUpdate`
/// storage value holds. A tree with no root yet (nothing inserted) has the default, block 0, and
/// a read there would read the genesis state: that is `None`.
fn root_block(last_update: BlockNumber) -> Option<BlockNumber> {
    (last_update != 0).then_some(last_update)
}

/// `Chain` `The {tree} curve tree has no root yet`, for a read at the last root update of a tree
/// that has none.
fn no_root_yet(tree: &str) -> TreeReadError {
    WasmError::chain(format!("The {} curve tree has no root yet", tree)).into()
}

/// Asset Curve Tree Storage backend.
#[derive(Clone)]
pub struct AssetCurveTreeChainStorage {
    pub(crate) api: CachedApi,
}

impl AssetCurveTreeChainStorage {
    fn new(api: &Api) -> Self {
        Self {
            api: CachedApi::new(api),
        }
    }

    /// The block of the tree's last root update, as the best block records it; `None` if the
    /// tree has no root yet.
    pub(crate) async fn last_root_block(&self) -> ReadResult<Option<BlockNumber>> {
        let last_update = self
            .api
            .query()
            .confidential_assets()
            .asset_curve_tree_last_update()
            .await?;
        Ok(root_block(last_update.block_number))
    }
}

impl AsyncCurveTreeBackend<ASSET_TREE_L, ASSET_TREE_M, AssetTreeConfig>
    for AssetCurveTreeChainStorage
{
    type Error = TreeReadError;
    type Updater = DefaultCurveTreeUpdater<ASSET_TREE_L, ASSET_TREE_M, AssetTreeConfig>;

    async fn new(_height: NodeLevel) -> ReadResult<Self> {
        Err(WasmError::internal("AssetCurveTreeChainStorage does not support new()").into())
    }

    fn parameters(&self) -> &CurveTreeParameters<AssetTreeConfig> {
        AssetTreeConfig::parameters()
    }

    async fn get_block_number(&self) -> ReadResult<BlockNumber> {
        self.last_root_block()
            .await?
            .ok_or_else(|| no_root_yet("asset"))
    }

    async fn fetch_root(&self, block_number: Option<BlockNumber>) -> ReadResult<AssetTreeRoot> {
        let root = if let Some(block_number) = block_number {
            self.api
                .query()
                .confidential_assets()
                .asset_curve_tree_roots(block_number)
                .await?
        } else {
            self.api
                .query()
                .confidential_assets()
                .asset_curve_tree_current_root()
                .await?
        };
        // The storage value is a `TimestampedTreeRoot`: the root, then its timestamp.
        if let Some(root) = root {
            Ok(from_chain(&root.root)?)
        } else {
            Err(WasmError::chain(format!(
                "Root not found for block number {:?}",
                block_number
            ))
            .into())
        }
    }

    async fn height(&self, block_number: Option<BlockNumber>) -> ReadResult<NodeLevel> {
        Ok(self
            .api
            .query_at_block(block_number)
            .await?
            .confidential_assets()
            .asset_curve_tree_height()
            .await?)
    }

    async fn allocate_leaf_index(&mut self) -> LeafIndex {
        Default::default()
    }

    async fn get_leaf(
        &self,
        leaf_index: LeafIndex,
        block_number: Option<BlockNumber>,
    ) -> ReadResult<Option<AssetLeaf>> {
        let query = self.api.query_at_block(block_number).await?;
        Ok(query
            .confidential_assets()
            .asset_leaves(leaf_index)
            .await?
            .as_ref()
            .map(from_chain)
            .transpose()?)
    }

    async fn leaf_count(&self) -> LeafIndex {
        0
    }

    async fn get_inner_node(
        &self,
        location: NodeLocation<ASSET_TREE_L>,
        block_number: Option<BlockNumber>,
    ) -> ReadResult<Option<AssetInnerNode>> {
        let location = node_location_to_chain(location);
        let query = self.api.query_at_block(block_number).await?;
        Ok(query
            .confidential_assets()
            .asset_inner_nodes(location)
            .await?
            .as_ref()
            .map(from_chain)
            .transpose()?)
    }
}

pub type AssetCurveTreeType = AsyncCurveTreeWithBackend<
    ASSET_TREE_L,
    ASSET_TREE_M,
    AssetTreeConfig,
    AssetCurveTreeChainStorage,
    TreeReadError,
>;

#[derive(Clone)]
pub struct AssetCurveTree(AssetCurveTreeType);

impl Deref for AssetCurveTree {
    type Target = AssetCurveTreeType;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for AssetCurveTree {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl AssetCurveTree {
    pub async fn new(api: &Api) -> WasmResult<Self> {
        let backend = AssetCurveTreeChainStorage::new(api);
        Ok(Self(
            AsyncCurveTreeWithBackend::new_with_backend(backend).await?,
        ))
    }
}

/// Account Curve Tree Storage backend.
#[derive(Clone)]
pub struct AccountCurveTreeChainStorage {
    pub(crate) api: CachedApi,
}

impl AccountCurveTreeChainStorage {
    fn new(api: &Api) -> Self {
        Self {
            api: CachedApi::new(api),
        }
    }

    /// The block of the tree's last root update, as the best block records it; `None` if the
    /// tree has no root yet.
    pub(crate) async fn last_root_block(&self) -> ReadResult<Option<BlockNumber>> {
        let last_update = self
            .api
            .query()
            .confidential_assets()
            .account_curve_tree_last_update()
            .await?;
        Ok(root_block(last_update.block_number))
    }
}

impl AsyncCurveTreeBackend<ACCOUNT_TREE_L, ACCOUNT_TREE_M, AccountTreeConfig>
    for AccountCurveTreeChainStorage
{
    type Error = TreeReadError;
    type Updater = DefaultCurveTreeUpdater<ACCOUNT_TREE_L, ACCOUNT_TREE_M, AccountTreeConfig>;

    async fn new(_height: NodeLevel) -> ReadResult<Self> {
        Err(WasmError::internal("AccountCurveTreeChainStorage does not support new()").into())
    }

    fn parameters(&self) -> &CurveTreeParameters<AccountTreeConfig> {
        AccountTreeConfig::parameters()
    }

    async fn get_block_number(&self) -> ReadResult<BlockNumber> {
        self.last_root_block()
            .await?
            .ok_or_else(|| no_root_yet("account"))
    }

    async fn fetch_root(&self, block_number: Option<BlockNumber>) -> ReadResult<AccountTreeRoot> {
        let root = if let Some(block_number) = block_number {
            self.api
                .query()
                .confidential_assets()
                .account_curve_tree_roots(block_number)
                .await?
        } else {
            self.api
                .query()
                .confidential_assets()
                .account_curve_tree_current_root()
                .await?
        };
        // The storage value is a `TimestampedTreeRoot`: the root, then its timestamp.
        if let Some(root) = root {
            Ok(from_chain(&root.root)?)
        } else {
            Err(WasmError::chain(format!(
                "Root not found for block number {:?}",
                block_number
            ))
            .into())
        }
    }

    async fn height(&self, block_number: Option<BlockNumber>) -> ReadResult<NodeLevel> {
        Ok(self
            .api
            .query_at_block(block_number)
            .await?
            .confidential_assets()
            .account_curve_tree_height()
            .await?)
    }

    async fn allocate_leaf_index(&mut self) -> LeafIndex {
        Default::default()
    }

    async fn get_leaf(
        &self,
        leaf_index: LeafIndex,
        block_number: Option<BlockNumber>,
    ) -> ReadResult<Option<AccountLeaf>> {
        let query = self.api.query_at_block(block_number).await?;
        Ok(query
            .confidential_assets()
            .account_leaves(leaf_index)
            .await?
            .as_ref()
            .map(from_chain)
            .transpose()?)
    }

    async fn leaf_count(&self) -> LeafIndex {
        0
    }

    async fn get_inner_node(
        &self,
        location: NodeLocation<ACCOUNT_TREE_L>,
        block_number: Option<BlockNumber>,
    ) -> ReadResult<Option<AccountInnerNode>> {
        log::debug!(
            "Getting account inner node at location: {:?} for block number: {:?}",
            location,
            block_number
        );
        let location = node_location_to_chain(location);
        let query = self.api.query_at_block(block_number).await?;
        Ok(query
            .confidential_assets()
            .account_inner_nodes(location)
            .await?
            .as_ref()
            .map(from_chain)
            .transpose()?)
    }

    async fn get_inner_node_children(
        &self,
        parent: NodeLocation<ACCOUNT_TREE_L>,
        block_number: Option<BlockNumber>,
    ) -> ReadResult<Vec<Option<CompressedInner<ACCOUNT_TREE_M, AccountTreeConfig>>>> {
        log::debug!(
            "Getting account inner node children at parent location: {:?} for block number: {:?}",
            parent,
            block_number
        );
        let query = self.api.query_at_block(block_number).await?;
        let query = query.confidential_assets();
        let mut children = Vec::with_capacity(ACCOUNT_TREE_L);
        for idx in 0..ACCOUNT_TREE_L {
            let location = node_location_to_chain(parent.child(idx as _)?);
            let node = if let Some(node) = query.account_inner_nodes(location).await? {
                Some(from_chain(&node)?)
            } else {
                None
            };
            children.push(node);
        }

        Ok(children)
    }
}

pub type AccountCurveTreeType = AsyncCurveTreeWithBackend<
    ACCOUNT_TREE_L,
    ACCOUNT_TREE_M,
    AccountTreeConfig,
    AccountCurveTreeChainStorage,
    TreeReadError,
>;

#[derive(Clone)]
pub struct AccountCurveTree(AccountCurveTreeType);

impl Deref for AccountCurveTree {
    type Target = AccountCurveTreeType;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for AccountCurveTree {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl AccountCurveTree {
    pub async fn new(api: &Api) -> WasmResult<Self> {
        let backend = AccountCurveTreeChainStorage::new(api);
        Ok(Self(
            AsyncCurveTreeWithBackend::new_with_backend(backend).await?,
        ))
    }
}

/// Fee Account Curve Tree Storage backend.
#[derive(Clone)]
pub struct FeeAccountCurveTreeChainStorage {
    pub(crate) api: CachedApi,
}

impl FeeAccountCurveTreeChainStorage {
    fn new(api: &Api) -> Self {
        Self {
            api: CachedApi::new(api),
        }
    }

    /// The block of the tree's last root update, as the best block records it; `None` if the
    /// tree has no root yet.
    pub(crate) async fn last_root_block(&self) -> ReadResult<Option<BlockNumber>> {
        let last_update = self
            .api
            .query()
            .confidential_assets()
            .fee_account_curve_tree_last_update()
            .await?;
        Ok(root_block(last_update.block_number))
    }
}

impl AsyncCurveTreeBackend<FEE_ACCOUNT_TREE_L, FEE_ACCOUNT_TREE_M, FeeAccountTreeConfig>
    for FeeAccountCurveTreeChainStorage
{
    type Error = TreeReadError;
    type Updater =
        DefaultCurveTreeUpdater<FEE_ACCOUNT_TREE_L, FEE_ACCOUNT_TREE_M, FeeAccountTreeConfig>;

    async fn new(_height: NodeLevel) -> ReadResult<Self> {
        Err(WasmError::internal("FeeAccountCurveTreeChainStorage does not support new()").into())
    }

    fn parameters(&self) -> &CurveTreeParameters<FeeAccountTreeConfig> {
        FeeAccountTreeConfig::parameters()
    }

    async fn get_block_number(&self) -> ReadResult<BlockNumber> {
        self.last_root_block()
            .await?
            .ok_or_else(|| no_root_yet("fee account"))
    }

    async fn fetch_root(
        &self,
        block_number: Option<BlockNumber>,
    ) -> ReadResult<FeeAccountTreeRoot> {
        let root = if let Some(block_number) = block_number {
            self.api
                .query()
                .confidential_assets()
                .fee_account_curve_tree_roots(block_number)
                .await?
        } else {
            self.api
                .query()
                .confidential_assets()
                .fee_account_curve_tree_current_root()
                .await?
        };
        // The storage value is a `TimestampedTreeRoot`: the root, then its timestamp.
        if let Some(root) = root {
            Ok(from_chain(&root.root)?)
        } else {
            Err(WasmError::chain(format!(
                "Root not found for block number {:?}",
                block_number
            ))
            .into())
        }
    }

    async fn height(&self, block_number: Option<BlockNumber>) -> ReadResult<NodeLevel> {
        Ok(self
            .api
            .query_at_block(block_number)
            .await?
            .confidential_assets()
            .fee_account_curve_tree_height()
            .await?)
    }

    async fn allocate_leaf_index(&mut self) -> LeafIndex {
        Default::default()
    }

    async fn get_leaf(
        &self,
        leaf_index: LeafIndex,
        block_number: Option<BlockNumber>,
    ) -> ReadResult<Option<FeeAccountLeaf>> {
        let query = self.api.query_at_block(block_number).await?;
        Ok(query
            .confidential_assets()
            .fee_account_leaves(leaf_index)
            .await?
            .as_ref()
            .map(from_chain)
            .transpose()?)
    }

    async fn leaf_count(&self) -> LeafIndex {
        0
    }

    async fn get_inner_node(
        &self,
        location: NodeLocation<FEE_ACCOUNT_TREE_L>,
        block_number: Option<BlockNumber>,
    ) -> ReadResult<Option<FeeAccountInnerNode>> {
        let location = node_location_to_chain(location);
        let query = self.api.query_at_block(block_number).await?;
        Ok(query
            .confidential_assets()
            .fee_account_inner_nodes(location)
            .await?
            .as_ref()
            .map(from_chain)
            .transpose()?)
    }
}

pub type FeeAccountCurveTreeType = AsyncCurveTreeWithBackend<
    FEE_ACCOUNT_TREE_L,
    FEE_ACCOUNT_TREE_M,
    FeeAccountTreeConfig,
    FeeAccountCurveTreeChainStorage,
    TreeReadError,
>;

#[derive(Clone)]
pub struct FeeAccountCurveTree(FeeAccountCurveTreeType);

impl Deref for FeeAccountCurveTree {
    type Target = FeeAccountCurveTreeType;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for FeeAccountCurveTree {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl FeeAccountCurveTree {
    pub async fn new(api: &Api) -> WasmResult<Self> {
        let backend = FeeAccountCurveTreeChainStorage::new(api);
        Ok(Self(
            AsyncCurveTreeWithBackend::new_with_backend(backend).await?,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::ErrorCode;

    /// A finalized block's hash is kept for good. One above the finalized head is kept only
    /// provisionally, for [`PROVISIONAL_TTL_MS`], so that the reads of one path share it; it is
    /// dropped once it expires or once the finalized head reaches its block, and read again, since
    /// a reorg can orphan the block it named.
    #[test]
    fn block_hash_cache_keeps_finalized_hashes_and_expires_provisional_ones() {
        let cache = BlockHashCache::new();
        let hash = |n: u8| BlockHash::from([n; 32]);
        cache.set_finalized(10);
        cache.insert(10, hash(10), 10, 0);
        cache.insert(11, hash(11), 10, 0);
        assert_eq!(
            cache.get(&10, u64::MAX),
            Some(hash(10)),
            "final: kept for good"
        );
        assert_eq!(
            cache.get(&11, PROVISIONAL_TTL_MS - 1),
            Some(hash(11)),
            "provisional"
        );
        assert_eq!(cache.get(&11, PROVISIONAL_TTL_MS), None, "expired");
        cache.insert(12, hash(12), 10, 0);
        // The finalized head passes block 12: its provisional hash is read again, not trusted.
        cache.set_finalized(12);
        assert_eq!(cache.get(&12, 1), None);
        cache.insert(12, hash(12), 12, 1);
        assert_eq!(
            cache.get(&12, u64::MAX),
            Some(hash(12)),
            "final once read at or below it"
        );
        // The finalized number only moves forward.
        cache.set_finalized(5);
        assert_eq!(cache.finalized(), 12);
    }

    /// A hash read while its block was above the finalized head stays provisional even if the
    /// finalized head passes the block during the read: it may be of an orphaned block. It isn't
    /// served once the head has passed, so the next call reads it again.
    #[test]
    fn block_hash_cache_keeps_a_hash_read_before_finalization_provisional() {
        let cache = BlockHashCache::new();
        let orphaned = BlockHash::from([1; 32]);
        cache.set_finalized(10);
        let finalized_at_read = cache.finalized();
        // Another call moves the finalized head past block 11 while its hash is read.
        cache.set_finalized(11);
        cache.insert(11, orphaned, finalized_at_read, 0);
        assert_eq!(cache.get(&11, 1), None);
    }

    /// The finalized hashes are capped at [`FINALIZED_CACHE_LEN`], dropping the lowest block
    /// numbers first.
    #[test]
    fn block_hash_cache_caps_the_finalized_hashes() {
        let cache = BlockHashCache::new();
        let hash = |n: BlockNumber| BlockHash::from([(n % 256) as u8; 32]);
        let last = FINALIZED_CACHE_LEN as BlockNumber + 1;
        cache.set_finalized(last);
        for n in 0..=last {
            cache.insert(n, hash(n), last, 0);
        }
        assert_eq!(cache.get(&0, 0), None, "lowest dropped");
        assert_eq!(cache.get(&1, 0), None, "lowest dropped");
        assert_eq!(cache.get(&2, 0), Some(hash(2)));
        assert_eq!(cache.get(&last, 0), Some(hash(last)));
    }

    /// A tree with no root (last update at block 0) has no root block, and a read at its last
    /// root update is `Chain`, never a read of the genesis state.
    #[test]
    fn an_empty_tree_has_no_root_block() {
        assert_eq!(root_block(0), None);
        assert_eq!(root_block(3085), Some(3085));
        assert_eq!(
            WasmError::from(no_root_yet("fee account")),
            WasmError::chain("The fee account curve tree has no root yet")
        );
    }

    /// A DART error in the walk means the chain's tree lacks what the walk needs: `Chain`. A
    /// chain value that doesn't convert keeps `DecodeFailed`.
    #[test]
    fn tree_read_errors_make_dart_errors_chain() {
        let e = WasmError::from(TreeReadError::from(polymesh_dart::Error::LeafNotFound));
        assert_eq!(
            e,
            WasmError::chain(polymesh_dart::Error::LeafNotFound.to_string())
        );
        let e = WasmError::from(TreeReadError::from(
            from_chain::<u64, u32>(&1u64).unwrap_err(),
        ));
        assert_eq!(e.code, ErrorCode::DecodeFailed);
    }
}
