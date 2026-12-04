#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

staging="$(mktemp -d "${TMPDIR:-/tmp}/autopilot-bindings.XXXXXX")"
trap 'rm -rf "$staging"' EXIT

# Bindgen uses the input basename for the declaration names.
cp backend/api/can.did "$staging/contract.did"
./node_modules/.bin/icp-bindgen --did-file "$staging/contract.did" \
    --out-dir "$staging/bindings" --actor-disabled --declarations-flat

output=src/declarations/contract
mkdir -p "$output"
cp "$staging/contract.did" "$output/contract.did"
# Use the IDL namespace supplied by the caller.
sed -e "/^import { IDL } from '@icp-sdk\/core\/candid';$/d" -e 's/[[:blank:]]*$//' \
    "$staging/bindings/contract.did.js" > "$output/contract.did.js"
sed 's/[[:blank:]]*$//' "$staging/bindings/contract.did.d.ts" > "$output/contract.did.d.ts"
