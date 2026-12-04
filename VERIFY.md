# Verifying Releases

## Overview

Releases are built using a [reproducible build](https://docs.internetcomputer.org/building-apps/best-practices/reproducible-builds) script. The same script can be used to independently verify that the deployed canister contains the exact code published in the repository.

## Prerequisites

- Git, Bash, and `sha256sum`
- Docker with Buildx and support for `linux/amd64` builds
- [Lima](https://docs.internetcomputer.org/building-apps/best-practices/reproducible-builds#build-environments-using-docker) (if you are using macOS)
- Internet access to download build dependencies
- ICP CLI with `canister status --public` to read the deployed module hash

## Steps to verify

1. In a fresh checkout, select the release tag:

```bash
git checkout 1.0.0
```

2. Run the build script:

```bash
bin/repro-build-in-docker.sh
```

3. Check the last messages:

```bash
Built wasm hash and size:
target/release/reproducible/contract.wasm 0a5e216269322be76b5ae820abce3eeb230e661271ccc9358b9847a2337a115c 6077786
```

4. Read the deployed canister's `Module hash` and compare it with the SHA-256 from the previous step. Ignore the `0x` prefix when comparing the hashes.

```bash
icp canister status "replace-with-canister-id" -n ic --public
```
