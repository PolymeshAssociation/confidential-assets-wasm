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
}

impl AsyncCurveTreeBackend<ASSET_TREE_L, ASSET_TREE_M, AssetTreeConfig>
    for AssetCurveTreeChainStorage
{
    type Error = WasmError;
    type Updater = DefaultCurveTreeUpdater<ASSET_TREE_L, ASSET_TREE_M, AssetTreeConfig>;

    async fn new(_height: NodeLevel) -> WasmResult<Self> {
        Err(WasmError::internal(
            "AssetCurveTreeChainStorage does not support new()",
        ))
    }

    fn parameters(&self) -> &CurveTreeParameters<AssetTreeConfig> {
        AssetTreeConfig::parameters()
    }

    async fn get_block_number(&self) -> WasmResult<BlockNumber> {
        let last_update = self
            .api
            .query()
            .confidential_assets()
            .asset_curve_tree_last_update()
            .await?;
        Ok(last_update.block_number)
    }

    async fn fetch_root(&self, block_number: Option<BlockNumber>) -> WasmResult<AssetTreeRoot> {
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
            from_chain(&root.root)
        } else {
            Err(WasmError::chain(format!(
                "Root not found for block number {:?}",
                block_number
            )))
        }
    }

    async fn height(&self, block_number: Option<BlockNumber>) -> WasmResult<NodeLevel> {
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
    ) -> WasmResult<Option<AssetLeaf>> {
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
    ) -> WasmResult<Option<AssetInnerNode>> {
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
    WasmError,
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
}

impl AsyncCurveTreeBackend<ACCOUNT_TREE_L, ACCOUNT_TREE_M, AccountTreeConfig>
    for AccountCurveTreeChainStorage
{
    type Error = WasmError;
    type Updater = DefaultCurveTreeUpdater<ACCOUNT_TREE_L, ACCOUNT_TREE_M, AccountTreeConfig>;

    async fn new(_height: NodeLevel) -> WasmResult<Self> {
        Err(WasmError::internal(
            "AccountCurveTreeChainStorage does not support new()",
        ))
    }

    fn parameters(&self) -> &CurveTreeParameters<AccountTreeConfig> {
        AccountTreeConfig::parameters()
    }

    async fn get_block_number(&self) -> WasmResult<BlockNumber> {
        let last_update = self
            .api
            .query()
            .confidential_assets()
            .account_curve_tree_last_update()
            .await?;
        Ok(last_update.block_number)
    }

    async fn fetch_root(&self, block_number: Option<BlockNumber>) -> WasmResult<AccountTreeRoot> {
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
            from_chain(&root.root)
        } else {
            Err(WasmError::chain(format!(
                "Root not found for block number {:?}",
                block_number
            )))
        }
    }

    async fn height(&self, block_number: Option<BlockNumber>) -> WasmResult<NodeLevel> {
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
    ) -> WasmResult<Option<AccountLeaf>> {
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
    ) -> WasmResult<Option<AccountInnerNode>> {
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
    ) -> WasmResult<Vec<Option<CompressedInner<ACCOUNT_TREE_M, AccountTreeConfig>>>> {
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
    WasmError,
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
}

impl AsyncCurveTreeBackend<FEE_ACCOUNT_TREE_L, FEE_ACCOUNT_TREE_M, FeeAccountTreeConfig>
    for FeeAccountCurveTreeChainStorage
{
    type Error = WasmError;
    type Updater =
        DefaultCurveTreeUpdater<FEE_ACCOUNT_TREE_L, FEE_ACCOUNT_TREE_M, FeeAccountTreeConfig>;

    async fn new(_height: NodeLevel) -> WasmResult<Self> {
        Err(WasmError::internal(
            "FeeAccountCurveTreeChainStorage does not support new()",
        ))
    }

    fn parameters(&self) -> &CurveTreeParameters<FeeAccountTreeConfig> {
        FeeAccountTreeConfig::parameters()
    }

    async fn get_block_number(&self) -> WasmResult<BlockNumber> {
        let last_update = self
            .api
            .query()
            .confidential_assets()
            .fee_account_curve_tree_last_update()
            .await?;
        Ok(last_update.block_number)
    }

    async fn fetch_root(
        &self,
        block_number: Option<BlockNumber>,
    ) -> WasmResult<FeeAccountTreeRoot> {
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
            from_chain(&root.root)
        } else {
            Err(WasmError::chain(format!(
                "Root not found for block number {:?}",
                block_number
            )))
        }
    }

    async fn height(&self, block_number: Option<BlockNumber>) -> WasmResult<NodeLevel> {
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
    ) -> WasmResult<Option<FeeAccountLeaf>> {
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
    ) -> WasmResult<Option<FeeAccountInnerNode>> {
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
    WasmError,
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
}
