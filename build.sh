#!/bin/bash
# Builds the web, Node.js and bundler packages (pkg-web/, pkg-node/, pkg/) with the default
# features. Any arguments are passed on to cargo, so `./build.sh --locked` builds from Cargo.lock
# exactly, as CI and the release do.
set -e

echo "Building WASM package for web..."
wasm-pack build --release --target web --out-dir pkg-web --scope polymesh -- "$@"

echo "Building WASM package for Node.js..."
wasm-pack build --release --target nodejs --out-dir pkg-node --scope polymesh -- "$@"

echo "Building WASM package for bundlers..."
wasm-pack build --release --target bundler --out-dir pkg --scope polymesh -- "$@"

echo "Build complete!"
echo "- Web package: pkg-web/"
echo "- Node.js package: pkg-node/"
echo "- Bundler package: pkg/"
