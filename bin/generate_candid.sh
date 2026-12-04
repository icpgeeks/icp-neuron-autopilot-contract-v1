#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

candid_file=$(mktemp backend/api/can.did.XXXXXX)
trap 'rm -f "$candid_file"' EXIT
cargo run --locked --package contract_canister_candid > "$candid_file"
mv "$candid_file" backend/api/can.did
