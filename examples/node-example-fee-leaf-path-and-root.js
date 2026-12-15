// Node.js example: build a path to a leaf of the fee account curve tree from individual chain
// reads, and check it against the path PolymeshClient reads in one call.
// Run with: node examples/node-example-fee-leaf-path-and-root.js

Object.assign(global, { WebSocket: require('ws') });

// The Node.js build with PolymeshClient: `npm run build:node:client`.
const {
    PolymeshClient,
    FeeAccountLeafPathBuilder
} = require('../pkg-node-client/polymesh_dart_wasm.js');

console.log('=== Polymesh DART WASM Node.js Example ===\n');

async function main() {
    const client = await PolymeshClient.connect("ws://localhost:9944");
    console.log('   ✓ Connected to Polymesh node');
    console.log('   Client:', client);
    console.log('');

    // Get the fee account curve tree.
    console.log('Getting fee account curve tree...');
    const feeAccountCurveTree = await client.getFeeAccountCurveTree();
    console.log('   ✓ Retrieved fee account curve tree');
    console.log('   Fee Account Curve Tree:', feeAccountCurveTree);
    console.log('');

    const leaf = 0n;
    console.log('Get the path to the fee account leaf: ', leaf);
    const feeLeafPathAndRoot = await feeAccountCurveTree.getLeafPathAndRoot(leaf);
    const blockNumber = feeLeafPathAndRoot.rootBlock();

    // Test fee account leaf path builder
    // The chain grows the tree as it fills: read its height at the same block.
    const height = await client.getFeeAccountTreeHeight(blockNumber);
    console.log('   Tree height at block', blockNumber, ':', height);
    const feeLeafPathBuilder = new FeeAccountLeafPathBuilder(leaf, height, blockNumber);
    console.log('   ✓ Created fee account leaf path builder: ', feeLeafPathBuilder);

    // Query the chain for the required leaves.
    const minLeafIndex = feeLeafPathBuilder.minLeafIndex();
    const maxLeafIndex = feeLeafPathBuilder.maxLeafIndex();
    console.log(`   Need leaves in range [${minLeafIndex}, ${maxLeafIndex})`); // the maximum is exclusive
    for (let index = minLeafIndex; index < maxLeafIndex; index++) {
        const leaf = await client.getFeeAccountLeaf(index, blockNumber);
        console.log(`   got leaf: ${index} => ${leaf}`);
        // Add the leaf to the path builder.
        feeLeafPathBuilder.setLeaf(index, leaf);
    }

    // Query the chain for the required inner nodes.
    const nodeLocations = feeLeafPathBuilder.nodeLocations();
    for (let i = 0; i < nodeLocations.length; i++) {
        const location = nodeLocations[i];
        console.log(`   node ${i} at location ${location}`);
        const node = await client.getFeeAccountInnerNode(location, blockNumber);
        console.log(`      got node: ${node}`);
        // Add the node to the path builder.
        feeLeafPathBuilder.setNodeAtIndex(i, node);
    }

    // Query the chain for the fee account tree root.
    console.log('Getting fee account tree root at block number ', blockNumber, '...');
    const feeTreeRoot = await client.getFeeAccountTreeRoot(blockNumber);
    console.log('   ✓ Retrieved fee account tree root: ', feeTreeRoot);
    console.log('');
    // Add the root to the path builder.
    feeLeafPathBuilder.setRoot(feeTreeRoot);
    console.log('   ✓ Set fee account tree root in builder');

    // Build the path with root.
    console.log('Building the fee account leaf path with root...');
    const builtLeafPathAndRoot = feeLeafPathBuilder.buildLeafPathWithRoot();
    console.log('   ✓ Built fee account leaf path with root');

    // Check that the built path matches the retrieved path.
    console.log('Checking that the built path matches the retrieved path...');
    if (builtLeafPathAndRoot.toHex() !== feeLeafPathAndRoot.toHex()) {
        throw new Error('Built path does not match retrieved path');
    }
    console.log('   ✓ Built path matches retrieved path');

    console.log('=== Example Complete ===');
    process.exit(0);
}

main().catch((e) => {
    console.error('   ✗ Error:', e);
    process.exit(1);
});
