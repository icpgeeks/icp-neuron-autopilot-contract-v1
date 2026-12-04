#!/bin/bash
set -euo pipefail

. ./bin/utils.sh

header "Building wasm"

PACKAGE="contract_canister_impl"

. ./bin/os_deps.sh
node bin/prepare_frontend_assets.mjs prepare "${CONTRACT_ASSETS_DIR:?Frontend output directory is required}"
cargo build --target wasm32-unknown-unknown --release --package "$PACKAGE" ${LOCKED:-}

RELEASE_DIR=target/wasm32-unknown-unknown/release
RELEASE_FILE_PREFIX="$RELEASE_DIR/$PACKAGE"

header "Optimising wasm"

# Install the version used by the release build with: cargo install ic-wasm@0.9.11
ic-wasm "$RELEASE_FILE_PREFIX".wasm -o "${RELEASE_FILE_PREFIX}"-shrink.wasm shrink
ic-wasm "$RELEASE_FILE_PREFIX"-shrink.wasm -o "${RELEASE_FILE_PREFIX}"-opt.wasm optimize O1

mkdir -p release
metadata_command=(ic-wasm "${RELEASE_FILE_PREFIX}"-opt.wasm
  -o release/contract.wasm metadata candid:service
  --file backend/api/can.did --visibility public)
"${metadata_command[@]}"
node bin/inspect_release_wasm.mjs release/contract.wasm backend/api/can.did \
  release/candid-metadata.json "${metadata_command[@]}"
