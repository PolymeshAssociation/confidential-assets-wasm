#!/usr/bin/env bash
# `npm run types-check`: type-checks the built packages' .d.ts with scripts/types-check.ts (against
# pkg-node/, from ./build.sh) and scripts/types-check-client.ts (against pkg-node-client/, from
# `npm run build:node:client`). Each file is compiled with `tsc --noEmit`, never run. Before
# that, both .d.ts files are checked for snake_case parameter names.
#
# Without a build tsc reports TS2307 (module not found) and then one TS2578 (unused
# `@ts-expect-error`) per check, so this fails first with one line that names the build to run.
set -euo pipefail
cd "$(dirname "$0")/.."

need() {
    if [ ! -f "$1/polymesh_dart_wasm.d.ts" ]; then
        echo "types-check: $1/ has no build. Run $2 first." >&2
        exit 1
    fi
}
need pkg-node "./build.sh"
need pkg-node-client "npm run build:node:client"
if ! grep -q '^export class PolymeshClient\b' pkg-node-client/polymesh_dart_wasm.d.ts; then
    echo "types-check: pkg-node-client/ isn't a polymesh-client build. Run npm run build:node:client first." >&2
    exit 1
fi

# JS names are camelCase, parameters included: a snake_case Rust parameter of an exported function
# needs `#[wasm_bindgen(js_name = camelCase)]`, or the .d.ts shows the Rust name. A signature line
# is any line that isn't a doc comment (` * `); a parameter follows its `(` or `, `.
for dir in pkg-node pkg-node-client; do
    if grep -nE '^[^*/]*[(,] ?[a-z][A-Za-z0-9]*_[A-Za-z0-9_]*\??: ' "$dir/polymesh_dart_wasm.d.ts" >&2; then
        echo "types-check: $dir/polymesh_dart_wasm.d.ts has snake_case parameter names (above):" \
            "give each Rust parameter a camelCase #[wasm_bindgen(js_name = ...)]." >&2
        exit 1
    fi
done

tsc --noEmit -p scripts/tsconfig.types-check.json
if ! tsc --noEmit -p scripts/tsconfig.types-check-client.json; then
    echo "types-check: the client check failed. TS2578 errors (unused '@ts-expect-error') can mean" \
        "pkg-node-client/ is older than the source: run npm run build:node:client and try again." >&2
    exit 1
fi
