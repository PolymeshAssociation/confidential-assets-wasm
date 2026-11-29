use crate::convert::{parse_bytes, parse_u32, parse_u8};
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

use crate::Error;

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
    /// Gets the block number at which this root was generated.
    ///
    /// The block number indicates at which blockchain state the curve tree root was calculated.
    /// This is important for ensuring proofs are verified against the correct historical state.
    ///
    /// # Returns
    /// The block number as a `u32`.
    ///
    /// # Errors
    /// * Throws an error if the block number cannot be extracted from the path.
    ///
    /// # Example
    /// ```javascript
    /// const accountCurveTree = await client.getAccountCurveTree();
    /// const pathAndRoot = await accountCurveTree.getLeafPathAndRoot(leafIndex);
    /// const blockNumber = pathAndRoot.getBlockNumber();
    /// console.log(`Root calculated at block ${blockNumber}`);
    /// ```
    #[wasm_bindgen(js_name = getBlockNumber)]
    pub fn get_block_number(&self) -> Result<u32, JsValue> {
        self.path
            .get_block_number()
            .map_err(|e| WasmError::decode_failed(format!("Failed to get block number: {}", e)))
            .map_err(JsValue::from)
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
    /// Extracts the asset tree root from the path and root.
    ///
    /// The root represents the commitment to all asset states in the tree at a specific block.
    ///
    /// # Returns
    /// An `AssetTreeRoot` instance.
    ///
    /// # Errors
    /// * Throws an error if the root cannot be extracted from the path.
    ///
    /// # Example
    /// ```javascript
    /// const assetCurveTree = await client.getAssetCurveTree();
    /// const pathAndRoot = await assetCurveTree.getLeafPathAndRoot(assetState.leafIndex());
    /// const root = pathAndRoot.getRoot();
    /// ```
    #[wasm_bindgen(js_name = getRoot)]
    pub fn get_root(&self) -> Result<AssetTreeRoot, JsValue> {
        let root = self.path.root().map_err(|e| {
            WasmError::decode_failed(format!("Failed to get asset tree root: {}", e))
        })?;
        Ok(AssetTreeRoot { root })
    }

    /// Gets the block number at which this root was generated.
    ///
    /// The block number indicates at which blockchain state the curve tree root was calculated.
    /// This is critical for settlement proofs as they must reference a specific block state.
    ///
    /// # Returns
    /// The block number as a `u32`.
    ///
    /// # Errors
    /// * Throws an error if the block number cannot be extracted from the path.
    ///
    /// # Example
    /// ```javascript
    /// const assetCurveTree = await client.getAssetCurveTree();
    /// const pathAndRoot = await assetCurveTree.getLeafPathAndRoot(assetState.leafIndex());
    /// const blockNumber = pathAndRoot.getBlockNumber();
    /// console.log(`Asset root at block ${blockNumber}`);
    /// ```
    #[wasm_bindgen(js_name = getBlockNumber)]
    pub fn get_block_number(&self) -> Result<u32, JsValue> {
        self.path
            .get_block_number()
            .map_err(|e| WasmError::decode_failed(format!("Failed to get block number: {}", e)))
            .map_err(JsValue::from)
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
/// `LeafPathBuilder` is a generic helper that manages the collection of tree data (leaves, inner nodes,
/// and the root) needed to construct a complete path from a target leaf to the root. It automatically
/// calculates which tree nodes and leaves are necessary for the path based on the target leaf index
/// and tree height, then stores them in memory for later retrieval and path construction.
///
/// # Type Parameters
/// * `L` - The branching factor (arity) of the curve tree. Determines how many children each node can have.
///   For example, `ASSET_TREE_L = 4` means each node has up to 4 children.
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
    pub root: Option<Vec<u8>>,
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
    /// a path from the target leaf to the root, and sets up the internal data structures to store them.
    ///
    /// # Arguments
    /// * `leaf_index` - The `LeafIndex` of the target leaf in the tree. This is the leaf for which
    ///   the path will be constructed. Typically obtained from an asset or account state.
    /// * `height` - The `NodeLevel` representing the height of the tree (number of levels from leaf to root).
    ///   Read it from the chain (`PolymeshClient.getAccountTreeHeight` / `getAssetTreeHeight`).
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
    /// These are all the sibling leaves along the path to the target leaf, plus the target leaf itself.
    /// All these leaves must be fetched from the blockchain and populated using `set_leaf()`.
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
    /// * `root` - A byte slice containing the SCALE-encoded tree root value retrieved from the blockchain.
    ///   This should be the root at the same block number specified during builder construction.
    ///
    /// # Side Effects
    /// Stores an internal clone of the provided root bytes for later use during path construction.
    /// The root is decoded first, and nothing is stored if that fails.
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
        decode_exact::<CompressedCurveTreeRoot<L, M, C>>(root, "curve tree root")?;
        self.root = Some(root.to_vec());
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
    /// rather than its index. This method decodes the provided SCALE-encoded node bytes and stores it.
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

    /// Batch stores multiple leaves and nodes at once.
    ///
    /// This is a convenience method for populating the builder with all required leaves and nodes
    /// in a single call. The leaves and nodes are expected to be in the same order as returned
    /// by `get_leaf_indices()` and `get_locations()` respectively.
    ///
    /// # Arguments
    /// * `leaves` - SCALE-encoded leaf values, in the same order as
    ///   `get_leaf_indices()`. Each value will be decoded and stored at the corresponding index.
    /// * `nodes` - SCALE-encoded inner nodes, in the same order as
    ///   `get_locations()`. Each value will be decoded and stored at the corresponding location.
    ///
    /// # Returns
    /// `Ok(())` if all leaves and nodes were successfully decoded and stored.
    ///
    /// # Errors
    /// * As for `set_leaf()` and `set_node()` if any leaf or node doesn't decode.
    /// * `InvalidInput` if there are more leaves than `get_leaf_indices()` or more nodes than
    ///   `get_locations()`.
    ///
    /// Errors are returned on the first failure encountered during iteration.
    ///
    /// # Example (Rust)
    /// ```rust, ignore
    /// let mut builder = LeafPathBuilder::new(leaf_index, height, block_number);
    ///
    /// // Fetch all leaves
    /// let leaf_indices = builder.get_leaf_indices();
    /// let mut leaves = Vec::new();
    /// for &idx in &leaf_indices {
    ///     leaves.push(/* fetch and encode leaf */);
    /// }
    ///
    /// // Fetch all nodes
    /// let locations = builder.get_locations();
    /// let mut nodes = Vec::new();
    /// for location in &locations {
    ///     nodes.push(/* fetch and encode node */);
    /// }
    ///
    /// // Set them all at once
    /// builder.set_leaves_and_nodes(&leaves, &nodes)?;
    /// ```
    pub fn set_leaves_and_nodes(&mut self, leaves: &[&[u8]], nodes: &[&[u8]]) -> WasmResult<()> {
        for (idx, leaf) in leaves.iter().enumerate() {
            let leaf_index = *self.leaf_indices.get(idx).ok_or_else(|| {
                WasmError::invalid_input(format!(
                    "Leaf index {} out of bounds (max {})",
                    idx,
                    self.leaf_indices.len()
                ))
            })?;
            self.set_leaf(leaf_index, Some(leaf))?;
        }
        for (idx, node) in nodes.iter().enumerate() {
            self.set_node_at_index(idx, Some(node))?;
        }
        Ok(())
    }
}

impl<const L: usize, const M: usize, C: CurveTreeConfig> CurveTreeBackend<L, M, C>
    for LeafPathBuilder<L, M, C>
{
    type Error = crate::Error;
    type Updater = DefaultCurveTreeUpdater<L, M, C>;

    fn new(_height: NodeLevel) -> Result<Self, Self::Error> {
        Err(crate::Error::other(
            "LeafPathBuilder does not support new()",
        ))
    }

    fn parameters(
        &self,
    ) -> &SelRerandProofParametersNew<C::P0, C::P1, C::DLogParams0, C::DLogParams1> {
        C::parameters()
    }

    fn get_block_number(&self) -> Result<BlockNumber, Self::Error> {
        Ok(self.block_number)
    }

    fn fetch_root(
        &self,
        _block_number: Option<BlockNumber>,
    ) -> Result<CompressedCurveTreeRoot<L, M, C>, Self::Error> {
        if let Some(root) = &self.root {
            let decoded_root =
                decode_exact_with(root, |e| format!("Failed to decode curve tree root: {}", e))
                    .map_err(|e| crate::Error::other(&e.message))?;
            Ok(decoded_root)
        } else {
            Err(crate::Error::other(
                "Curve tree root not set in LeafPathBuilder",
            ))
        }
    }

    fn height(&self, _block_number: Option<BlockNumber>) -> Result<NodeLevel, Error> {
        Ok(self.height)
    }

    fn allocate_leaf_index(&mut self) -> LeafIndex {
        Default::default()
    }

    fn get_leaf(
        &self,
        leaf_index: LeafIndex,
        _block_number: Option<BlockNumber>,
    ) -> Result<Option<CompressedLeafValue<C>>, Error> {
        Ok(self.leaves.get(&leaf_index).copied())
    }

    fn leaf_count(&self) -> LeafIndex {
        self.leaf_index
    }

    fn get_inner_node(
        &self,
        location: NodeLocation<L>,
        _block_number: Option<BlockNumber>,
    ) -> Result<Option<CompressedInner<M, C>>, Error> {
        Ok(self.nodes.get(&location).cloned())
    }
}

type AssetLeafPathBuilderType = CurveTreeWithBackend<
    ASSET_TREE_L,
    ASSET_TREE_M,
    AssetTreeConfig,
    LeafPathBuilder<ASSET_TREE_L, ASSET_TREE_M, AssetTreeConfig>,
    Error,
>;

/// Asset leaf path builder.
///
/// A utility for incrementally building curve tree paths for assets in the asset curve tree.
/// This builder helps you construct paths by querying on-chain data (leaves, inner nodes, and roots)
/// and assembling them into a complete path structure.
///
/// # Workflow
/// 1. Create a new builder with the target leaf index, tree height, and block number
/// 2. Get the list of node locations needed from `getNodeLocations()`
/// 3. Query the blockchain for inner nodes at those locations
/// 4. Get the range of leaf indices needed from `getMinLeafIndex()` / `getMaxLeafIndex()`
/// 5. Query the blockchain for those leaves
/// 6. Query the blockchain for the tree root at the block number
/// 7. Set all the data using `setLeaf()`, `setNodeAtIndex()`, and `setRoot()`
/// 8. Build the final path with `buildLeafPath()` or `buildLeafPathWithRoot()`
///
/// # Example
/// ```javascript
/// const assetCurveTree = await client.getAssetCurveTree();
/// const blockNumber = await assetCurveTree.getLastBlockNumber();
/// const leafIndex = assetState.leafIndex();
///
/// // Create the builder
/// const height = await client.getAssetTreeHeight(blockNumber);
/// const builder = new AssetLeafPathBuilder(leafIndex, height, blockNumber);
///
/// // Query and set leaves
/// const minLeaf = builder.getMinLeafIndex();
/// const maxLeaf = builder.getMaxLeafIndex();
/// for (let i = minLeaf; i < maxLeaf; i++) {
///   const leaf = await client.getAssetLeaf(i, blockNumber);
///   builder.setLeaf(i, leaf);
/// }
///
/// // Query and set inner nodes
/// const nodeLocations = builder.getNodeLocations();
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
    pub fn set_root(&mut self, root: &[u8]) -> Result<(), JsValue> {
        self.tree.backend.set_root(root).map_err(JsValue::from)
    }
}

#[wasm_bindgen]
impl AssetLeafPathBuilder {
    /// Creates a new asset leaf path builder.
    ///
    /// # Arguments
    /// * `leaf_index` - The index of the target leaf in the tree (typically from `assetState.leafIndex()`)
    /// * `height` - The height of the tree at `block_number`: read it with
    ///   `PolymeshClient.getAssetTreeHeight(blockNumber)`. The chain grows the tree as it fills (a Polymesh
    ///   v8.2.1 chain starts at 1), so don't hard-code it.
    /// * `block_number` - The block number at which to build the path
    ///
    /// # Returns
    /// A new `AssetLeafPathBuilder` instance ready to collect tree data.
    ///
    /// # Example
    /// ```javascript
    /// const assetCurveTree = await client.getAssetCurveTree();
    /// const blockNumber = await assetCurveTree.getLastBlockNumber();
    /// const leafIndex = assetState.leafIndex();
    /// const builder = new AssetLeafPathBuilder(leafIndex, height, blockNumber);
    /// ```
    #[wasm_bindgen(constructor)]
    pub fn new(
        leaf_index: LeafIndex,
        #[wasm_bindgen(unchecked_param_type = "number")] height: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number")] block_number: JsValue,
    ) -> Result<Self, JsValue> {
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
    /// This represents the branching factor (arity) of the tree - how many children each node has.
    ///
    /// # Returns
    /// The tree arity as a number (typically 4 for asset trees).
    ///
    /// # Example
    /// ```javascript
    /// const builder = new AssetLeafPathBuilder(leafIndex, height, blockNumber);
    /// console.log(`Tree arity: ${builder.getL()}`); // 4
    /// ```
    #[wasm_bindgen(js_name = getL)]
    pub fn get_l(&self) -> usize {
        ASSET_TREE_L
    }

    /// Returns the `M` parameter of the asset tree.
    ///
    /// This represents the maximum number of children stored in each compressed inner node.
    ///
    /// # Returns
    /// The compression parameter as a number.
    ///
    /// # Example
    /// ```javascript
    /// const builder = new AssetLeafPathBuilder(leafIndex, height, blockNumber);
    /// console.log(`Compression parameter: ${builder.getM()}`);
    /// ```
    #[wasm_bindgen(js_name = getM)]
    pub fn get_m(&self) -> usize {
        ASSET_TREE_M
    }

    /// Gets the list of inner node locations that need to be queried from the blockchain.
    ///
    /// Returns an array of SCALE-encoded node locations. These should be used to query
    /// the on-chain storage for inner nodes.
    ///
    /// # Returns
    /// An array of `Uint8Array` values, each representing a SCALE-encoded node location.
    ///
    /// # Example
    /// ```javascript
    /// const builder = new AssetLeafPathBuilder(leafIndex, height, blockNumber);
    /// const nodeLocations = builder.getNodeLocations();
    /// for (let i = 0; i < nodeLocations.length; i++) {
    ///   const node = await client.getAssetInnerNode(nodeLocations[i], blockNumber);
    ///   builder.setNodeAtIndex(i, node);
    /// }
    /// ```
    #[wasm_bindgen(js_name = getNodeLocations)]
    pub fn get_node_locations(&self) -> Vec<Uint8Array> {
        self.tree
            .backend
            .node_locations
            .iter()
            .map(|loc| loc.encode().as_slice().into())
            .collect()
    }

    /// Gets the list of leaf indices that need to be queried from the blockchain.
    ///
    /// Returns all sibling leaf indices along the path to the target leaf.
    ///
    /// # Returns
    /// An array of leaf indices (as numbers).
    ///
    /// # Example
    /// ```javascript
    /// const builder = new AssetLeafPathBuilder(leafIndex, height, blockNumber);
    /// const leafIndices = builder.getLeafIndices();
    /// for (const index of leafIndices) {
    ///   const leaf = await client.getAssetLeaf(index, blockNumber);
    ///   builder.setLeaf(index, leaf);
    /// }
    /// ```
    #[wasm_bindgen(js_name = getLeafIndices)]
    pub fn get_leaf_indices(&self) -> Vec<LeafIndex> {
        self.tree.backend.leaf_indices.clone()
    }

    /// Gets the minimum leaf index that needs to be queried.
    ///
    /// Combined with `getMaxLeafIndex()`, this defines a range of leaves to query.
    ///
    /// # Returns
    /// The minimum leaf index as a number.
    ///
    /// # Example
    /// ```javascript
    /// const builder = new AssetLeafPathBuilder(leafIndex, height, blockNumber);
    /// const minLeaf = builder.getMinLeafIndex();
    /// const maxLeaf = builder.getMaxLeafIndex();
    /// for (let i = minLeaf; i < maxLeaf; i++) {
    ///   const leaf = await client.getAssetLeaf(i, blockNumber);
    ///   builder.setLeaf(i, leaf);
    /// }
    /// ```
    #[wasm_bindgen(js_name = getMinLeafIndex)]
    pub fn get_min_leaf_index(&self) -> LeafIndex {
        self.tree.backend.get_min_leaf_index()
    }

    /// Gets the maximum leaf index that needs to be queried.
    ///
    /// Combined with `getMinLeafIndex()`, this defines a range of leaves to query.
    ///
    /// # Returns
    /// The maximum leaf index as a number (exclusive - use `i < maxLeaf` in loops).
    ///
    /// # Example
    /// ```javascript
    /// const builder = new AssetLeafPathBuilder(leafIndex, height, blockNumber);
    /// const minLeaf = builder.getMinLeafIndex();
    /// const maxLeaf = builder.getMaxLeafIndex();
    /// for (let i = minLeaf; i < maxLeaf; i++) {
    ///   const leaf = await client.getAssetLeaf(i, blockNumber);
    ///   builder.setLeaf(i, leaf);
    /// }
    /// ```
    #[wasm_bindgen(js_name = getMaxLeafIndex)]
    pub fn get_max_leaf_index(&self) -> LeafIndex {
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
        self.set_root(&parse_bytes(&root)?)
    }

    /// Sets a leaf value at the specified index.
    ///
    /// # Arguments
    /// * `leaf_index` - The index of the leaf in the tree
    /// * `leaf` - The SCALE-encoded leaf value, as a `Uint8Array` or a hex string (`0x`, `0X` or no
    ///   prefix), or `null`/`undefined` to remove it
    ///
    /// # Errors
    /// * `InvalidInput` if the leaf is not a `Uint8Array`, a hex string, `null` or `undefined`
    ///   (a number or an array is not coerced).
    /// * `DecodeFailed` if the leaf data cannot be decoded, or `TrailingBytes` if data follows it.
    ///
    /// # Example
    /// ```javascript
    /// const builder = new AssetLeafPathBuilder(leafIndex, height, blockNumber);
    /// const leaf = await client.getAssetLeaf(0, blockNumber);
    /// builder.setLeaf(0, leaf);
    /// ```
    #[wasm_bindgen(js_name = setLeaf)]
    pub fn set_leaf(
        &mut self,
        leaf_index: LeafIndex,
        #[wasm_bindgen(unchecked_optional_param_type = "BytesLike | null")] leaf: Option<JsValue>,
    ) -> Result<(), JsValue> {
        let leaf = leaf.as_ref().map(parse_bytes).transpose()?;
        self.tree
            .backend
            .set_leaf(leaf_index, leaf.as_deref())
            // v0.1's text, from the `Display` of `Error::Other`.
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
    /// The location index corresponds to the position in the array returned by `getNodeLocations()`.
    ///
    /// # Arguments
    /// * `location_index` - The index in the node locations array
    /// * `node` - The SCALE-encoded inner node, as a `Uint8Array` or a hex string (`0x`, `0X` or no
    ///   prefix), or `null`/`undefined` to remove it
    ///
    /// # Errors
    /// * Throws an error if the location index is out of bounds.
    /// * `InvalidInput` if the node is not a `Uint8Array`, a hex string, `null` or `undefined`
    ///   (a number or an array is not coerced).
    /// * `DecodeFailed` if the node data cannot be decoded, or `TrailingBytes` if data follows it.
    ///
    /// # Example
    /// ```javascript
    /// const builder = new AssetLeafPathBuilder(leafIndex, height, blockNumber);
    /// const nodeLocations = builder.getNodeLocations();
    /// for (let i = 0; i < nodeLocations.length; i++) {
    ///   const node = await client.getAssetInnerNode(nodeLocations[i], blockNumber);
    ///   builder.setNodeAtIndex(i, node);
    /// }
    /// ```
    #[wasm_bindgen(js_name = setNodeAtIndex)]
    pub fn set_node_at_index(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "number")] location_index: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "BytesLike | null")] node: Option<JsValue>,
    ) -> Result<(), JsValue> {
        let location_index = parse_u32(&location_index, "locationIndex")? as usize;
        let node = node.as_ref().map(parse_bytes).transpose()?;
        self.tree
            .backend
            .set_node_at_index(location_index, node.as_deref())
            // v0.1's text, from the `Display` of `Error::Other`.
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
    /// # Returns
    /// An `AssetLeafPath` instance containing the curve tree path.
    ///
    /// # Errors
    /// * Throws an error if required leaves or nodes have not been set.
    /// * Throws an error if the path cannot be constructed.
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
    /// Constructs the complete curve tree path from the target leaf to the root, including the root value.
    /// This is the most common method used as proofs typically require both the path and the root.
    ///
    /// # Returns
    /// An `AssetLeafPathAndRoot` instance containing both the curve tree path and the root.
    ///
    /// # Errors
    /// * Throws an error if required leaves, nodes, or root have not been set.
    /// * Throws an error if the path cannot be constructed.
    ///
    /// # Example
    /// ```javascript
    /// const builder = new AssetLeafPathBuilder(leafIndex, height, blockNumber);
    ///
    /// // Set all leaves
    /// const minLeaf = builder.getMinLeafIndex();
    /// const maxLeaf = builder.getMaxLeafIndex();
    /// for (let i = minLeaf; i < maxLeaf; i++) {
    ///   const leaf = await client.getAssetLeaf(i, blockNumber);
    ///   builder.setLeaf(i, leaf);
    /// }
    ///
    /// // Set all inner nodes
    /// const nodeLocations = builder.getNodeLocations();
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
    Error,
>;

/// Account leaf path builder.
///
/// A utility for incrementally building curve tree paths for accounts in the account curve tree.
/// This builder helps you construct paths by querying on-chain data (leaves, inner nodes, and roots)
/// and assembling them into a complete path structure.
///
/// The workflow is identical to `AssetLeafPathBuilder` but operates on the account tree instead of the asset tree.
/// Account paths are used when generating proofs related to account states (balance commitments, etc.).
///
/// # Workflow
/// 1. Create a new builder with the target leaf index, tree height, and block number
/// 2. Get the list of node locations needed from `getNodeLocations()`
/// 3. Query the blockchain for inner nodes at those locations
/// 4. Get the range of leaf indices needed from `getMinLeafIndex()` / `getMaxLeafIndex()`
/// 5. Query the blockchain for those leaves
/// 6. Query the blockchain for the tree root at the block number
/// 7. Set all the data using `setLeaf()`, `setNodeAtIndex()`, and `setRoot()`
/// 8. Build the final path with `buildLeafPathWithRoot()`
///
/// # Example
/// ```javascript
/// const accountCurveTree = await client.getAccountCurveTree();
/// const blockNumber = await accountCurveTree.getLastBlockNumber();
/// const leafIndex = accountState.leafIndex();
///
/// // Create the builder
/// const height = await client.getAccountTreeHeight(blockNumber);
/// const builder = new AccountLeafPathBuilder(leafIndex, height, blockNumber);
///
/// // Query and set leaves
/// const minLeaf = builder.getMinLeafIndex();
/// const maxLeaf = builder.getMaxLeafIndex();
/// for (let i = minLeaf; i < maxLeaf; i++) {
///   const leaf = await client.getAccountLeaf(i, blockNumber);
///   builder.setLeaf(i, leaf);
/// }
///
/// // Query and set inner nodes
/// const nodeLocations = builder.getNodeLocations();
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
    pub fn set_root(&mut self, root: &[u8]) -> Result<(), JsValue> {
        self.tree.backend.set_root(root).map_err(JsValue::from)
    }
}

#[wasm_bindgen]
impl AccountLeafPathBuilder {
    /// Creates a new account leaf path builder.
    ///
    /// # Arguments
    /// * `leaf_index` - The index of the target leaf in the tree (typically from account state)
    /// * `height` - The height of the tree at `block_number`: read it with
    ///   `PolymeshClient.getAccountTreeHeight(blockNumber)`. The chain grows the tree as it fills (a Polymesh
    ///   v8.2.1 chain starts at 1), so don't hard-code it.
    /// * `block_number` - The block number at which to build the path
    ///
    /// # Returns
    /// A new `AccountLeafPathBuilder` instance ready to collect tree data.
    ///
    /// # Example
    /// ```javascript
    /// const accountCurveTree = await client.getAccountCurveTree();
    /// const blockNumber = await accountCurveTree.getLastBlockNumber();
    /// const leafIndex = accountState.leafIndex();
    /// const builder = new AccountLeafPathBuilder(leafIndex, height, blockNumber);
    /// ```
    #[wasm_bindgen(constructor)]
    pub fn new(
        leaf_index: LeafIndex,
        #[wasm_bindgen(unchecked_param_type = "number")] height: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number")] block_number: JsValue,
    ) -> Result<Self, JsValue> {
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
    /// This represents the branching factor (arity) of the tree - how many children each node has.
    ///
    /// # Returns
    /// The tree arity as a number (typically 4 for account trees).
    ///
    /// # Example
    /// ```javascript
    /// const builder = new AccountLeafPathBuilder(leafIndex, height, blockNumber);
    /// console.log(`Tree arity: ${builder.getL()}`); // 4
    /// ```
    #[wasm_bindgen(js_name = getL)]
    pub fn get_l(&self) -> usize {
        ACCOUNT_TREE_L
    }

    /// Returns the `M` parameter of the account tree.
    ///
    /// This represents the maximum number of children stored in each compressed inner node.
    ///
    /// # Returns
    /// The compression parameter as a number.
    ///
    /// # Example
    /// ```javascript
    /// const builder = new AccountLeafPathBuilder(leafIndex, height, blockNumber);
    /// console.log(`Compression parameter: ${builder.getM()}`);
    /// ```
    #[wasm_bindgen(js_name = getM)]
    pub fn get_m(&self) -> usize {
        ACCOUNT_TREE_M
    }

    /// Gets the list of inner node locations that need to be queried from the blockchain.
    ///
    /// Returns an array of SCALE-encoded node locations. These should be used to query
    /// the on-chain storage for inner nodes.
    ///
    /// # Returns
    /// An array of `Uint8Array` values, each representing a SCALE-encoded node location.
    ///
    /// # Example
    /// ```javascript
    /// const builder = new AccountLeafPathBuilder(leafIndex, height, blockNumber);
    /// const nodeLocations = builder.getNodeLocations();
    /// for (let i = 0; i < nodeLocations.length; i++) {
    ///   const node = await client.getAccountInnerNode(nodeLocations[i], blockNumber);
    ///   builder.setNodeAtIndex(i, node);
    /// }
    /// ```
    #[wasm_bindgen(js_name = getNodeLocations)]
    pub fn get_node_locations(&self) -> Vec<Uint8Array> {
        self.tree
            .backend
            .node_locations
            .iter()
            .map(|loc| loc.encode().as_slice().into())
            .collect()
    }

    /// Gets the list of leaf indices that need to be queried from the blockchain.
    ///
    /// Returns all sibling leaf indices along the path to the target leaf.
    ///
    /// # Returns
    /// An array of leaf indices (as numbers).
    ///
    /// # Example
    /// ```javascript
    /// const builder = new AccountLeafPathBuilder(leafIndex, height, blockNumber);
    /// const leafIndices = builder.getLeafIndices();
    /// for (const index of leafIndices) {
    ///   const leaf = await client.getAccountLeaf(index, blockNumber);
    ///   builder.setLeaf(index, leaf);
    /// }
    /// ```
    #[wasm_bindgen(js_name = getLeafIndices)]
    pub fn get_leaf_indices(&self) -> Vec<LeafIndex> {
        self.tree.backend.leaf_indices.clone()
    }

    /// Gets the minimum leaf index that needs to be queried.
    ///
    /// Combined with `getMaxLeafIndex()`, this defines a range of leaves to query.
    ///
    /// # Returns
    /// The minimum leaf index as a number.
    ///
    /// # Example
    /// ```javascript
    /// const builder = new AccountLeafPathBuilder(leafIndex, height, blockNumber);
    /// const minLeaf = builder.getMinLeafIndex();
    /// const maxLeaf = builder.getMaxLeafIndex();
    /// for (let i = minLeaf; i < maxLeaf; i++) {
    ///   const leaf = await client.getAccountLeaf(i, blockNumber);
    ///   builder.setLeaf(i, leaf);
    /// }
    /// ```
    #[wasm_bindgen(js_name = getMinLeafIndex)]
    pub fn get_min_leaf_index(&self) -> LeafIndex {
        self.tree.backend.get_min_leaf_index()
    }

    /// Gets the maximum leaf index that needs to be queried.
    ///
    /// Combined with `getMinLeafIndex()`, this defines a range of leaves to query.
    ///
    /// # Returns
    /// The maximum leaf index as a number (exclusive - use `i < maxLeaf` in loops).
    ///
    /// # Example
    /// ```javascript
    /// const builder = new AccountLeafPathBuilder(leafIndex, height, blockNumber);
    /// const minLeaf = builder.getMinLeafIndex();
    /// const maxLeaf = builder.getMaxLeafIndex();
    /// for (let i = minLeaf; i < maxLeaf; i++) {
    ///   const leaf = await client.getAccountLeaf(i, blockNumber);
    ///   builder.setLeaf(i, leaf);
    /// }
    /// ```
    #[wasm_bindgen(js_name = getMaxLeafIndex)]
    pub fn get_max_leaf_index(&self) -> LeafIndex {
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
        self.set_root(&parse_bytes(&root)?)
    }

    /// Sets a leaf value at the specified index.
    ///
    /// # Arguments
    /// * `leaf_index` - The index of the leaf in the tree
    /// * `leaf` - The SCALE-encoded leaf value, as a `Uint8Array` or a hex string (`0x`, `0X` or no
    ///   prefix), or `null`/`undefined` to remove it
    ///
    /// # Errors
    /// * `InvalidInput` if the leaf is not a `Uint8Array`, a hex string, `null` or `undefined`
    ///   (a number or an array is not coerced).
    /// * `DecodeFailed` if the leaf data cannot be decoded, or `TrailingBytes` if data follows it.
    ///
    /// # Example
    /// ```javascript
    /// const builder = new AccountLeafPathBuilder(leafIndex, height, blockNumber);
    /// const leaf = await client.getAccountLeaf(0, blockNumber);
    /// builder.setLeaf(0, leaf);
    /// ```
    #[wasm_bindgen(js_name = setLeaf)]
    pub fn set_leaf(
        &mut self,
        leaf_index: LeafIndex,
        #[wasm_bindgen(unchecked_optional_param_type = "BytesLike | null")] leaf: Option<JsValue>,
    ) -> Result<(), JsValue> {
        let leaf = leaf.as_ref().map(parse_bytes).transpose()?;
        self.tree
            .backend
            .set_leaf(leaf_index, leaf.as_deref())
            // v0.1's text, from the `Display` of `Error::Other`.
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
    /// The location index corresponds to the position in the array returned by `getNodeLocations()`.
    ///
    /// # Arguments
    /// * `location_index` - The index in the node locations array
    /// * `node` - The SCALE-encoded inner node, as a `Uint8Array` or a hex string (`0x`, `0X` or no
    ///   prefix), or `null`/`undefined` to remove it
    ///
    /// # Errors
    /// * Throws an error if the location index is out of bounds.
    /// * `InvalidInput` if the node is not a `Uint8Array`, a hex string, `null` or `undefined`
    ///   (a number or an array is not coerced).
    /// * `DecodeFailed` if the node data cannot be decoded, or `TrailingBytes` if data follows it.
    ///
    /// # Example
    /// ```javascript
    /// const builder = new AccountLeafPathBuilder(leafIndex, height, blockNumber);
    /// const nodeLocations = builder.getNodeLocations();
    /// for (let i = 0; i < nodeLocations.length; i++) {
    ///   const node = await client.getAccountInnerNode(nodeLocations[i], blockNumber);
    ///   builder.setNodeAtIndex(i, node);
    /// }
    /// ```
    #[wasm_bindgen(js_name = setNodeAtIndex)]
    pub fn set_node_at_index(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "number")] location_index: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "BytesLike | null")] node: Option<JsValue>,
    ) -> Result<(), JsValue> {
        let location_index = parse_u32(&location_index, "locationIndex")? as usize;
        let node = node.as_ref().map(parse_bytes).transpose()?;
        self.tree
            .backend
            .set_node_at_index(location_index, node.as_deref())
            // v0.1's text, from the `Display` of `Error::Other`.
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
    /// Constructs the complete curve tree path from the target leaf to the root, including the root value.
    /// This is used when generating zero-knowledge proofs about account states.
    ///
    /// # Returns
    /// An `AccountLeafPathAndRoot` instance containing both the curve tree path and the root.
    ///
    /// # Errors
    /// * Throws an error if required leaves, nodes, or root have not been set.
    /// * Throws an error if the path cannot be constructed.
    ///
    /// # Example
    /// ```javascript
    /// const builder = new AccountLeafPathBuilder(leafIndex, height, blockNumber);
    ///
    /// // Set all leaves
    /// const minLeaf = builder.getMinLeafIndex();
    /// const maxLeaf = builder.getMaxLeafIndex();
    /// for (let i = minLeaf; i < maxLeaf; i++) {
    ///   const leaf = await client.getAccountLeaf(i, blockNumber);
    ///   builder.setLeaf(i, leaf);
    /// }
    ///
    /// // Set all inner nodes
    /// const nodeLocations = builder.getNodeLocations();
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

#[cfg(test)]
mod tests {
    use super::*;

    /// `getMaxLeafIndex()` is exclusive, as documented and as every `i < max` loop reads it: the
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
}
