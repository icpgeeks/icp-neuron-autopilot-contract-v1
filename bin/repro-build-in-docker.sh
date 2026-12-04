#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."

. ./bin/utils.sh

export DOCKER_DEFAULT_PLATFORM=linux/amd64

output_parent=target/release
output="$output_parent/reproducible"
lock="$output.lock"
mkdir -p "$output_parent"
if ! mkdir "$lock"; then
  echo "Another build is using $output" >&2
  exit 1
fi

work=''
image=''
container=''
started_lima=false
instance=docker
cleanup() {
  local result=$?
  trap - EXIT
  if [[ -n "$container" ]]; then
    docker rm -f "$container" >/dev/null 2>&1 || true
  fi
  if [[ -n "$image" ]]; then
    docker image rm "$image" >/dev/null 2>&1 || true
  fi
  if "$started_lima"; then
    limactl stop "$instance" || true
  fi
  if [[ -n "$work" ]]; then
    if [[ -d "$work/previous" && ! -e "$output" ]] && ! mv "$work/previous" "$output"; then
      echo "Previous release is still available at $work/previous" >&2
      result=1
    else
      rm -rf "$work"
    fi
  fi
  rmdir "$lock"
  exit "$result"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

# Stage all outputs on the destination filesystem before replacing the release.
if [[ -L "$output" || ( -e "$output" && ! -d "$output" ) ]]; then
  echo "Release destination must be an ordinary directory: $output" >&2
  exit 1
fi
work="$(mktemp -d "$output_parent/reprocanister.XXXXXXXX")"
mkdir "$work/output"

if [[ "$OSTYPE" == darwin* ]]; then
  if ! command -v limactl >/dev/null 2>&1; then
    echo "Lima is not available. Please install it: https://github.com/lima-vm/lima" >&2
    exit 1
  fi
  status="$(limactl list | awk -v instance="$instance" '$1 == instance {print $2}')"
  case "$status" in
    Stopped)
      limactl start "$instance"
      started_lima=true
      ;;
    Running)
      ;;
    '')
      if [[ "$(uname -m)" == arm64 ]]; then
        limactl start "template://$instance" --vm-type=vz --rosetta
      else
        limactl start "template://$instance"
      fi
      started_lima=true
      ;;
    *)
      echo "Lima instance $instance is in an unexpected state: $status" >&2
      exit 1
      ;;
  esac
  docker_host="$(limactl list "$instance" --format 'unix://{{.Dir}}/sock/docker.sock')"
  export DOCKER_HOST="$docker_host"
fi

image="reprocanister:${work##*.}"
container="reprocanister-${work##*.}"
header "Building contract with Docker"
# Existing callers pass whitespace-separated flags through this variable.
read -r -a docker_args <<< "${ADDITIONAL_DOCKER_ARGS:-}"
docker build ${docker_args[@]+"${docker_args[@]}"} --progress=plain \
  --build-context "module=$PWD" -t "$image" .
docker create --name "$container" "$image" >/dev/null
docker cp "$container:/canister/release/contract.wasm" "$work/output"
docker cp "$container:/canister/backend/api/can.did" "$work/output"
docker cp "$container:/canister/release/candid-metadata.json" "$work/output"
docker cp "$container:/canister/release/frontend" "$work/output"

wasm="$work/output/contract.wasm"
hash="$(sha256sum < "$wasm")"
size="$(wc -c < "$wasm" | tr -d '[:space:]')"

if [[ -d "$output" ]]; then
  mv "$output" "$work/previous"
fi
mv "$work/output" "$output"
printf 'Built wasm hash and size:\n%s %s %s\n' "$output/contract.wasm" "${hash%% *}" "$size"
