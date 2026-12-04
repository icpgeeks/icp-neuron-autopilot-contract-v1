#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

. ./bin/utils.sh

# Install the pinned toolchain's optional tools with: rustup component add clippy rustfmt
check_assets=''
factory_stubs=()
cleanup() {
    if [[ ${#factory_stubs[@]} -gt 0 ]]; then
        rm -f -- "${factory_stubs[@]}"
    fi
    if [[ -n "$check_assets" ]]; then
        rmdir "$check_assets"
    fi
}
trap cleanup EXIT

if [[ -z "${CONTRACT_ASSETS_DIR:-}" ]]; then
    # The canister embeds this directory at compile time. Backend unit tests
    # do not initialize the embedded frontend.
    check_assets="$(mktemp -d "${TMPDIR:-/tmp}/icp-neuron-autopilot-backend.XXXXXX")"
    export CONTRACT_ASSETS_DIR="$check_assets"
fi

# Rustfmt follows both generated Factory modules even on a standard checkout.
mkdir -p generated
for stub in generated/factory_local.rs generated/factory_test.rs; do
    if [[ ! -e "$stub" && ! -L "$stub" ]]; then
        (set -o noclobber; printf '// Temporary Factory stub\n' > "$stub")
        factory_stubs+=("$stub")
    fi
done

header "Cargo fmt"
cargo fmt --all

header "Cargo check"
cargo check --locked

header "Cargo clippy"
cargo clippy --locked

header "Cargo test"
cargo test --locked --lib

header "Generate Candid"
./bin/generate_candid.sh
