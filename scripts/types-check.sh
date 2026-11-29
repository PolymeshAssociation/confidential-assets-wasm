#!/usr/bin/env bash
# `npm run types-check`: type-checks the built packages' .d.ts with scripts/types-check.ts (against
# pkg-node/, from ./build.sh) and scripts/types-check-client.ts (against pkg-node-client/, from
# `npm run build:node:client`). Each file is compiled with `tsc --noEmit`, never run.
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

tsc --noEmit -p scripts/tsconfig.types-check.json
if ! tsc --noEmit -p scripts/tsconfig.types-check-client.json; then
    echo "types-check: the client check failed. TS2578 errors (unused '@ts-expect-error') can mean" \
        "pkg-node-client/ is older than the source: run npm run build:node:client and try again." >&2
    exit 1
fi
