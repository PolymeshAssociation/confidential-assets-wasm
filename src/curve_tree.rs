use crate::convert::{parse_bytes, parse_u32, parse_u64, parse_u8};
use crate::core::codec::{decode_exact, decode_exact_with};
use crate::{WasmError, WasmResult};
use std::collections::{BTreeMap, BTreeSet};

use codec::Encode;

use js_sys::Uint8Array;
use wasm_bindgen::prelude::*;

use polymesh_dart::{
    curve_tree::{
        AccountTreeConfig, AssetTreeConfig, CompressedCurveTreeRoot, CompressedInner,
        CompressedLeafValue, CurveTreeBackend, CurveTreeConfig, CurveTreeLookup, CurveTreePath,
        CurveTreeWithBackend, DefaultCurveTreeUpdater, FeeAccountTreeConfig, LeafPathAndRoot,
        NodeLocation, SelRerandProofParametersNew,
    },
    BlockNumber, ChildIndex, LeafIndex, NodeLevel, WrappedCanonical, ACCOUNT_TREE_L,
    ACCOUNT_TREE_M, ASSET_TREE_L, ASSET_TREE_M, FEE_ACCOUNT_TREE_L, FEE_ACCOUNT_TREE_M,
};

pub type NativeAssetLeaf = CompressedLeafValue<AssetTreeConfig>;
pub type NativeAssetLeafPath = WrappedCanonical<CurveTreePath<ASSET_TREE_L, AssetTreeConfig>>;
pub type NativeAssetLeafPathAndRoot = LeafPathAndRoot<ASSET_TREE_L, ASSET_TREE_M, AssetTreeConfig>;
pub type NativeAssetInnerNode = CompressedInner<ASSET_TREE_M, AssetTreeConfig>;
pub type NativeAssetNodeLocation = NodeLocation<ASSET_TREE_L>;
pub type NativeAssetTreeRoot = CompressedCurveTreeRoot<ASSET_TREE_L, ASSET_TREE_M, AssetTreeConfig>;

pub type NativeAccountLeaf = CompressedLeafValue<AccountTreeConfig>;
pub type NativeAccountLeafPath = WrappedCanonical<CurveTreePath<ACCOUNT_TREE_L, AccountTreeConfig>>;
pub type NativeAccountLeafPathAndRoot =
    LeafPathAndRoot<ACCOUNT_TREE_L, ACCOUNT_TREE_M, AccountTreeConfig>;
pub type NativeAccountInnerNode = CompressedInner<ACCOUNT_TREE_M, AccountTreeConfig>;
pub type NativeAccountNodeLocation = NodeLocation<ACCOUNT_TREE_L>;
pub type NativeAccountTreeRoot =
    CompressedCurveTreeRoot<ACCOUNT_TREE_L, ACCOUNT_TREE_M, AccountTreeConfig>;

pub type NativeFeeAccountLeaf = CompressedLeafValue<FeeAccountTreeConfig>;
pub type NativeFeeAccountLeafPath =
    WrappedCanonical<CurveTreePath<FEE_ACCOUNT_TREE_L, FeeAccountTreeConfig>>;
pub type NativeFeeAccountLeafPathAndRoot =
    LeafPathAndRoot<FEE_ACCOUNT_TREE_L, FEE_ACCOUNT_TREE_M, FeeAccountTreeConfig>;
pub type NativeFeeAccountInnerNode = CompressedInner<FEE_ACCOUNT_TREE_M, FeeAccountTreeConfig>;
pub type NativeFeeAccountNodeLocation = NodeLocation<FEE_ACCOUNT_TREE_L>;
pub type NativeFeeAccountTreeRoot =
    CompressedCurveTreeRoot<FEE_ACCOUNT_TREE_L, FEE_ACCOUNT_TREE_M, FeeAccountTreeConfig>;

/// Fee account leaf path and root.
///
/// Contains both the curve tree path from a fee account leaf to the root and the root value itself
/// at a specific block number. Used for generating zero-knowledge proofs about fee account states.
#[wasm_bindgen]
pub struct FeeAccountLeafPathAndRoot {
    pub(crate) path: NativeFeeAccountLeafPathAndRoot,
}

wasm_codec!(FeeAccountLeafPathAndRoot, path: NativeFeeAccountLeafPathAndRoot, "fee account leaf path and root");

#[wasm_bindgen]
impl FeeAccountLeafPathAndRoot {
    /// The block of the fee account tree root this path ends at, read from the path (no request to
    /// the node). A proof built from it is against this block's root.
    ///
    /// # Example
    /// ```javascript
    /// const pathAndRoot = await feeAccountCurveTree.getLeafPathAndRoot(leafIndex);
    /// console.log(`Root at block ${pathAndRoot.rootBlock()}`);
    /// ```
    #[wasm_bindgen(js_name = rootBlock)]
    pub fn root_block(&self) -> u32 {
        self.path.block_number
    }
}

/// Account leaf path and root.
///
/// Contains both the curve tree path from an account leaf to the root and the root value itself
/// at a specific block number. Used for generating zero-knowledge proofs about account states
/// (e.g., proving balance sufficiency during settlement affirmations).
#[wasm_bindgen]
pub struct AccountLeafPathAndRoot {
    pub(crate) path: NativeAccountLeafPathAndRoot,
}

wasm_codec!(AccountLeafPathAndRoot, path: NativeAccountLeafPathAndRoot, "account leaf path and root");

#[wasm_bindgen]
impl AccountLeafPathAndRoot {
    /// The block of the account tree root this path ends at, read from the path (no request to the
    /// node). A proof built from it names the same block as its `rootBlock()`.
    ///
    /// # Example
    /// ```javascript
    /// const pathAndRoot = await accountCurveTree.getLeafPathAndRoot(leafIndex);
    /// console.log(`Root at block ${pathAndRoot.rootBlock()}`);
    /// ```
    #[wasm_bindgen(js_name = rootBlock)]
    pub fn root_block(&self) -> u32 {
        self.path.block_number
    }
}

/// Asset leaf path and root.
///
/// Contains both the curve tree path from an asset leaf to the root and the root value itself
/// at a specific block number. Assets are stored in their own curve tree separate from accounts.
/// This structure is used when building settlement proofs to prove asset states.
#[wasm_bindgen]
pub struct AssetLeafPathAndRoot {
    pub(crate) path: NativeAssetLeafPathAndRoot,
}

wasm_codec!(AssetLeafPathAndRoot, path: NativeAssetLeafPathAndRoot, "asset leaf path and root");

#[wasm_bindgen]
impl AssetLeafPathAndRoot {
    /// The asset tree root this path ends at: the commitment to every asset state in the tree at
    /// `rootBlock()`. A `SettlementBuilder` takes it.
    ///
    /// # Errors
    /// * `DecodeFailed` if the path's root doesn't decode (`Failed to get asset tree root: ...`).
    ///
    /// # Example
    /// ```javascript
    /// const assetCurveTree = await client.getAssetCurveTree();
    /// const pathAndRoot = await assetCurveTree.getLeafPathAndRoot(assetState.leafIndex());
    /// const root = pathAndRoot.root();
    /// ```
    pub fn root(&self) -> Result<AssetTreeRoot, JsValue> {
        let root = self.path.root().map_err(|e| {
            WasmError::decode_failed(format!("Failed to get asset tree root: {}", e))
        })?;
        Ok(AssetTreeRoot { root })
    }

    /// The block of the asset tree root this path ends at, read from the path (no request to the
    /// node). It is the block a `SettlementBuilder` built with this path's `root()` takes, and the
    /// block the settlement proof names (`SettlementProof.rootBlock()`).
    ///
    /// # Example
    /// ```javascript
    /// const pathAndRoot = await assetCurveTree.getLeafPathAndRoot(leafIndex);
    /// console.log(`Root at block ${pathAndRoot.rootBlock()}`);
    /// ```
    #[wasm_bindgen(js_name = rootBlock)]
    pub fn root_block(&self) -> u32 {
        self.path.block_number
    }

    /// The asset's curve tree path, without the root: what `SettlementBuilder.addAssetPath`
    /// takes. With `root()` and `rootBlock()` it builds a settlement from one
    /// `getLeafPathAndRoot` read, so the path, the root and the block all come from one block.
    ///
    /// # Example
    /// ```javascript
    /// const pathAndRoot = await assetCurveTree.getLeafPathAndRoot(assetState.leafIndex());
    /// const builder = new SettlementBuilder("memo", pathAndRoot.rootBlock(), pathAndRoot.root());
    /// builder.addAssetPath(assetId, pathAndRoot.path());
    /// ```
    pub fn path(&self) -> AssetLeafPath {
        AssetLeafPath {
            path: self.path.path.clone(),
        }
    }
}

/// Asset tree root.
///
/// Represents the root commitment of the asset curve tree at a specific point in time.
/// This root is used in settlement proofs to verify that asset states are valid.
#[wasm_bindgen]
pub struct AssetTreeRoot {
    pub(crate) root: NativeAssetTreeRoot,
}

wasm_codec!(AssetTreeRoot, root: NativeAssetTreeRoot, "asset tree root");

/// Asset leaf path.
///
/// Contains the curve tree path from an asset leaf to the root (without the root value itself).
/// Used when you only need the path structure without the specific root commitment.
#[wasm_bindgen]
pub struct AssetLeafPath {
    pub(crate) path: NativeAssetLeafPath,
}

wasm_codec!(AssetLeafPath, path: NativeAssetLeafPath, "asset leaf path");

/// Generic leaf path builder for curve trees.
///
/// A generic data structure that enables incremental construction of curve tree paths by querying
/// on-chain data. This is an internal implementation detail used by `AssetLeafPathBuilder`,
/// `AccountLeafPathBuilder`, and `FeeAccountLeafPathBuilder` to provide type-safe, specialized
/// path builders for each tree type.
///
/// # Description
/// `LeafPathBuilder` is a generic helper that manages the collection of tree data (leaves, inner
/// nodes, and the root) needed to construct a complete path from a target leaf to the root. It
/// automatically calculates which tree nodes and leaves are necessary for the path based on the
/// target leaf index and tree height, then stores them in memory for later retrieval and path
/// construction.
///
/// # Type Parameters
/// * `L` - The branching factor (arity) of the curve tree. Determines how many children each node
///   can have. For example, `ASSET_TREE_L = 4` means each node has up to 4 children.
/// * `M` - The compression parameter for inner nodes. Specifies the maximum number of children
///   that can be stored in a compressed inner node structure.
/// * `C` - The curve tree configuration (e.g., `AssetTreeConfig`, `AccountTreeConfig`).
///   Determines the cryptographic parameters and tree structure rules.
///
/// # Fields
/// * `leaf_index` - The index of the target leaf for which the path is being built.
/// * `height` - The height of the tree (number of levels from leaf to root).
/// * `block_number` - The blockchain block number at which the tree state should be captured.
/// * `node_locations` - A vector of all inner node locations that need to be queried and populated.
/// * `nodes` - A mapping from node locations to their compressed inner node values.
/// * `leaves` - A mapping from leaf indices to their compressed leaf values.
/// * `leaf_range` - A tuple `(min_index, end_index)`: the leaf indices required are
///   `min_index..end_index` (the end is exclusive).
/// * `leaf_indices` - A vector of all leaf indices that need to be queried and populated.
/// * `root` - Optional storage for the tree root. Must be set before building a path with root.
///
/// # Workflow
/// The typical workflow for using `LeafPathBuilder` (or its type-specialized variants) is:
/// 1. Create a new builder with target leaf index, tree height, and block number
/// 2. Query `node_locations` and `leaf_indices` to know what data to fetch from the blockchain
/// 3. Fetch inner nodes from storage and populate them using `set_node()` or `set_node_at_index()`
/// 4. Fetch leaves from storage and populate them using `set_leaf()`
/// 5. Fetch and set the tree root using `set_root()`
/// 6. Call the appropriate build method to construct the final path
///
/// # Internal Implementation Note
/// This is primarily used as a `CurveTreeBackend` implementation, which allows the curve tree
/// logic to retrieve stored leaves and nodes during path construction. It should not be used
/// directly from user code; instead, use the specialized `AssetLeafPathBuilder`,
/// `AccountLeafPathBuilder`, or `FeeAccountLeafPathBuilder` types.
///
/// # Example (Rust)
/// ```rust, ignore
/// use polymesh_dart::BlockNumber;
/// // Create a new builder for a leaf at index 42 in a tree of height 4 at block 1000
/// let mut builder = LeafPathBuilder::new(42, 4, BlockNumber(1000));
///
/// // Get the node locations to query
/// let node_locations = builder.get_locations();
/// // Query blockchain storage for each location and populate
/// for location in node_locations {
///     // fetch node from blockchain...
///     builder.set_node(&location, Some(node_bytes))?;
/// }
///
/// // Get leaf indices to query
/// let leaf_indices = builder.get_leaf_indices();
/// // Query blockchain storage for each leaf
/// for leaf_idx in leaf_indices {
///     // fetch leaf from blockchain...
///     builder.set_leaf(leaf_idx, Some(leaf_bytes))?;
/// }
///
/// // Set the root
/// builder.set_root(&root_bytes);
/// ```
#[derive(Clone, Debug)]
pub struct LeafPathBuilder<const L: usize, const M: usize, C: CurveTreeConfig> {
    pub leaf_index: LeafIndex,
    pub height: NodeLevel,
    pub block_number: BlockNumber,
    pub node_locations: Vec<NodeLocation<L>>,
    pub nodes: BTreeMap<NodeLocation<L>, CompressedInner<M, C>>,
    pub leaves: BTreeMap<LeafIndex, CompressedLeafValue<C>>,
    pub leaf_range: (LeafIndex, LeafIndex),
    pub leaf_indices: Vec<LeafIndex>,
    pub root: Option<CompressedCurveTreeRoot<L, M, C>>,
}

/// The inner node locations and leaf indices a leaf path needs, and the leaf index range.
type NodeLocations<const L: usize> = (Vec<NodeLocation<L>>, Vec<LeafIndex>, (LeafIndex, LeafIndex));

fn calculate_node_locations<const L: usize>(
    leaf_index: LeafIndex,
    height: NodeLevel,
) -> WasmResult<NodeLocations<L>> {
    let mut node_locations = BTreeSet::new();
    let mut leaf_indices = Vec::with_capacity(L);
    let mut min_leaf_index = leaf_index;
    let mut max_leaf_index = leaf_index;

    // Start at the leaf's location.
    let mut location = NodeLocation::<L>::leaf(leaf_index);

    while !location.is_root(height) {
        let (parent, _) = location.parent();
        // Insert the parent location.
        node_locations.insert(parent);
        // Insert all of the children locations.
        for idx in 0..L {
            // `idx < L`, so this can't fail.
            let child = parent.child(idx as ChildIndex).map_err(|e| {
                WasmError::internal(format!("Failed to locate a child node: {}", e))
            })?;
            if child.is_leaf() {
                let index = child.index();
                if index < min_leaf_index {
                    min_leaf_index = index;
                }
                if index > max_leaf_index {
                    max_leaf_index = index;
                }
                leaf_indices.push(index);
            } else {
                node_locations.insert(child);
            }
        }

        // Move up to the parent location.
        location = parent;
    }

    // The range is exclusive: `max` is one past the group's last leaf.
    let end_leaf_index = max_leaf_index
        .checked_add(1)
        .ok_or_else(|| WasmError::internal("Leaf index range overflows"))?;
    Ok((
        node_locations.into_iter().collect(),
        leaf_indices,
        (min_leaf_index, end_leaf_index),
    ))
}

impl<const L: usize, const M: usize, C: CurveTreeConfig> LeafPathBuilder<L, M, C> {
    /// Creates a new `LeafPathBuilder` instance initialized with the given parameters.
    ///
    /// This method automatically calculates which tree nodes and leaves are required to construct
    /// a path from the target leaf to the root, and sets up the internal data structures to store
    /// them.
    ///
    /// # Arguments
    /// * `leaf_index` - The `LeafIndex` of the target leaf in the tree. This is the leaf for which
    ///   the path will be constructed. Typically obtained from an asset or account state.
    /// * `height` - The `NodeLevel` representing the height of the tree (number of levels from leaf
    ///   to root). Read it from the chain (the client build's `getAccountTreeHeight` /
    ///   `getAssetTreeHeight`).
    /// * `block_number` - The `BlockNumber` at which the tree state should be captured. All queried
    ///   nodes and leaves should be from this specific block.
    ///
    /// # Returns
    /// A new `LeafPathBuilder` instance (or an `Internal` error, which indicates a bug) with:
    /// - Automatically calculated node locations that need to be queried
    /// - Automatically calculated leaf indices that need to be queried
    /// - Empty storage for nodes and leaves (must be populated via `set_node()` and `set_leaf()`)
    /// - Empty root storage (must be set via `set_root()`)
    ///
    /// # Example (Rust)
    /// ```rust, ignore
    /// let builder = LeafPathBuilder::new(
    ///     LeafIndex(42),      // target leaf
    ///     NodeLevel(4),       // tree height
    ///     BlockNumber(1000)   // block number
    /// );
    /// let required_nodes = builder.get_locations();
    /// let required_leaves = builder.get_leaf_indices();
    /// ```
    pub fn new(
        leaf_index: LeafIndex,
        height: NodeLevel,
        block_number: BlockNumber,
    ) -> WasmResult<Self> {
        let (node_locations, leaf_indices, leaf_range) =
            calculate_node_locations::<L>(leaf_index, height)?;
        Ok(Self {
            leaf_index,
            height,
            block_number,
            node_locations,
            nodes: BTreeMap::new(),
            leaves: BTreeMap::new(),
            leaf_range,
            leaf_indices,
            root: None,
        })
    }

    /// Retrieves the list of inner node locations that must be queried from the blockchain.
    ///
    /// These locations represent all the inner nodes on the path from the target leaf to the root,
    /// including all necessary sibling nodes. This list should be used to query the blockchain's
    /// confidentialAssets storage for inner nodes.
    ///
    /// # Returns
    /// A `Vec<NodeLocation<L>>` containing all the node locations needed. Each location can be
    /// SCALE-encoded and used as a key in on-chain storage queries.
    ///
    /// # Example (Rust)
    /// ```rust, ignore
    /// let builder = LeafPathBuilder::new(leaf_index, height, block_number);
    /// let locations = builder.get_locations();
    /// // For each location, query: api.query.confidentialAssets.curveTreeInnerNodes(location)
    /// ```
    pub fn get_locations(&self) -> Vec<NodeLocation<L>> {
        self.node_locations.clone()
    }

    /// Retrieves the list of leaf indices that must be queried from the blockchain.
    ///
    /// These are all the sibling leaves along the path to the target leaf, plus the target leaf
    /// itself. All these leaves must be fetched from the blockchain and populated using
    /// `set_leaf()`.
    ///
    /// # Returns
    /// A `Vec<LeafIndex>` containing all the leaf indices needed. These indices can be used to
    /// query the blockchain's confidentialAssets storage for leaf values.
    ///
    /// # Example (Rust)
    /// ```rust, ignore
    /// let builder = LeafPathBuilder::new(leaf_index, height, block_number);
    /// let leaf_indices = builder.get_leaf_indices();
    /// // For each index, query: api.query.confidentialAssets.curveTreeLeaves(index, block_number)
    /// ```
    pub fn get_leaf_indices(&self) -> Vec<LeafIndex> {
        self.leaf_indices.clone()
    }

    /// Retrieves the minimum leaf index in the required range.
    ///
    /// Combined with `get_max_leaf_index()`, this defines a contiguous range of leaf indices
    /// that need to be fetched. This is useful for efficient batch queries of consecutive leaves.
    ///
    /// # Returns
    /// A `LeafIndex` representing the inclusive lower bound of the leaf range.
    ///
    /// # Example (Rust)
    /// ```rust, ignore
    /// let builder = LeafPathBuilder::new(leaf_index, height, block_number);
    /// let min = builder.get_min_leaf_index();
    /// let max = builder.get_max_leaf_index();
    /// // Query all leaves in range [min, max)
    /// ```
    pub fn get_min_leaf_index(&self) -> LeafIndex {
        self.leaf_range.0
    }

    /// Retrieves the maximum leaf index in the required range.
    ///
    /// Combined with `get_min_leaf_index()`, this defines a contiguous range of leaf indices
    /// that need to be fetched. The range is [min, max) (exclusive on the upper bound).
    ///
    /// # Returns
    /// A `LeafIndex` representing the exclusive upper bound of the leaf range.
    ///
    /// # Example (Rust)
    /// ```rust, ignore
    /// let builder = LeafPathBuilder::new(leaf_index, height, block_number);
    /// let min = builder.get_min_leaf_index();
    /// let max = builder.get_max_leaf_index();
    /// // Query all leaves in range [min, max)
    /// for i in min.0..max.0 {
    ///     // fetch and set leaf at index i
    /// }
    /// ```
    pub fn get_max_leaf_index(&self) -> LeafIndex {
        self.leaf_range.1
    }

    /// Stores the tree root value in the builder.
    ///
    /// The root must be set before building a path that includes the root. This is typically the
    /// value returned by querying the blockchain's `confidentialAssets.curveTreeRoots` storage
    /// for the specified block number.
    ///
    /// # Arguments
    /// * `root` - A byte slice containing the SCALE-encoded tree root value retrieved from the
    ///   blockchain. This should be the root at the same block number specified during builder
    ///   construction.
    ///
    /// # Side Effects
    /// Decodes the root and stores it for path construction; nothing is stored if the decode
    /// fails.
    ///
    /// # Errors
    /// * `DecodeFailed` if the bytes don't decode as a root (`Failed to decode curve tree root:
    ///   …`), or `TrailingBytes` if data follows it.
    ///
    /// # Example (Rust)
    /// ```rust, ignore
    /// let mut builder = LeafPathBuilder::new(leaf_index, height, block_number);
    /// let root_bytes = /* fetch from blockchain */;
    /// builder.set_root(&root_bytes)?;
    /// ```
    pub fn set_root(&mut self, root: &[u8]) -> WasmResult<()> {
        self.root = Some(decode_exact(root, "curve tree root")?);
        Ok(())
    }

    /// Stores a leaf value at the specified index, or removes it if `None` is provided.
    ///
    /// This method decodes the provided SCALE-encoded leaf bytes and stores it internally.
    /// All leaves returned by `get_leaf_indices()` must be set before building a path.
    ///
    /// # Arguments
    /// * `leaf_index` - The `LeafIndex` at which to store the leaf. Should be one of the indices
    ///   returned by `get_leaf_indices()`.
    /// * `leaf` - `Some(bytes)`, the SCALE-encoded leaf value to store, or `None` to remove a
    ///   previously stored leaf at this index
    ///
    /// # Returns
    /// `Ok(())` if the leaf was successfully decoded and stored, or removed.
    ///
    /// # Errors
    /// * `DecodeFailed` if the bytes don't decode as a `CompressedLeafValue<C>`, or
    ///   `TrailingBytes` if data follows the leaf.
    ///
    /// # Example (Rust)
    /// ```rust, ignore
    /// let mut builder = LeafPathBuilder::new(leaf_index, height, block_number);
    /// let leaf_indices = builder.get_leaf_indices();
    /// for &idx in &leaf_indices {
    ///     let leaf_bytes = /* fetch from blockchain */;
    ///     builder.set_leaf(idx, Some(&leaf_bytes))?;
    /// }
    /// ```
    pub fn set_leaf(&mut self, leaf_index: LeafIndex, leaf: Option<&[u8]>) -> WasmResult<()> {
        if let Some(leaf) = leaf {
            let leaf =
                decode_exact_with(leaf, |e| format!("Failed to decode curve tree leaf: {}", e))?;
            self.leaves.insert(leaf_index, leaf);
        } else {
            self.leaves.remove(&leaf_index);
        }
        Ok(())
    }

    /// Stores an inner node at the specified location index, or removes it if `None` is provided.
    ///
    /// The location index corresponds to the position in the vector returned by `get_locations()`.
    /// This method decodes the provided SCALE-encoded node bytes and stores it internally.
    ///
    /// # Arguments
    /// * `location_index` - A `usize` representing the position in the node locations vector.
    ///   Must be less than the length of the vector returned by `get_locations()`.
    /// * `node` - `Some(bytes)`, the SCALE-encoded inner node to store, or `None` to remove a
    ///   previously stored node at this location index
    ///
    /// # Returns
    /// `Ok(())` if the node was successfully decoded and stored, or removed.
    ///
    /// # Errors
    /// * `InvalidInput` with message "Location index X out of bounds (max Y)" if the index is
    ///   not less than the number of node locations.
    /// * As for `set_node()` if the node bytes don't decode.
    ///
    /// # Example (Rust)
    /// ```rust, ignore
    /// let mut builder = LeafPathBuilder::new(leaf_index, height, block_number);
    /// let locations = builder.get_locations();
    /// for (idx, location) in locations.iter().enumerate() {
    ///     let node_bytes = /* fetch from blockchain using location */;
    ///     builder.set_node_at_index(idx, Some(&node_bytes))?;
    /// }
    /// ```
    pub fn set_node_at_index(
        &mut self,
        location_index: usize,
        node: Option<&[u8]>,
    ) -> WasmResult<()> {
        let Some(&location) = self.node_locations.get(location_index) else {
            return Err(WasmError::invalid_input(
                match self.node_locations.len().checked_sub(1) {
                    Some(max) => format!(
                        "Location index {} out of bounds (max {})",
                        location_index, max
                    ),
                    None => format!(
                        "Location index {} out of bounds (there are no node locations)",
                        location_index
                    ),
                },
            ));
        };
        self.set_node(&location, node)
    }

    /// Stores an inner node at the specified location, or removes it if `None` is provided.
    ///
    /// This is an alternative to `set_node_at_index()` when you have the `NodeLocation` directly
    /// rather than its index. This method decodes the provided SCALE-encoded node bytes and stores
    /// it.
    ///
    /// # Arguments
    /// * `location` - A reference to a `NodeLocation<L>` where the node should be stored.
    /// * `node` - `Some(bytes)`, the SCALE-encoded inner node to store, or `None` to remove a
    ///   previously stored node at this location
    ///
    /// # Returns
    /// `Ok(())` if the node was successfully decoded and stored, or removed.
    ///
    /// # Errors
    /// * `DecodeFailed` if the bytes don't decode as a `CompressedInner<M, C>`, or
    ///   `TrailingBytes` if data follows the node.
    ///
    /// # Example (Rust)
    /// ```rust, ignore
    /// let mut builder = LeafPathBuilder::new(leaf_index, height, block_number);
    /// let locations = builder.get_locations();
    /// for location in locations {
    ///     let node_bytes = /* fetch from blockchain using location */;
    ///     builder.set_node(&location, Some(&node_bytes))?;
    /// }
    /// ```
    pub fn set_node(&mut self, location: &NodeLocation<L>, node: Option<&[u8]>) -> WasmResult<()> {
        if let Some(node) = node {
            let node = decode_exact_with(node, |e| {
                format!("Failed to decode curve tree inner node: {}", e)
            })?;
            self.nodes.insert(*location, node);
        } else {
            self.nodes.remove(location);
        }
        Ok(())
    }
}

impl<const L: usize, const M: usize, C: CurveTreeConfig> CurveTreeBackend<L, M, C>
    for LeafPathBuilder<L, M, C>
{
    type Error = WasmError;
    type Updater = DefaultCurveTreeUpdater<L, M, C>;

    fn new(_height: NodeLevel) -> WasmResult<Self> {
        Err(WasmError::internal(
            "LeafPathBuilder does not support new()",
        ))
    }

    fn parameters(
        &self,
    ) -> &SelRerandProofParametersNew<C::P0, C::P1, C::DLogParams0, C::DLogParams1> {
        C::parameters()
    }

    fn get_block_number(&self) -> WasmResult<BlockNumber> {
        Ok(self.block_number)
    }

    /// The root `set_root` decoded.
    fn fetch_root(
        &self,
        _block_number: Option<BlockNumber>,
    ) -> WasmResult<CompressedCurveTreeRoot<L, M, C>> {
        self.root
            .clone()
            .ok_or_else(|| WasmError::invalid_input("Curve tree root not set in LeafPathBuilder"))
    }

    fn height(&self, _block_number: Option<BlockNumber>) -> WasmResult<NodeLevel> {
        Ok(self.height)
    }

    fn allocate_leaf_index(&mut self) -> LeafIndex {
        Default::default()
    }

    fn get_leaf(
        &self,
        leaf_index: LeafIndex,
        _block_number: Option<BlockNumber>,
    ) -> WasmResult<Option<CompressedLeafValue<C>>> {
        Ok(self.leaves.get(&leaf_index).copied())
    }

    fn leaf_count(&self) -> LeafIndex {
        self.leaf_index
    }

    fn get_inner_node(
        &self,
        location: NodeLocation<L>,
        _block_number: Option<BlockNumber>,
    ) -> WasmResult<Option<CompressedInner<M, C>>> {
        Ok(self.nodes.get(&location).cloned())
    }
}

type AssetLeafPathBuilderType = CurveTreeWithBackend<
    ASSET_TREE_L,
    ASSET_TREE_M,
    AssetTreeConfig,
    LeafPathBuilder<ASSET_TREE_L, ASSET_TREE_M, AssetTreeConfig>,
    WasmError,
>;

/// Asset leaf path builder.
///
/// A utility for incrementally building curve tree paths for assets in the asset curve tree.
/// This builder helps you construct paths by querying on-chain data (leaves, inner nodes, and
/// roots) and assembling them into a complete path structure.
///
/// # Workflow
/// 1. Create a new builder with the target leaf index, tree height, and block number
/// 2. Get the list of node locations needed from `nodeLocations()`
/// 3. Query the blockchain for inner nodes at those locations
/// 4. Get the range of leaf indices needed from `minLeafIndex()` / `maxLeafIndex()`
/// 5. Query the blockchain for those leaves
/// 6. Query the blockchain for the tree root at the block number
/// 7. Set all the data using `setLeaf()`, `setNodeAtIndex()`, and `setRoot()`
/// 8. Build the final path with `buildLeafPath()` or `buildLeafPathWithRoot()`
///
/// # Example
/// ```javascript
/// const assetCurveTree = await client.getAssetCurveTree();
/// const blockNumber = await assetCurveTree.getLastBlockNumber();
/// if (blockNumber === null) throw new Error("the tree has no root yet");
/// const leafIndex = assetState.leafIndex();
///
/// // Create the builder
/// const height = await client.getAssetTreeHeight(blockNumber);
/// const builder = new AssetLeafPathBuilder(leafIndex, height, blockNumber);
///
/// // Query and set leaves
/// const minLeaf = builder.minLeafIndex();
/// const maxLeaf = builder.maxLeafIndex();
/// for (let i = minLeaf; i < maxLeaf; i++) {
///   const leaf = await client.getAssetLeaf(i, blockNumber);
///   builder.setLeaf(i, leaf);
/// }
///
/// // Query and set inner nodes
/// const nodeLocations = builder.nodeLocations();
/// for (let i = 0; i < nodeLocations.length; i++) {
///   const node = await client.getAssetInnerNode(nodeLocations[i], blockNumber);
///   builder.setNodeAtIndex(i, node);
/// }
///
/// // Query and set root
/// const root = await client.getAssetTreeRoot(blockNumber);
/// builder.setRoot(root);
///
/// // Build the path
/// const pathAndRoot = builder.buildLeafPathWithRoot();
/// ```
#[wasm_bindgen]
#[derive(Clone)]
pub struct AssetLeafPathBuilder {
    pub(crate) tree: AssetLeafPathBuilderType,
}

impl AssetLeafPathBuilder {
    /// Sets the tree root, as `setRoot` does. For Rust callers.
    pub fn set_root(&mut self, root: &[u8]) -> WasmResult<()> {
        self.tree.backend.set_root(root)
    }
}

#[wasm_bindgen]
impl AssetLeafPathBuilder {
    /// Creates a new asset leaf path builder.
    ///
    /// # Arguments
    /// * `leafIndex` - The index of the target leaf in the tree, a `bigint` (typically from
    ///   `assetState.leafIndex()`)
    /// * `height` - The height of the tree at `blockNumber`: read it with
    ///   the client build's `getAssetTreeHeight(blockNumber)`. The chain grows the tree as it fills (a
    ///   Polymesh v8.2.1 chain starts at 1), so don't hard-code it.
    /// * `blockNumber` - The block number at which to build the path
    ///
    /// # Errors
    /// * `InvalidInput` if `leafIndex` isn't a `bigint` from 0 to 2^64 - 1 (nothing is coerced
    ///   or wrapped: `-1n`, `0` and `"0"` all throw), if `height` isn't an integer `number` from
    ///   0 to 255, or if `blockNumber` isn't an integer `number` from 0 to 2^32 - 1.
    ///
    /// # Example
    /// ```javascript
    /// const assetCurveTree = await client.getAssetCurveTree();
    /// const blockNumber = await assetCurveTree.getLastBlockNumber();
    /// if (blockNumber === null) throw new Error("the tree has no root yet");
    /// const leafIndex = assetState.leafIndex();
    /// const builder = new AssetLeafPathBuilder(leafIndex, height, blockNumber);
    /// ```
    #[wasm_bindgen(constructor)]
    pub fn new(
        #[wasm_bindgen(js_name = leafIndex, unchecked_param_type = "bigint")] leaf_index: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number")] height: JsValue,
        #[wasm_bindgen(js_name = blockNumber, unchecked_param_type = "number")]
        block_number: JsValue,
    ) -> Result<Self, JsValue> {
        let leaf_index = parse_u64(&leaf_index, "leafIndex")?;
        let height = parse_u8(&height, "height")?;
        let block_number = parse_u32(&block_number, "blockNumber")?;
        let backend = LeafPathBuilder::new(leaf_index, height, block_number)?;
        Ok(Self {
            tree: CurveTreeWithBackend::new_with_backend(backend).map_err(|e| {
                WasmError::internal(format!("Failed to create the leaf path builder: {}", e))
            })?,
        })
    }

    /// Returns the `L` parameter of the asset tree.
    ///
    /// The tree's arity, how many children each inner node has: 64 for the asset tree in DART v1.
    ///
    /// # Example
    /// ```javascript
    /// const builder = new AssetLeafPathBuilder(leafIndex, height, blockNumber);
    /// console.log(`Tree arity: ${builder.l()}`); // 64
    /// ```
    pub fn l(&self) -> usize {
        ASSET_TREE_L
    }

    /// Returns the `M` parameter of the asset tree.
    ///
    /// The compression parameter, the number of children each compressed inner node stores: 1 in
    /// DART v1.
    ///
    /// # Example
    /// ```javascript
    /// const builder = new AssetLeafPathBuilder(leafIndex, height, blockNumber);
    /// console.log(`Compression parameter: ${builder.m()}`);
    /// ```
    pub fn m(&self) -> usize {
        ASSET_TREE_M
    }

    /// The SCALE-encoded locations of the inner nodes the path needs, to read from the chain and
    /// pass to `setNodeAtIndex` by their index in this array.
    ///
    /// # Example
    /// ```javascript
    /// const builder = new AssetLeafPathBuilder(leafIndex, height, blockNumber);
    /// const nodeLocations = builder.nodeLocations();
    /// for (let i = 0; i < nodeLocations.length; i++) {
    ///   const node = await client.getAssetInnerNode(nodeLocations[i], blockNumber);
    ///   builder.setNodeAtIndex(i, node);
    /// }
    /// ```
    #[wasm_bindgen(js_name = nodeLocations)]
    pub fn node_locations(&self) -> Vec<Uint8Array> {
        self.tree
            .backend
            .node_locations
            .iter()
            .map(|loc| loc.encode().as_slice().into())
            .collect()
    }

    /// The indices of the leaves the path needs: the target leaf and its siblings. These are the
    /// indices from `minLeafIndex()` up to, not including, `maxLeafIndex()`.
    ///
    /// # Example
    /// ```javascript
    /// const builder = new AssetLeafPathBuilder(leafIndex, height, blockNumber);
    /// const leafIndices = builder.leafIndices();
    /// for (const index of leafIndices) {
    ///   const leaf = await client.getAssetLeaf(index, blockNumber);
    ///   builder.setLeaf(index, leaf);
    /// }
    /// ```
    #[wasm_bindgen(js_name = leafIndices)]
    pub fn leaf_indices(&self) -> Vec<LeafIndex> {
        self.tree.backend.leaf_indices.clone()
    }

    /// The first leaf index the path needs (inclusive). With `maxLeafIndex()`, which is
    /// exclusive, it gives the range of leaves to read.
    ///
    /// # Example
    /// ```javascript
    /// const builder = new AssetLeafPathBuilder(leafIndex, height, blockNumber);
    /// const minLeaf = builder.minLeafIndex();
    /// const maxLeaf = builder.maxLeafIndex();
    /// for (let i = minLeaf; i < maxLeaf; i++) {
    ///   const leaf = await client.getAssetLeaf(i, blockNumber);
    ///   builder.setLeaf(i, leaf);
    /// }
    /// ```
    #[wasm_bindgen(js_name = minLeafIndex)]
    pub fn min_leaf_index(&self) -> LeafIndex {
        self.tree.backend.get_min_leaf_index()
    }

    /// One past the last leaf index the path needs (exclusive): read the leaves `i` with
    /// `minLeafIndex() <= i < maxLeafIndex()`.
    ///
    /// # Example
    /// ```javascript
    /// const builder = new AssetLeafPathBuilder(leafIndex, height, blockNumber);
    /// const minLeaf = builder.minLeafIndex();
    /// const maxLeaf = builder.maxLeafIndex();
    /// for (let i = minLeaf; i < maxLeaf; i++) {
    ///   const leaf = await client.getAssetLeaf(i, blockNumber);
    ///   builder.setLeaf(i, leaf);
    /// }
    /// ```
    #[wasm_bindgen(js_name = maxLeafIndex)]
    pub fn max_leaf_index(&self) -> LeafIndex {
        self.tree.backend.get_max_leaf_index()
    }

    /// Sets the tree root value.
    ///
    /// # Arguments
    /// * `root` - The SCALE-encoded tree root, as a `Uint8Array` or a hex string (`0x`, `0X` or
    ///   no prefix)
    ///
    /// # Errors
    /// * `InvalidInput` if the root is not a `Uint8Array` or a hex string (a number or an array
    ///   is not coerced).
    /// * `DecodeFailed` if the root doesn't decode, or `TrailingBytes` if data follows it. The
    ///   root is checked here, when it is set, and the builder is unchanged by a failed call.
    ///
    /// # Example
    /// ```javascript
    /// const builder = new AssetLeafPathBuilder(leafIndex, height, blockNumber);
    /// const root = await client.getAssetTreeRoot(blockNumber);
    /// builder.setRoot(root);
    /// ```
    #[wasm_bindgen(js_name = setRoot)]
    pub fn set_root_js(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "BytesLike")] root: JsValue,
    ) -> Result<(), JsValue> {
        // Read from the typed array's contents, never through wasm-bindgen's `&[u8]` glue (see
        // `parse_uint8_array`), or decoded from hex, as `setLeaf` reads a leaf.
        Ok(self.set_root(&parse_bytes(&root)?)?)
    }

    /// Sets a leaf value at the specified index.
    ///
    /// # Arguments
    /// * `leafIndex` - The index of the leaf in the tree, a `bigint` from 0 to 2^64 - 1
    /// * `leaf` - The SCALE-encoded leaf value, as a `Uint8Array` or a hex string (`0x`, `0X` or no
    ///   prefix), or `null`/`undefined` to remove it
    ///
    /// # Errors
    /// * `InvalidInput` if `leafIndex` isn't a `bigint` from 0 to 2^64 - 1 (nothing is coerced
    ///   or wrapped: `-1n`, `0` and `"0"` all throw).
    /// * `InvalidInput` if the leaf is not a `Uint8Array`, a hex string, `null` or `undefined`
    ///   (a number or an array is not coerced).
    /// * `DecodeFailed` if the leaf data cannot be decoded, or `TrailingBytes` if data follows it.
    ///
    /// # Example
    /// ```javascript
    /// const builder = new AssetLeafPathBuilder(leafIndex, height, blockNumber);
    /// const leaf = await client.getAssetLeaf(0n, blockNumber);
    /// builder.setLeaf(0n, leaf);
    /// ```
    #[wasm_bindgen(js_name = setLeaf)]
    pub fn set_leaf(
        &mut self,
        #[wasm_bindgen(js_name = leafIndex, unchecked_param_type = "bigint")] leaf_index: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "BytesLike | null")] leaf: Option<JsValue>,
    ) -> Result<(), JsValue> {
        let leaf_index = parse_u64(&leaf_index, "leafIndex")?;
        let leaf = leaf.as_ref().map(parse_bytes).transpose()?;
        self.tree
            .backend
            .set_leaf(leaf_index, leaf.as_deref())
            // v0.1's text, with the `other error: ` of v0.1's error type.
            .map_err(|e| {
                WasmError::new(
                    e.code,
                    format!("Failed to set leaf: other error: {}", e.message),
                )
            })
            .map_err(JsValue::from)
    }

    /// Sets an inner node at the specified location index.
    ///
    /// The location index corresponds to the position in the array returned by `nodeLocations()`.
    ///
    /// # Arguments
    /// * `locationIndex` - The index in the `nodeLocations()` array, an integer `number`
    /// * `node` - The SCALE-encoded inner node, as a `Uint8Array` or a hex string (`0x`, `0X` or no
    ///   prefix), or `null`/`undefined` to remove it
    ///
    /// # Errors
    /// * `InvalidInput` if `locationIndex` isn't an integer `number` from 0 to 2^32 - 1, or is
    ///   not less than the length of `nodeLocations()`.
    /// * `InvalidInput` if the node is not a `Uint8Array`, a hex string, `null` or `undefined`
    ///   (a number or an array is not coerced).
    /// * `DecodeFailed` if the node data cannot be decoded, or `TrailingBytes` if data follows it.
    ///
    /// # Example
    /// ```javascript
    /// const builder = new AssetLeafPathBuilder(leafIndex, height, blockNumber);
    /// const nodeLocations = builder.nodeLocations();
    /// for (let i = 0; i < nodeLocations.length; i++) {
    ///   const node = await client.getAssetInnerNode(nodeLocations[i], blockNumber);
    ///   builder.setNodeAtIndex(i, node);
    /// }
    /// ```
    #[wasm_bindgen(js_name = setNodeAtIndex)]
    pub fn set_node_at_index(
        &mut self,
        #[wasm_bindgen(js_name = locationIndex, unchecked_param_type = "number")]
        location_index: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "BytesLike | null")] node: Option<JsValue>,
    ) -> Result<(), JsValue> {
        let location_index = parse_u32(&location_index, "locationIndex")? as usize;
        let node = node.as_ref().map(parse_bytes).transpose()?;
        self.tree
            .backend
            .set_node_at_index(location_index, node.as_deref())
            // v0.1's text, with the `other error: ` of v0.1's error type.
            .map_err(|e| {
                WasmError::new(
                    e.code,
                    format!("Failed to set node: other error: {}", e.message),
                )
            })
            .map_err(JsValue::from)
    }

    /// Builds the asset leaf path (without the root).
    ///
    /// Constructs the curve tree path from the target leaf to the root using the leaves and nodes
    /// that have been set. The root itself is not included in the result.
    ///
    /// # Errors
    /// * `InvalidInput` if the path can't be built from the leaves and nodes set, for example
    ///   when a node it needs is missing (`Failed to build asset leaf path: ...`).
    ///
    /// # Example
    /// ```javascript
    /// const builder = new AssetLeafPathBuilder(leafIndex, height, blockNumber);
    /// // ... set all leaves and nodes ...
    /// const path = builder.buildLeafPath();
    /// ```
    #[wasm_bindgen(js_name = buildLeafPath)]
    pub fn build_leaf_path(&mut self) -> Result<AssetLeafPath, JsValue> {
        let path = self
            .tree
            .get_path_to_leaf(self.tree.backend.leaf_index, 0, None)
            .map_err(|e| {
                WasmError::invalid_input(format!("Failed to build asset leaf path: {}", e))
            })?;

        Ok(AssetLeafPath {
            path: WrappedCanonical::wrap(&path).map_err(|e| {
                WasmError::internal(format!("Failed to wrap asset leaf path: {}", e))
            })?,
        })
    }

    /// Builds the asset leaf path with the root included.
    ///
    /// Constructs the complete curve tree path from the target leaf to the root, including the root
    /// value. This is the most common method used as proofs typically require both the path and the
    /// root.
    ///
    /// # Errors
    /// * `InvalidInput` if the root isn't set, or the path can't be built from the leaves and
    ///   nodes set, for example when a node it needs is missing (`Failed to build asset leaf path
    ///   and root: ...`).
    ///
    /// # Example
    /// ```javascript
    /// const builder = new AssetLeafPathBuilder(leafIndex, height, blockNumber);
    ///
    /// // Set all leaves
    /// const minLeaf = builder.minLeafIndex();
    /// const maxLeaf = builder.maxLeafIndex();
    /// for (let i = minLeaf; i < maxLeaf; i++) {
    ///   const leaf = await client.getAssetLeaf(i, blockNumber);
    ///   builder.setLeaf(i, leaf);
    /// }
    ///
    /// // Set all inner nodes
    /// const nodeLocations = builder.nodeLocations();
    /// for (let i = 0; i < nodeLocations.length; i++) {
    ///   const node = await client.getAssetInnerNode(nodeLocations[i], blockNumber);
    ///   builder.setNodeAtIndex(i, node);
    /// }
    ///
    /// // Set the root
    /// const root = await client.getAssetTreeRoot(blockNumber);
    /// builder.setRoot(root);
    ///
    /// // Build the complete path with root
    /// const pathAndRoot = builder.buildLeafPathWithRoot();
    /// ```
    #[wasm_bindgen(js_name = buildLeafPathWithRoot)]
    pub fn build_leaf_path_with_root(&mut self) -> Result<AssetLeafPathAndRoot, JsValue> {
        let path = self
            .tree
            .get_path_and_root(self.tree.backend.leaf_index, None)
            .map_err(|e| {
                WasmError::invalid_input(format!("Failed to build asset leaf path and root: {}", e))
            })?;

        Ok(AssetLeafPathAndRoot { path })
    }
}

type AccountLeafPathBuilderType = CurveTreeWithBackend<
    ACCOUNT_TREE_L,
    ACCOUNT_TREE_M,
    AccountTreeConfig,
    LeafPathBuilder<ACCOUNT_TREE_L, ACCOUNT_TREE_M, AccountTreeConfig>,
    WasmError,
>;

/// Account leaf path builder.
///
/// A utility for incrementally building curve tree paths for accounts in the account curve tree.
/// This builder helps you construct paths by querying on-chain data (leaves, inner nodes, and
/// roots) and assembling them into a complete path structure.
///
/// The workflow is identical to `AssetLeafPathBuilder` but operates on the account tree instead of
/// the asset tree. Account paths are used when generating proofs related to account states (balance
/// commitments, etc.).
///
/// # Workflow
/// 1. Create a new builder with the target leaf index, tree height, and block number
/// 2. Get the list of node locations needed from `nodeLocations()`
/// 3. Query the blockchain for inner nodes at those locations
/// 4. Get the range of leaf indices needed from `minLeafIndex()` / `maxLeafIndex()`
/// 5. Query the blockchain for those leaves
/// 6. Query the blockchain for the tree root at the block number
/// 7. Set all the data using `setLeaf()`, `setNodeAtIndex()`, and `setRoot()`
/// 8. Build the final path with `buildLeafPathWithRoot()`
///
/// # Example
/// ```javascript
/// const accountCurveTree = await client.getAccountCurveTree();
/// const blockNumber = await accountCurveTree.getLastBlockNumber();
/// if (blockNumber === null) throw new Error("the tree has no root yet");
/// const leafIndex = accountState.leafIndex();
///
/// // Create the builder
/// const height = await client.getAccountTreeHeight(blockNumber);
/// const builder = new AccountLeafPathBuilder(leafIndex, height, blockNumber);
///
/// // Query and set leaves
/// const minLeaf = builder.minLeafIndex();
/// const maxLeaf = builder.maxLeafIndex();
/// for (let i = minLeaf; i < maxLeaf; i++) {
///   const leaf = await client.getAccountLeaf(i, blockNumber);
///   builder.setLeaf(i, leaf);
/// }
///
/// // Query and set inner nodes
/// const nodeLocations = builder.nodeLocations();
/// for (let i = 0; i < nodeLocations.length; i++) {
///   const node = await client.getAccountInnerNode(nodeLocations[i], blockNumber);
///   builder.setNodeAtIndex(i, node);
/// }
///
/// // Query and set root
/// const root = await client.getAccountTreeRoot(blockNumber);
/// builder.setRoot(root);
///
/// // Build the path
/// const pathAndRoot = builder.buildLeafPathWithRoot();
/// ```
#[wasm_bindgen]
#[derive(Clone)]
pub struct AccountLeafPathBuilder {
    pub(crate) tree: AccountLeafPathBuilderType,
}

impl AccountLeafPathBuilder {
    /// Sets the tree root, as `setRoot` does. For Rust callers.
    pub fn set_root(&mut self, root: &[u8]) -> WasmResult<()> {
        self.tree.backend.set_root(root)
    }
}

#[wasm_bindgen]
impl AccountLeafPathBuilder {
    /// Creates a new account leaf path builder.
    ///
    /// # Arguments
    /// * `leafIndex` - The index of the target leaf in the tree, a `bigint` (typically from account
    ///   state)
    /// * `height` - The height of the tree at `blockNumber`: read it with
    ///   the client build's `getAccountTreeHeight(blockNumber)`. The chain grows the tree as it fills
    ///   (a Polymesh v8.2.1 chain starts at 1), so don't hard-code it.
    /// * `blockNumber` - The block number at which to build the path
    ///
    /// # Errors
    /// * `InvalidInput` if `leafIndex` isn't a `bigint` from 0 to 2^64 - 1 (nothing is coerced
    ///   or wrapped: `-1n`, `0` and `"0"` all throw), if `height` isn't an integer `number` from
    ///   0 to 255, or if `blockNumber` isn't an integer `number` from 0 to 2^32 - 1.
    ///
    /// # Example
    /// ```javascript
    /// const accountCurveTree = await client.getAccountCurveTree();
    /// const blockNumber = await accountCurveTree.getLastBlockNumber();
    /// if (blockNumber === null) throw new Error("the tree has no root yet");
    /// const leafIndex = accountState.leafIndex();
    /// const builder = new AccountLeafPathBuilder(leafIndex, height, blockNumber);
    /// ```
    #[wasm_bindgen(constructor)]
    pub fn new(
        #[wasm_bindgen(js_name = leafIndex, unchecked_param_type = "bigint")] leaf_index: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number")] height: JsValue,
        #[wasm_bindgen(js_name = blockNumber, unchecked_param_type = "number")]
        block_number: JsValue,
    ) -> Result<Self, JsValue> {
        let leaf_index = parse_u64(&leaf_index, "leafIndex")?;
        let height = parse_u8(&height, "height")?;
        let block_number = parse_u32(&block_number, "blockNumber")?;
        let backend = LeafPathBuilder::new(leaf_index, height, block_number)?;
        Ok(Self {
            tree: CurveTreeWithBackend::new_with_backend(backend).map_err(|e| {
                WasmError::internal(format!("Failed to create the leaf path builder: {}", e))
            })?,
        })
    }

    /// Returns the `L` parameter of the account tree.
    ///
    /// The tree's arity, how many children each inner node has: 64 for the account tree in DART
    /// v1.
    ///
    /// # Example
    /// ```javascript
    /// const builder = new AccountLeafPathBuilder(leafIndex, height, blockNumber);
    /// console.log(`Tree arity: ${builder.l()}`); // 64
    /// ```
    pub fn l(&self) -> usize {
        ACCOUNT_TREE_L
    }

    /// Returns the `M` parameter of the account tree.
    ///
    /// The compression parameter, the number of children each compressed inner node stores: 1 in
    /// DART v1.
    ///
    /// # Example
    /// ```javascript
    /// const builder = new AccountLeafPathBuilder(leafIndex, height, blockNumber);
    /// console.log(`Compression parameter: ${builder.m()}`);
    /// ```
    pub fn m(&self) -> usize {
        ACCOUNT_TREE_M
    }

    /// The SCALE-encoded locations of the inner nodes the path needs, to read from the chain and
    /// pass to `setNodeAtIndex` by their index in this array.
    ///
    /// # Example
    /// ```javascript
    /// const builder = new AccountLeafPathBuilder(leafIndex, height, blockNumber);
    /// const nodeLocations = builder.nodeLocations();
    /// for (let i = 0; i < nodeLocations.length; i++) {
    ///   const node = await client.getAccountInnerNode(nodeLocations[i], blockNumber);
    ///   builder.setNodeAtIndex(i, node);
    /// }
    /// ```
    #[wasm_bindgen(js_name = nodeLocations)]
    pub fn node_locations(&self) -> Vec<Uint8Array> {
        self.tree
            .backend
            .node_locations
            .iter()
            .map(|loc| loc.encode().as_slice().into())
            .collect()
    }

    /// The indices of the leaves the path needs: the target leaf and its siblings. These are the
    /// indices from `minLeafIndex()` up to, not including, `maxLeafIndex()`.
    ///
    /// # Example
    /// ```javascript
    /// const builder = new AccountLeafPathBuilder(leafIndex, height, blockNumber);
    /// const leafIndices = builder.leafIndices();
    /// for (const index of leafIndices) {
    ///   const leaf = await client.getAccountLeaf(index, blockNumber);
    ///   builder.setLeaf(index, leaf);
    /// }
    /// ```
    #[wasm_bindgen(js_name = leafIndices)]
    pub fn leaf_indices(&self) -> Vec<LeafIndex> {
        self.tree.backend.leaf_indices.clone()
    }

    /// The first leaf index the path needs (inclusive). With `maxLeafIndex()`, which is
    /// exclusive, it gives the range of leaves to read.
    ///
    /// # Example
    /// ```javascript
    /// const builder = new AccountLeafPathBuilder(leafIndex, height, blockNumber);
    /// const minLeaf = builder.minLeafIndex();
    /// const maxLeaf = builder.maxLeafIndex();
    /// for (let i = minLeaf; i < maxLeaf; i++) {
    ///   const leaf = await client.getAccountLeaf(i, blockNumber);
    ///   builder.setLeaf(i, leaf);
    /// }
    /// ```
    #[wasm_bindgen(js_name = minLeafIndex)]
    pub fn min_leaf_index(&self) -> LeafIndex {
        self.tree.backend.get_min_leaf_index()
    }

    /// One past the last leaf index the path needs (exclusive): read the leaves `i` with
    /// `minLeafIndex() <= i < maxLeafIndex()`.
    ///
    /// # Example
    /// ```javascript
    /// const builder = new AccountLeafPathBuilder(leafIndex, height, blockNumber);
    /// const minLeaf = builder.minLeafIndex();
    /// const maxLeaf = builder.maxLeafIndex();
    /// for (let i = minLeaf; i < maxLeaf; i++) {
    ///   const leaf = await client.getAccountLeaf(i, blockNumber);
    ///   builder.setLeaf(i, leaf);
    /// }
    /// ```
    #[wasm_bindgen(js_name = maxLeafIndex)]
    pub fn max_leaf_index(&self) -> LeafIndex {
        self.tree.backend.get_max_leaf_index()
    }

    /// Sets the tree root value.
    ///
    /// # Arguments
    /// * `root` - The SCALE-encoded tree root, as a `Uint8Array` or a hex string (`0x`, `0X` or
    ///   no prefix)
    ///
    /// # Errors
    /// * `InvalidInput` if the root is not a `Uint8Array` or a hex string (a number or an array
    ///   is not coerced).
    /// * `DecodeFailed` if the root doesn't decode, or `TrailingBytes` if data follows it. The
    ///   root is checked here, when it is set, and the builder is unchanged by a failed call.
    ///
    /// # Example
    /// ```javascript
    /// const builder = new AccountLeafPathBuilder(leafIndex, height, blockNumber);
    /// const root = await client.getAccountTreeRoot(blockNumber);
    /// builder.setRoot(root);
    /// ```
    #[wasm_bindgen(js_name = setRoot)]
    pub fn set_root_js(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "BytesLike")] root: JsValue,
    ) -> Result<(), JsValue> {
        // Read from the typed array's contents, never through wasm-bindgen's `&[u8]` glue (see
        // `parse_uint8_array`), or decoded from hex, as `setLeaf` reads a leaf.
        Ok(self.set_root(&parse_bytes(&root)?)?)
    }

    /// Sets a leaf value at the specified index.
    ///
    /// # Arguments
    /// * `leafIndex` - The index of the leaf in the tree, a `bigint` from 0 to 2^64 - 1
    /// * `leaf` - The SCALE-encoded leaf value, as a `Uint8Array` or a hex string (`0x`, `0X` or no
    ///   prefix), or `null`/`undefined` to remove it
    ///
    /// # Errors
    /// * `InvalidInput` if `leafIndex` isn't a `bigint` from 0 to 2^64 - 1 (nothing is coerced
    ///   or wrapped: `-1n`, `0` and `"0"` all throw).
    /// * `InvalidInput` if the leaf is not a `Uint8Array`, a hex string, `null` or `undefined`
    ///   (a number or an array is not coerced).
    /// * `DecodeFailed` if the leaf data cannot be decoded, or `TrailingBytes` if data follows it.
    ///
    /// # Example
    /// ```javascript
    /// const builder = new AccountLeafPathBuilder(leafIndex, height, blockNumber);
    /// const leaf = await client.getAccountLeaf(0n, blockNumber);
    /// builder.setLeaf(0n, leaf);
    /// ```
    #[wasm_bindgen(js_name = setLeaf)]
    pub fn set_leaf(
        &mut self,
        #[wasm_bindgen(js_name = leafIndex, unchecked_param_type = "bigint")] leaf_index: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "BytesLike | null")] leaf: Option<JsValue>,
    ) -> Result<(), JsValue> {
        let leaf_index = parse_u64(&leaf_index, "leafIndex")?;
        let leaf = leaf.as_ref().map(parse_bytes).transpose()?;
        self.tree
            .backend
            .set_leaf(leaf_index, leaf.as_deref())
            // v0.1's text, with the `other error: ` of v0.1's error type.
            .map_err(|e| {
                WasmError::new(
                    e.code,
                    format!("Failed to set leaf: other error: {}", e.message),
                )
            })
            .map_err(JsValue::from)
    }

    /// Sets an inner node at the specified location index.
    ///
    /// The location index corresponds to the position in the array returned by `nodeLocations()`.
    ///
    /// # Arguments
    /// * `locationIndex` - The index in the `nodeLocations()` array, an integer `number`
    /// * `node` - The SCALE-encoded inner node, as a `Uint8Array` or a hex string (`0x`, `0X` or no
    ///   prefix), or `null`/`undefined` to remove it
    ///
    /// # Errors
    /// * `InvalidInput` if `locationIndex` isn't an integer `number` from 0 to 2^32 - 1, or is
    ///   not less than the length of `nodeLocations()`.
    /// * `InvalidInput` if the node is not a `Uint8Array`, a hex string, `null` or `undefined`
    ///   (a number or an array is not coerced).
    /// * `DecodeFailed` if the node data cannot be decoded, or `TrailingBytes` if data follows it.
    ///
    /// # Example
    /// ```javascript
    /// const builder = new AccountLeafPathBuilder(leafIndex, height, blockNumber);
    /// const nodeLocations = builder.nodeLocations();
    /// for (let i = 0; i < nodeLocations.length; i++) {
    ///   const node = await client.getAccountInnerNode(nodeLocations[i], blockNumber);
    ///   builder.setNodeAtIndex(i, node);
    /// }
    /// ```
    #[wasm_bindgen(js_name = setNodeAtIndex)]
    pub fn set_node_at_index(
        &mut self,
        #[wasm_bindgen(js_name = locationIndex, unchecked_param_type = "number")]
        location_index: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "BytesLike | null")] node: Option<JsValue>,
    ) -> Result<(), JsValue> {
        let location_index = parse_u32(&location_index, "locationIndex")? as usize;
        let node = node.as_ref().map(parse_bytes).transpose()?;
        self.tree
            .backend
            .set_node_at_index(location_index, node.as_deref())
            // v0.1's text, with the `other error: ` of v0.1's error type.
            .map_err(|e| {
                WasmError::new(
                    e.code,
                    format!("Failed to set node: other error: {}", e.message),
                )
            })
            .map_err(JsValue::from)
    }

    /// Builds the account leaf path with the root included.
    ///
    /// Constructs the complete curve tree path from the target leaf to the root, including the root
    /// value. This is used when generating zero-knowledge proofs about account states.
    ///
    /// # Errors
    /// * `InvalidInput` if the root isn't set, or the path can't be built from the leaves and
    ///   nodes set, for example when a node it needs is missing (`Failed to build account leaf
    ///   path and root: ...`).
    ///
    /// # Example
    /// ```javascript
    /// const builder = new AccountLeafPathBuilder(leafIndex, height, blockNumber);
    ///
    /// // Set all leaves
    /// const minLeaf = builder.minLeafIndex();
    /// const maxLeaf = builder.maxLeafIndex();
    /// for (let i = minLeaf; i < maxLeaf; i++) {
    ///   const leaf = await client.getAccountLeaf(i, blockNumber);
    ///   builder.setLeaf(i, leaf);
    /// }
    ///
    /// // Set all inner nodes
    /// const nodeLocations = builder.nodeLocations();
    /// for (let i = 0; i < nodeLocations.length; i++) {
    ///   const node = await client.getAccountInnerNode(nodeLocations[i], blockNumber);
    ///   builder.setNodeAtIndex(i, node);
    /// }
    ///
    /// // Set the root
    /// const root = await client.getAccountTreeRoot(blockNumber);
    /// builder.setRoot(root);
    ///
    /// // Build the complete path with root
    /// const pathAndRoot = builder.buildLeafPathWithRoot();
    /// ```
    #[wasm_bindgen(js_name = buildLeafPathWithRoot)]
    pub fn build_leaf_path_with_root(&mut self) -> Result<AccountLeafPathAndRoot, JsValue> {
        let path = self
            .tree
            .get_path_and_root(self.tree.backend.leaf_index, None)
            .map_err(|e| {
                WasmError::invalid_input(format!(
                    "Failed to build account leaf path and root: {}",
                    e
                ))
            })?;

        Ok(AccountLeafPathAndRoot { path })
    }
}

type FeeAccountLeafPathBuilderType = CurveTreeWithBackend<
    FEE_ACCOUNT_TREE_L,
    FEE_ACCOUNT_TREE_M,
    FeeAccountTreeConfig,
    LeafPathBuilder<FEE_ACCOUNT_TREE_L, FEE_ACCOUNT_TREE_M, FeeAccountTreeConfig>,
    WasmError,
>;

/// Fee account leaf path builder.
///
/// A utility for incrementally building curve tree paths for fee accounts in the fee account
/// curve tree. This builder helps you construct paths by querying on-chain data (leaves, inner
/// nodes, and roots) and assembling them into a complete `FeeAccountLeafPathAndRoot`, the path
/// `FeeAccountState.topupProof()` and `FeeAccountState.feePaymentProof()` take.
///
/// The workflow is identical to `AccountLeafPathBuilder` but operates on the fee account tree
/// instead of the account tree.
///
/// # Workflow
/// 1. Create a new builder with the target leaf index, tree height, and block number
/// 2. Get the list of node locations needed from `nodeLocations()`
/// 3. Query the blockchain for inner nodes at those locations
/// 4. Get the range of leaf indices needed from `minLeafIndex()` / `maxLeafIndex()`
/// 5. Query the blockchain for those leaves
/// 6. Query the blockchain for the tree root at the block number
/// 7. Set all the data using `setLeaf()`, `setNodeAtIndex()`, and `setRoot()`
/// 8. Build the final path with `buildLeafPathWithRoot()`
///
/// # Example
/// ```javascript
/// const feeAccountCurveTree = await client.getFeeAccountCurveTree();
/// const blockNumber = await feeAccountCurveTree.getLastBlockNumber();
/// if (blockNumber === null) throw new Error("the tree has no root yet");
/// const leafIndex = feeState.leafIndex();
/// const height = await client.getFeeAccountTreeHeight(blockNumber);
///
/// // Create the builder
/// const builder = new FeeAccountLeafPathBuilder(leafIndex, height, blockNumber);
///
/// // Query and set leaves
/// for (const i of builder.leafIndices()) {
///   builder.setLeaf(i, leafAt(i));
/// }
///
/// // Query and set inner nodes
/// const nodeLocations = builder.nodeLocations();
/// for (let i = 0; i < nodeLocations.length; i++) {
///   builder.setNodeAtIndex(i, nodeAt(nodeLocations[i]));
/// }
///
/// // Query and set root
/// builder.setRoot(rootAt(blockNumber));
///
/// // Build the path
/// const pathAndRoot = builder.buildLeafPathWithRoot();
/// ```
#[wasm_bindgen]
#[derive(Clone)]
pub struct FeeAccountLeafPathBuilder {
    pub(crate) tree: FeeAccountLeafPathBuilderType,
}

impl FeeAccountLeafPathBuilder {
    /// Sets the tree root, as `setRoot` does. For Rust callers.
    pub fn set_root(&mut self, root: &[u8]) -> WasmResult<()> {
        self.tree.backend.set_root(root)
    }
}

#[wasm_bindgen]
impl FeeAccountLeafPathBuilder {
    /// Creates a new fee account leaf path builder.
    ///
    /// # Arguments
    /// * `leafIndex` - The index of the target leaf in the tree, a `bigint` (typically from fee
    ///   state)
    /// * `height` - The height of the fee account tree at `blockNumber`: read it with
    ///   the client build's `getFeeAccountTreeHeight(blockNumber)`, or from the chain's
    ///   `confidentialAssets.feeAccountCurveTreeHeight` storage item at that block. The chain
    ///   grows the tree as it fills, so don't hard-code it.
    /// * `blockNumber` - The block number at which to build the path
    ///
    /// # Errors
    /// * `InvalidInput` if `leafIndex` isn't a `bigint` from 0 to 2^64 - 1 (nothing is coerced
    ///   or wrapped: `-1n`, `0` and `"0"` all throw), if `height` isn't an integer `number` from
    ///   0 to 255, or if `blockNumber` isn't an integer `number` from 0 to 2^32 - 1.
    #[wasm_bindgen(constructor)]
    pub fn new(
        #[wasm_bindgen(js_name = leafIndex, unchecked_param_type = "bigint")] leaf_index: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number")] height: JsValue,
        #[wasm_bindgen(js_name = blockNumber, unchecked_param_type = "number")]
        block_number: JsValue,
    ) -> Result<Self, JsValue> {
        let leaf_index = parse_u64(&leaf_index, "leafIndex")?;
        let height = parse_u8(&height, "height")?;
        let block_number = parse_u32(&block_number, "blockNumber")?;
        let backend = LeafPathBuilder::new(leaf_index, height, block_number)?;
        Ok(Self {
            tree: CurveTreeWithBackend::new_with_backend(backend).map_err(|e| {
                WasmError::internal(format!("Failed to create the leaf path builder: {}", e))
            })?,
        })
    }

    /// Returns the `L` parameter of the fee account tree: 64.
    pub fn l(&self) -> usize {
        FEE_ACCOUNT_TREE_L
    }

    /// Returns the `M` parameter of the fee account tree: 1.
    pub fn m(&self) -> usize {
        FEE_ACCOUNT_TREE_M
    }

    /// The SCALE-encoded locations of the inner nodes the path needs, to read from the chain and
    /// pass to `setNodeAtIndex` by their index in this array.
    #[wasm_bindgen(js_name = nodeLocations)]
    pub fn node_locations(&self) -> Vec<Uint8Array> {
        self.tree
            .backend
            .node_locations
            .iter()
            .map(|loc| loc.encode().as_slice().into())
            .collect()
    }

    /// The indices of the leaves the path needs: the target leaf and its siblings.
    #[wasm_bindgen(js_name = leafIndices)]
    pub fn leaf_indices(&self) -> Vec<LeafIndex> {
        self.tree.backend.leaf_indices.clone()
    }

    /// The first leaf index the path needs (inclusive). With `maxLeafIndex()`, which is
    /// exclusive, it gives the range of leaves to read.
    #[wasm_bindgen(js_name = minLeafIndex)]
    pub fn min_leaf_index(&self) -> LeafIndex {
        self.tree.backend.get_min_leaf_index()
    }

    /// One past the last leaf index the path needs (exclusive): read the leaves `i` with
    /// `minLeafIndex() <= i < maxLeafIndex()`.
    #[wasm_bindgen(js_name = maxLeafIndex)]
    pub fn max_leaf_index(&self) -> LeafIndex {
        self.tree.backend.get_max_leaf_index()
    }

    /// Sets the tree root value.
    ///
    /// # Arguments
    /// * `root` - The SCALE-encoded tree root, as a `Uint8Array` or a hex string (`0x`, `0X` or
    ///   no prefix)
    ///
    /// # Errors
    /// * `InvalidInput` if the root is not a `Uint8Array` or a hex string (a number or an array
    ///   is not coerced).
    /// * `DecodeFailed` if the root doesn't decode, or `TrailingBytes` if data follows it. The
    ///   root is checked here, when it is set, and the builder is unchanged by a failed call.
    #[wasm_bindgen(js_name = setRoot)]
    pub fn set_root_js(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "BytesLike")] root: JsValue,
    ) -> Result<(), JsValue> {
        Ok(self.set_root(&parse_bytes(&root)?)?)
    }

    /// Sets a leaf value at the specified index.
    ///
    /// # Arguments
    /// * `leafIndex` - The index of the leaf in the tree, a `bigint` from 0 to 2^64 - 1
    /// * `leaf` - The SCALE-encoded leaf value, as a `Uint8Array` or a hex string (`0x`, `0X` or no
    ///   prefix), or `null`/`undefined` to remove it
    ///
    /// # Errors
    /// * `InvalidInput` if `leafIndex` isn't a `bigint` from 0 to 2^64 - 1 (nothing is coerced
    ///   or wrapped: `-1n`, `0` and `"0"` all throw).
    /// * `InvalidInput` if the leaf is not a `Uint8Array`, a hex string, `null` or `undefined`
    ///   (a number or an array is not coerced).
    /// * `DecodeFailed` if the leaf data cannot be decoded, or `TrailingBytes` if data follows it.
    #[wasm_bindgen(js_name = setLeaf)]
    pub fn set_leaf(
        &mut self,
        #[wasm_bindgen(js_name = leafIndex, unchecked_param_type = "bigint")] leaf_index: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "BytesLike | null")] leaf: Option<JsValue>,
    ) -> Result<(), JsValue> {
        let leaf_index = parse_u64(&leaf_index, "leafIndex")?;
        let leaf = leaf.as_ref().map(parse_bytes).transpose()?;
        self.tree.backend.set_leaf(leaf_index, leaf.as_deref())?;
        Ok(())
    }

    /// Sets an inner node at the specified location index.
    ///
    /// The location index corresponds to the position in the array returned by `nodeLocations()`.
    ///
    /// # Arguments
    /// * `locationIndex` - The index in the `nodeLocations()` array, an integer `number`
    /// * `node` - The SCALE-encoded inner node, as a `Uint8Array` or a hex string (`0x`, `0X` or no
    ///   prefix), or `null`/`undefined` to remove it
    ///
    /// # Errors
    /// * `InvalidInput` if `locationIndex` isn't an integer `number` from 0 to 2^32 - 1, or is
    ///   not less than the length of `nodeLocations()`.
    /// * `InvalidInput` if the node is not a `Uint8Array`, a hex string, `null` or `undefined`
    ///   (a number or an array is not coerced).
    /// * `DecodeFailed` if the node data cannot be decoded, or `TrailingBytes` if data follows it.
    #[wasm_bindgen(js_name = setNodeAtIndex)]
    pub fn set_node_at_index(
        &mut self,
        #[wasm_bindgen(js_name = locationIndex, unchecked_param_type = "number")]
        location_index: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "BytesLike | null")] node: Option<JsValue>,
    ) -> Result<(), JsValue> {
        let location_index = parse_u32(&location_index, "locationIndex")? as usize;
        let node = node.as_ref().map(parse_bytes).transpose()?;
        self.tree
            .backend
            .set_node_at_index(location_index, node.as_deref())?;
        Ok(())
    }

    /// Builds the fee account leaf path with the root included.
    ///
    /// Constructs the complete curve tree path from the target leaf to the root, including the root
    /// value. This is used when generating zero-knowledge proofs about fee account states
    /// (`FeeAccountState.topupProof()`, `FeeAccountState.feePaymentProof()`).
    ///
    /// # Errors
    /// * `InvalidInput` if the root isn't set, or the path can't be built from the leaves and
    ///   nodes set, for example when a node it needs is missing (`Failed to build fee account leaf
    ///   path and root: ...`).
    #[wasm_bindgen(js_name = buildLeafPathWithRoot)]
    pub fn build_leaf_path_with_root(&mut self) -> Result<FeeAccountLeafPathAndRoot, JsValue> {
        let path = self
            .tree
            .get_path_and_root(self.tree.backend.leaf_index, None)
            .map_err(|e| {
                WasmError::invalid_input(format!(
                    "Failed to build fee account leaf path and root: {}",
                    e
                ))
            })?;

        Ok(FeeAccountLeafPathAndRoot { path })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `set_root` decodes the root once and the backend hands out that value; without one the
    /// backend's error is `InvalidInput`.
    #[test]
    fn builder_root_is_decoded_when_set() {
        type Builder = LeafPathBuilder<ASSET_TREE_L, ASSET_TREE_M, AssetTreeConfig>;
        let mut builder = Builder::new(0, 1, 1).unwrap();
        assert_eq!(
            builder.fetch_root(None).unwrap_err(),
            WasmError::invalid_input("Curve tree root not set in LeafPathBuilder")
        );
        let bad = builder.set_root(&[1, 2, 3]).unwrap_err();
        assert_eq!(bad.code, crate::ErrorCode::DecodeFailed);
        assert!(
            builder.root.is_none(),
            "a failed set_root leaves the builder unchanged"
        );

        let root = crate::test_support::TestLedger::new()
            .asset_tree()
            .fetch_root(None)
            .unwrap();
        builder.set_root(&root.encode()).unwrap();
        assert_eq!(builder.fetch_root(None).unwrap().encode(), root.encode());
    }

    /// `maxLeafIndex()` is exclusive, as documented and as every `i < max` loop reads it: the
    /// range covers all `L` leaves of the target's group. An inclusive maximum left the group's
    /// last leaf unfetched, so once the chain's tree held more than 63 leaves the built path
    /// differed from the chain's (found live, account tree at height 2).
    #[test]
    fn leaf_range_is_exclusive() {
        for (leaf, height) in [(0u64, 1u8), (0, 2), (70, 2), (63, 3)] {
            let (_, leaf_indices, (min, max)) =
                calculate_node_locations::<ACCOUNT_TREE_L>(leaf, height).unwrap();
            assert_eq!(leaf_indices.len(), ACCOUNT_TREE_L);
            assert_eq!(
                max - min,
                ACCOUNT_TREE_L as u64,
                "leaf {leaf} height {height}"
            );
            assert_eq!(Some(&min), leaf_indices.iter().min());
            assert_eq!(Some(max - 1), leaf_indices.iter().max().copied());
            assert!((min..max).contains(&leaf));
        }
    }

    /// A `FeeAccountLeafPathBuilder` filled from an in-memory fee tree builds that tree's own
    /// path, at height 1 and again after the tree grows to height 2.
    #[test]
    fn fee_leaf_path_builder_builds_the_tree_path_at_several_heights() {
        type Tree =
            CurveTreeWithBackend<FEE_ACCOUNT_TREE_L, FEE_ACCOUNT_TREE_M, FeeAccountTreeConfig>;
        fn build_and_compare(tree: &Tree, leaf_index: u64, height: u8) {
            let block_number = tree.get_block_number().expect("the tree's block");
            let backend = LeafPathBuilder::<
                FEE_ACCOUNT_TREE_L,
                FEE_ACCOUNT_TREE_M,
                FeeAccountTreeConfig,
            >::new(leaf_index, height, block_number)
            .unwrap();
            let mut builder = FeeAccountLeafPathBuilder {
                tree: CurveTreeWithBackend::new_with_backend(backend).unwrap(),
            };
            for index in builder.tree.backend.get_leaf_indices() {
                let leaf = tree
                    .backend
                    .get_leaf(index, None)
                    .expect("read a leaf")
                    .map(|leaf| leaf.encode());
                builder
                    .tree
                    .backend
                    .set_leaf(index, leaf.as_deref())
                    .expect("set a leaf");
            }
            for (k, location) in builder.tree.backend.get_locations().iter().enumerate() {
                let node = tree
                    .backend
                    .get_inner_node(*location, None)
                    .expect("read a node")
                    .map(|node| node.encode());
                builder
                    .tree
                    .backend
                    .set_node_at_index(k, node.as_deref())
                    .expect("set a node");
            }
            let root = tree.fetch_root(None).expect("the tree's root");
            builder.set_root(&root.encode()).unwrap();
            let built = builder.build_leaf_path_with_root().unwrap();
            let expected = tree.get_path_and_root(leaf_index, None).unwrap();
            assert_eq!(
                built.path.encode(),
                expected.encode(),
                "leaf {leaf_index} height {height}"
            );
        }

        let keys = crate::test_support::fixed_keys("fee-leaf-path-builder");
        let mut tree = Tree::new(1).unwrap();
        let insert = |tree: &mut Tree, counter: u64| {
            let (state, _) = keys
                .acct
                .fee_account_state(
                    polymesh_dart::FEE_ASSET_ID,
                    1000,
                    counter as u16,
                    &[7u8; 32],
                )
                .unwrap();
            let commitment = state.current_commitment().unwrap();
            tree.insert_leaf(commitment.as_leaf_value().unwrap())
                .unwrap()
        };
        assert_eq!(insert(&mut tree, 0), 0);
        build_and_compare(&tree, 0, 1);

        for counter in 1..=64 {
            insert(&mut tree, counter);
        }
        build_and_compare(&tree, 0, 2);
        build_and_compare(&tree, 64, 2);
    }
}
