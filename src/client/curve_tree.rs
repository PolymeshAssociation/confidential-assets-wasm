use core::ops::{Deref, DerefMut};

use std::{collections::BTreeMap, sync::Arc};
use tokio::sync::RwLock;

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
    Api, ChainApi as _,
};

use super::from_chain;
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
    // Cache with internal mutability to allow updating
    cache: Arc<RwLock<BTreeMap<BlockNumber, BlockHash>>>,
}

impl BlockHashCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// Get block hash from cache.
    pub async fn get(&self, block_number: &BlockNumber) -> Option<BlockHash> {
        let cache = self.cache.read().await;
        cache.get(block_number).cloned()
    }

    /// Insert block hash into cache.
    pub async fn insert(&self, block_number: BlockNumber, block_hash: BlockHash) {
        let mut cache = self.cache.write().await;
        cache.insert(block_number, block_hash);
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

    /// The hash of block `block_number`, cached. A block the node has no hash for is `Chain`
    /// `No block hash found for block number {n}`: a read at a block number is always at that
    /// block, and never falls back to the best block.
    pub async fn get_block_hash(&self, block_number: BlockNumber) -> WasmResult<BlockHash> {
        if let Some(cached_hash) = self.block_hash_cache.get(&block_number).await {
            return Ok(cached_hash);
        }
        let block_hash = require_block_hash(
            block_number,
            self.api.client().get_block_hash(block_number).await?,
        )?;
        self.block_hash_cache.insert(block_number, block_hash).await;
        Ok(block_hash)
    }
}

/// The hash the node gave for block `block_number`, or `Chain`
/// `No block hash found for block number {n}` if it gave none (a block it doesn't have yet).
fn require_block_hash(block_number: BlockNumber, hash: Option<BlockHash>) -> WasmResult<BlockHash> {
    hash.ok_or_else(|| {
        WasmError::chain(format!(
            "No block hash found for block number {}",
            block_number
        ))
    })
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
        let block_hash = match block_number {
            Some(num) => Some(self.api.get_block_hash(num).await?),
            None => None,
        };

        if let Some(block_hash) = block_hash {
            let height = self
                .api
                .query_at(block_hash)
                .confidential_assets()
                .asset_curve_tree_height()
                .await?;
            Ok(height)
        } else {
            let height = self
                .api
                .query()
                .confidential_assets()
                .asset_curve_tree_height()
                .await?;
            Ok(height)
        }
    }

    async fn allocate_leaf_index(&mut self) -> LeafIndex {
        Default::default()
    }

    async fn get_leaf(
        &self,
        leaf_index: LeafIndex,
        block_number: Option<BlockNumber>,
    ) -> ReadResult<Option<AssetLeaf>> {
        let block_hash = match block_number {
            Some(num) => Some(self.api.get_block_hash(num).await?),
            None => None,
        };
        if let Some(block_hash) = block_hash {
            if let Some(leaf) = self
                .api
                .query_at(block_hash)
                .confidential_assets()
                .asset_leaves(leaf_index)
                .await?
            {
                return Ok(Some(from_chain(&leaf)?));
            }
        } else {
            if let Some(leaf) = self
                .api
                .query()
                .confidential_assets()
                .asset_leaves(leaf_index)
                .await?
            {
                return Ok(Some(from_chain(&leaf)?));
            }
        }
        Ok(None)
    }

    async fn leaf_count(&self) -> LeafIndex {
        0
    }

    async fn get_inner_node(
        &self,
        location: NodeLocation<ASSET_TREE_L>,
        block_number: Option<BlockNumber>,
    ) -> ReadResult<Option<AssetInnerNode>> {
        let block_hash = match block_number {
            Some(num) => Some(self.api.get_block_hash(num).await?),
            None => None,
        };
        let location = node_location_to_chain(location);
        if let Some(block_hash) = block_hash {
            if let Some(node) = self
                .api
                .query_at(block_hash)
                .confidential_assets()
                .asset_inner_nodes(location)
                .await?
            {
                return Ok(Some(from_chain(&node)?));
            }
        } else {
            if let Some(node) = self
                .api
                .query()
                .confidential_assets()
                .asset_inner_nodes(location)
                .await?
            {
                return Ok(Some(from_chain(&node)?));
            }
        }
        Ok(None)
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
        let block_hash = match block_number {
            Some(num) => Some(self.api.get_block_hash(num).await?),
            None => None,
        };

        if let Some(block_hash) = block_hash {
            let height = self
                .api
                .query_at(block_hash)
                .confidential_assets()
                .account_curve_tree_height()
                .await?;
            Ok(height)
        } else {
            let height = self
                .api
                .query()
                .confidential_assets()
                .account_curve_tree_height()
                .await?;
            Ok(height)
        }
    }

    async fn allocate_leaf_index(&mut self) -> LeafIndex {
        Default::default()
    }

    async fn get_leaf(
        &self,
        leaf_index: LeafIndex,
        block_number: Option<BlockNumber>,
    ) -> ReadResult<Option<AccountLeaf>> {
        let block_hash = match block_number {
            Some(num) => Some(self.api.get_block_hash(num).await?),
            None => None,
        };
        if let Some(block_hash) = block_hash {
            if let Some(leaf) = self
                .api
                .query_at(block_hash)
                .confidential_assets()
                .account_leaves(leaf_index)
                .await?
            {
                return Ok(Some(from_chain(&leaf)?));
            }
        } else {
            if let Some(leaf) = self
                .api
                .query()
                .confidential_assets()
                .account_leaves(leaf_index)
                .await?
            {
                return Ok(Some(from_chain(&leaf)?));
            }
        }
        Ok(None)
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
        let block_hash = match block_number {
            Some(num) => Some(self.api.get_block_hash(num).await?),
            None => None,
        };
        let location = node_location_to_chain(location);
        if let Some(block_hash) = block_hash {
            if let Some(node) = self
                .api
                .query_at(block_hash)
                .confidential_assets()
                .account_inner_nodes(location)
                .await?
            {
                return Ok(Some(from_chain(&node)?));
            }
        } else {
            if let Some(node) = self
                .api
                .query()
                .confidential_assets()
                .account_inner_nodes(location)
                .await?
            {
                return Ok(Some(from_chain(&node)?));
            }
        }
        Ok(None)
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
        let block_hash = match block_number {
            Some(num) => Some(self.api.get_block_hash(num).await?),
            None => None,
        };

        let query = if let Some(block_hash) = block_hash {
            self.api.query_at(block_hash).confidential_assets()
        } else {
            self.api.query().confidential_assets()
        };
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
        let block_hash = match block_number {
            Some(num) => Some(self.api.get_block_hash(num).await?),
            None => None,
        };

        if let Some(block_hash) = block_hash {
            let height = self
                .api
                .query_at(block_hash)
                .confidential_assets()
                .fee_account_curve_tree_height()
                .await?;
            Ok(height)
        } else {
            let height = self
                .api
                .query()
                .confidential_assets()
                .fee_account_curve_tree_height()
                .await?;
            Ok(height)
        }
    }

    async fn allocate_leaf_index(&mut self) -> LeafIndex {
        Default::default()
    }

    async fn get_leaf(
        &self,
        leaf_index: LeafIndex,
        block_number: Option<BlockNumber>,
    ) -> ReadResult<Option<FeeAccountLeaf>> {
        let block_hash = match block_number {
            Some(num) => Some(self.api.get_block_hash(num).await?),
            None => None,
        };
        if let Some(block_hash) = block_hash {
            if let Some(leaf) = self
                .api
                .query_at(block_hash)
                .confidential_assets()
                .fee_account_leaves(leaf_index)
                .await?
            {
                return Ok(Some(from_chain(&leaf)?));
            }
        } else {
            if let Some(leaf) = self
                .api
                .query()
                .confidential_assets()
                .fee_account_leaves(leaf_index)
                .await?
            {
                return Ok(Some(from_chain(&leaf)?));
            }
        }
        Ok(None)
    }

    async fn leaf_count(&self) -> LeafIndex {
        0
    }

    async fn get_inner_node(
        &self,
        location: NodeLocation<FEE_ACCOUNT_TREE_L>,
        block_number: Option<BlockNumber>,
    ) -> ReadResult<Option<FeeAccountInnerNode>> {
        let block_hash = match block_number {
            Some(num) => Some(self.api.get_block_hash(num).await?),
            None => None,
        };
        let location = node_location_to_chain(location);
        if let Some(block_hash) = block_hash {
            if let Some(node) = self
                .api
                .query_at(block_hash)
                .confidential_assets()
                .fee_account_inner_nodes(location)
                .await?
            {
                return Ok(Some(from_chain(&node)?));
            }
        } else {
            if let Some(node) = self
                .api
                .query()
                .confidential_assets()
                .fee_account_inner_nodes(location)
                .await?
            {
                return Ok(Some(from_chain(&node)?));
            }
        }
        Ok(None)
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

    /// A block number the node has no block for is an error, never the best block: the tree
    /// reads at a block number (every read `getLeafPathAndRoot` makes) all read that block.
    #[test]
    fn a_missing_block_hash_is_chain_not_the_best_block() {
        let e = require_block_hash(99, None).unwrap_err();
        assert_eq!(e.code, ErrorCode::Chain);
        assert_eq!(e.message, "No block hash found for block number 99");
        let hash = BlockHash::default();
        assert_eq!(require_block_hash(99, Some(hash)), Ok(hash));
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
