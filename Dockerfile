FROM ubuntu:24.04

ENV RELEASE_MODULE=contract

ENV TZ=UTC

# Install the basic environment needed for our build tools.
RUN ln -snf /usr/share/zoneinfo/$TZ /etc/localtime && echo $TZ > /etc/timezone
RUN apt -yq update
RUN apt -yq install --no-install-recommends curl ca-certificates build-essential pkg-config libssl-dev llvm-dev liblmdb-dev libunwind-dev clang cmake xz-utils

# Install Node.js from the official release archive.
ENV NODE_VERSION=24.22.3
ENV NODE_ARCHIVE_SHA256=4f2b175a6d53a5c617a80dba2676238a0688cef28c6da4eba35c7d844e66fcfb
ENV PATH="/opt/node/bin:${PATH}"
RUN set -eux; \
    node_archive="node-v${NODE_VERSION}-linux-x64.tar.xz"; \
    curl --fail --location --silent --show-error --retry 5 --retry-all-errors --retry-delay 2 \
        "https://nodejs.org/dist/v${NODE_VERSION}/${node_archive}" \
        --output "/tmp/${node_archive}"; \
    echo "${NODE_ARCHIVE_SHA256}  /tmp/${node_archive}" | sha256sum --check --strict; \
    mkdir -p /opt/node; \
    tar --extract --xz --file "/tmp/${node_archive}" --directory /opt/node --strip-components=1; \
    rm "/tmp/${node_archive}"; \
    node --version; \
    npm --version

# Install Rust and Cargo
ENV RUSTUP_HOME=/opt/rustup
ENV CARGO_HOME=/opt/cargo
ENV RUST_VERSION=1.90.0
ENV PATH=/opt/cargo/bin:${PATH}
RUN curl --fail https://sh.rustup.rs -sSf \
    | sh -s -- -y --default-toolchain ${RUST_VERSION}-x86_64-unknown-linux-gnu --no-modify-path
RUN rustup default ${RUST_VERSION}-x86_64-unknown-linux-gnu
RUN rustup target add wasm32-unknown-unknown
RUN cargo install --locked ic-wasm@0.9.11

COPY --from=module / /canister
WORKDIR /canister

ENV RELEASE_DIR_PREFIX=target/wasm32-unknown-unknown/release
ENV RELEASE_FILE_PREFIX=$RELEASE_DIR_PREFIX/${RELEASE_MODULE}_canister_impl
ARG FRONTEND_BUILD_MODE=production
ARG RUSTFLAGS=
ENV VITE_IC_NETWORK=ic
RUN bin/build_release_generic.sh
