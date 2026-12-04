#!/bin/bash
set -euo pipefail

. ./bin/utils.sh

header "Preparing frontend release for embedding into contract canister"
npm ci --include=optional

./bin/generate_candid.sh
./bin/generate_bindings.sh

header "Checking frontend sources for release"
# OXC raw transfer can fail to allocate its buffer on the Docker build host.
KNIP_DISABLE_RAW_TRANSFER=1 npm run release:check

FRONTEND_VITE_MODE="${FRONTEND_BUILD_MODE}"
FRONTEND_TSCONFIG="tsconfig.json"

echo "Using FRONTEND_BUILD_MODE=$FRONTEND_BUILD_MODE => FRONTEND_TSCONFIG=$FRONTEND_TSCONFIG, FRONTEND_VITE_MODE=$FRONTEND_VITE_MODE"

export PATH="$PWD/node_modules/.bin:$PATH"
pushd frontend
tsc -p "$FRONTEND_TSCONFIG" && NODE_ENV=production vite build --mode "$FRONTEND_VITE_MODE"
popd

export LOCKED=--locked
export CONTRACT_ASSETS_DIR="$PWD/release/frontend"

header "Generating wasm"
./bin/generate_wasm.sh
