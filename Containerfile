# syntax=docker/dockerfile:1.7
# Multi-arch self-hosted Terrane toolchain image (`ghcr.io/bradwestness/terrane`).
#
# Bundles all 5 capability-scoped native tools (`terrane`, `terrane-verify`,
# `terrane-build`, `terrane-net`, `terrane-mcp`), bundled `plates/{std,ext,ffi}`,
# and the Z3 SMT solver for reproducible CI builds and external benchmark entries
# (HttpArena, the-benchmarker/web-frameworks).
#
# Build from pre-built release tarballs in `dist/` (default in release.yml & local):
#   docker build -f Containerfile -t ghcr.io/bradwestness/terrane:dev .
#
# Or build directly from a pinned GitHub Release:
#   docker build -f Containerfile --build-arg BUILD_SOURCE=release \
#     --build-arg TERRANE_VERSION=1.0.0-rc.1 -t ghcr.io/bradwestness/terrane:1.0.0-rc.1 .
FROM debian:bookworm-slim AS installer

ARG TARGETARCH
ARG BUILD_SOURCE=dist
ARG TERRANE_VERSION=1.0.0-rc.1
ARG TERRANE_REPO=bradwestness/terrane

RUN apt-get update && apt-get install -y --no-install-recommends \
      ca-certificates curl tar gzip \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /tmp/stage
COPY dist/ /tmp/stage/dist/

RUN set -eu; \
    case "${TARGETARCH}" in \
      amd64) TRIPLE="x86_64-unknown-linux-gnu" ;; \
      arm64) TRIPLE="aarch64-unknown-linux-gnu" ;; \
      *) echo "unsupported TARGETARCH: ${TARGETARCH}" >&2; exit 1 ;; \
    esac; \
    ARCHIVE="terrane-native-${TRIPLE}.tar.gz"; \
    mkdir -p /opt/terrane; \
    if [ "${BUILD_SOURCE}" = "dist" ] && [ -f "/tmp/stage/dist/${ARCHIVE}" ]; then \
      tar -xzf "/tmp/stage/dist/${ARCHIVE}" -C /opt/terrane; \
    elif [ "${BUILD_SOURCE}" = "release" ]; then \
      curl -fsSL "https://github.com/${TERRANE_REPO}/releases/download/v${TERRANE_VERSION}/${ARCHIVE}" -o "/tmp/stage/${ARCHIVE}"; \
      tar -xzf "/tmp/stage/${ARCHIVE}" -C /opt/terrane; \
    else \
      echo "error: missing /tmp/stage/dist/${ARCHIVE} (pass --build-arg BUILD_SOURCE=release to download v${TERRANE_VERSION})" >&2; \
      exit 1; \
    fi; \
    chmod +x /opt/terrane/terrane /opt/terrane/terrane-verify /opt/terrane/terrane-build /opt/terrane/terrane-net /opt/terrane/terrane-mcp

FROM debian:bookworm-slim

LABEL org.opencontainers.image.source="https://github.com/bradwestness/terrane" \
      org.opencontainers.image.description="Self-hosted, SMT-verified Terrane compiler toolchain (Wasm + native AOT)" \
      org.opencontainers.image.licenses="MIT OR Apache-2.0"

RUN apt-get update && apt-get install -y --no-install-recommends \
      ca-certificates z3 \
    && rm -rf /var/lib/apt/lists/*

COPY --from=installer /opt/terrane /opt/terrane

RUN for tool in terrane terrane-verify terrane-build terrane-net terrane-mcp; do \
      ln -sf "/opt/terrane/${tool}" "/usr/local/bin/${tool}"; \
    done

ENV PATH="/opt/terrane:${PATH}"

WORKDIR /workspace
ENTRYPOINT ["terrane"]
CMD ["--help"]
