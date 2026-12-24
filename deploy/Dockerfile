# The Paigares home server image: one binary, `paigares serve`.
#
#   docker build -f deploy/Dockerfile -t paigares .                  (from the repository root)
#   docker buildx build -f deploy/Dockerfile --platform linux/amd64,linux/arm64 .
#
# The builder runs on the build machine's platform and cross-compiles for the target, so an arm64
# image needs no emulated compiler. The runtime is Debian slim, non-root (uid and gid 10001), with
# curl for the health check; a `paigares health` subcommand would let it move to distroless.
# Base images are pinned by digest; Dependabot proposes updates.

# The Rust version equals rust-toolchain.toml (pr-fast checks it). The toolchain file itself stays
# out of the build context, so rustup uses this image's toolchain and downloads nothing.
FROM --platform=$BUILDPLATFORM docker.io/library/rust:1.97.0-slim-trixie@sha256:686a437ead83701e8f871e66e838c3ec55f46b5fc235b025756396ac823bdc51 AS build
ARG TARGETARCH
ARG BUILDARCH
WORKDIR /src

# A cross compiler only when the target differs from the build machine.
RUN set -eux; \
    case "$TARGETARCH" in \
      amd64) triple=x86_64-unknown-linux-gnu; gnu=x86-64-linux-gnu; cc=x86_64-linux-gnu-gcc ;; \
      arm64) triple=aarch64-unknown-linux-gnu; gnu=aarch64-linux-gnu; cc=aarch64-linux-gnu-gcc ;; \
      *) echo "unsupported architecture: $TARGETARCH" >&2; exit 1 ;; \
    esac; \
    if [ "$TARGETARCH" != "$BUILDARCH" ]; then \
      apt-get update; \
      apt-get install -y --no-install-recommends "gcc-$gnu" "libc6-dev-$TARGETARCH-cross"; \
      rm -rf /var/lib/apt/lists/*; \
      rustup target add "$triple"; \
    fi; \
    printf 'triple=%s\ncc=%s\n' "$triple" "$cc" >/target.env

COPY Cargo.toml Cargo.lock ./
COPY .cargo ./.cargo
COPY crates ./crates
# The model manifest is compiled into paigares-recognize.
COPY models/manifest.toml ./models/manifest.toml

# The C parts (SQLite through rusqlite, BLAKE3, zstd) build with the target's gcc.
RUN --mount=type=cache,id=paigares-cargo-registry,target=/usr/local/cargo/registry \
    --mount=type=cache,id=paigares-target-${TARGETARCH},target=/src/target \
    set -eux; \
    . /target.env; \
    upper="$(echo "$triple" | tr 'a-z-' 'A-Z_')"; \
    lower="$(echo "$triple" | tr '-' '_')"; \
    export "CARGO_TARGET_${upper}_LINKER=$cc" "CC_${lower}=$cc"; \
    cargo build --release --locked --target "$triple" -p paigares-server --bin paigares; \
    install -D -m 0755 "target/$triple/release/paigares" /out/paigares

FROM docker.io/library/debian:trixie-20261123-slim@sha256:8aa5a7bf5a1955bddbe7d74fcdd0b91ab30e74362a8b73af672b0481b35b44a0
RUN set -eux; \
    apt-get update; \
    apt-get install -y --no-install-recommends ca-certificates curl; \
    rm -rf /var/lib/apt/lists/*; \
    groupadd --system --gid 10001 paigares; \
    useradd --system --uid 10001 --gid 10001 --home-dir /data --no-create-home \
      --shell /usr/sbin/nologin paigares; \
    install -d -o 10001 -g 10001 -m 0700 /data /models; \
    install -d -o 10001 -g 10001 -m 0770 /run/paigares /run/llm /run/latex

COPY --from=build /out/paigares /usr/local/bin/paigares
COPY --chmod=0755 deploy/healthcheck.sh /usr/local/bin/paigares-healthcheck
# The licences of the binary ask for their notices in every copy.
COPY --chmod=0644 LICENSE THIRD_PARTY_NOTICES.md /usr/share/doc/paigares/

USER 10001:10001
WORKDIR /data
VOLUME ["/data"]
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 CMD ["paigares-healthcheck"]
ENTRYPOINT ["paigares"]
CMD ["serve"]
