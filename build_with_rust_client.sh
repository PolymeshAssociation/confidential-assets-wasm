#!/bin/bash
set -e

# The client's chain API is generated from the checked-in Polymesh v8.2.1 metadata
# (metadata/README.md), so no node is needed. To generate it from a running node instead, run
# `FEATURES=polymesh-client,download_metadata ./build_with_rust_client.sh`; the node is read from
# POLYMESH_NODE_URL (default ws://localhost:9944). `FEATURES=dev-helpers` adds the
# development-chain helpers (PolymeshClient.onboardSigner, onboardConfidentialRoles) the examples use.
FEATURES="${FEATURES:-polymesh-client}"

echo "Building WASM package with Rust client for web..."
wasm-pack build --release --target web --out-dir pkg-web --scope polymesh --features "$FEATURES"

echo "Building WASM package with Rust client for Node.js..."
wasm-pack build --release --target nodejs --out-dir pkg-node --scope polymesh --features "$FEATURES"

echo "Building WASM package with Rust client for bundlers..."
wasm-pack build --release --target bundler --out-dir pkg --scope polymesh --features "$FEATURES"

echo "Build complete!"
echo "- Web package: pkg-web/"
echo "- Node.js package: pkg-node/"
echo "- Bundler package: pkg/"
