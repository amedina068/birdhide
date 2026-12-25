# syntax=docker/dockerfile:1

# One image with one Rust binary. Caddy starts only when APP_DOMAIN is set, and gives automatic HTTPS.
# The volume /data holds the database, the app key and the certificates.
ARG NODE_IMAGE=node:24-trixie-slim
ARG RUST_IMAGE=rust:1.100.1-slim-trixie
ARG CADDY_IMAGE=caddy:2.10-alpine
ARG RUNTIME_IMAGE=alpine:3.22
ARG ZIG_VERSION=0.15.2
ARG CARGO_ZIGBUILD_VERSION=0.24.1

############################################
# The frontend and the embedded script
############################################
FROM --platform=$BUILDPLATFORM ${NODE_IMAGE} AS assets

WORKDIR /src
COPY package.json package-lock.json .npmrc ./
RUN --mount=type=cache,target=/root/.npm npm ci --no-audit --no-fund
COPY vite.config.ts tsconfig.json components.json ./
COPY public/ ./public/
COPY resources/ ./resources/
RUN npm run build

############################################
# The Rust binary: a static musl binary
#
# This stage runs on the platform of the builder, not on the target
# platform. cargo-zigbuild uses Zig as the C compiler and the linker for the
# musl target, so an arm64 image builds on an amd64 runner with no QEMU.
############################################
FROM --platform=$BUILDPLATFORM ${RUST_IMAGE} AS binary

ARG BUILDARCH
ARG TARGETARCH
ARG ZIG_VERSION
ARG CARGO_ZIGBUILD_VERSION

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl xz-utils \
    && rm -rf /var/lib/apt/lists/*

# Zig and cargo-zigbuild for the architecture of the builder. The SHA-256
# sums come from ziglang.org/download/index.json and the GitHub release.
RUN set -eu; \
    case "$BUILDARCH" in \
        amd64) arch=x86_64; \
            zig_sum=02aa270f183da276e5b5920b1dac44a63f1a49e55050ebde3aecc9eb82f93239; \
            zigbuild_sum=32581c8e13f27a807bb244aaaac870522f5b51263c766cf77b1a99771ce9fa5c ;; \
        arm64) arch=aarch64; \
            zig_sum=958ed7d1e00d0ea76590d27666efbf7a932281b3d7ba0c6b01b0ff26498f667f; \
            zigbuild_sum=70bb4c9cc71a6d16211b9079996e3cd588671053312adeff4d043499ed887601 ;; \
        *) echo "The builder architecture $BUILDARCH is not supported." >&2; exit 1 ;; \
    esac; \
    curl -fsSL -o /tmp/zig.tar.xz "https://ziglang.org/download/${ZIG_VERSION}/zig-${arch}-linux-${ZIG_VERSION}.tar.xz"; \
    echo "${zig_sum}  /tmp/zig.tar.xz" | sha256sum -c -; \
    mkdir -p /opt/zig; \
    tar -xJf /tmp/zig.tar.xz -C /opt/zig --strip-components=1; \
    ln -s /opt/zig/zig /usr/local/bin/zig; \
    curl -fsSL -o /tmp/zigbuild.tar.xz "https://github.com/rust-cross/cargo-zigbuild/releases/download/v${CARGO_ZIGBUILD_VERSION}/cargo-zigbuild-${arch}-unknown-linux-gnu.tar.xz"; \
    echo "${zigbuild_sum}  /tmp/zigbuild.tar.xz" | sha256sum -c -; \
    tar -xJf /tmp/zigbuild.tar.xz -C /usr/local/bin --strip-components=1 "cargo-zigbuild-${arch}-unknown-linux-gnu/cargo-zigbuild"; \
    rm /tmp/zig.tar.xz /tmp/zigbuild.tar.xz

# Both musl targets, so the arm64 and the amd64 builds share this layer.
# musl-target prints the Rust target of a Docker architecture.
RUN rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl \
    && printf '%s\n' '#!/bin/sh' \
        'case "$1" in' \
        '    amd64) echo x86_64-unknown-linux-musl ;;' \
        '    arm64) echo aarch64-unknown-linux-musl ;;' \
        '    *) echo "The target architecture $1 is not supported." >&2; exit 1 ;;' \
        'esac' > /usr/local/bin/musl-target \
    && chmod 755 /usr/local/bin/musl-target

WORKDIR /src

ENV CARGO_TERM_COLOR=never

# The dependencies first, with an empty app, in a layer of their own. A change to the app code does not build
# them again.
COPY Cargo.toml Cargo.lock build.rs ./
COPY .cargo/ ./.cargo/
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    set -eu; \
    target="$(musl-target "$TARGETARCH")"; \
    mkdir -p src; \
    echo 'fn main() {}' > src/main.rs; \
    : > src/lib.rs; \
    cargo zigbuild --release --locked --target "$target"; \
    rm -r src

COPY database/ ./database/
COPY resources/ ./resources/
COPY src/ ./src/
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    set -eu; \
    target="$(musl-target "$TARGETARCH")"; \
    touch src/main.rs src/lib.rs build.rs; \
    cargo zigbuild --release --locked --target "$target"; \
    cp "target/$target/release/plume" /plume

############################################
# The image
############################################
FROM ${CADDY_IMAGE} AS caddy
# The file has a capability for the ports under 1024. A container without capabilities cannot run such a file.
RUN setcap -r /usr/bin/caddy

FROM ${RUNTIME_IMAGE} AS app

RUN apk add --no-cache ca-certificates sqlite tzdata \
    && adduser -D -u 1000 plume \
    && mkdir /data \
    && chown plume:plume /data

WORKDIR /app
COPY --from=caddy /usr/bin/caddy /usr/local/bin/caddy
COPY --from=binary /plume ./plume
COPY --from=assets /src/public/ ./public/
COPY resources/views/ ./resources/views/
COPY docker/Caddyfile /etc/caddy/Caddyfile
COPY --chmod=755 docker/plume /usr/local/bin/plume
# The command name of version 0.1.0.
RUN ln -s plume /usr/local/bin/birdhide
RUN mkdir -p storage/app storage/logs && chown -R plume:plume storage

USER plume
VOLUME /data
EXPOSE 8080 80 443
HEALTHCHECK --interval=30s --timeout=3s --start-period=60s --start-interval=2s \
    CMD wget -q -O /dev/null http://127.0.0.1:8080/up || exit 1
CMD ["plume", "start"]
