# syntax=docker/dockerfile:1.7
# Reproducible Docker entry for `the-benchmarker/web-frameworks` (v2 contract).
# Default builder uses the published multi-arch GHCR Terrane toolchain image;
# override `--build-arg TERRANE_IMAGE=terrane-local:dev` for local container tests.
ARG TERRANE_IMAGE=ghcr.io/bradwestness/terrane:0.14.0
FROM ${TERRANE_IMAGE} AS build

WORKDIR /app
COPY _plate.trn.v.md core.trn.v.md main.trn.v.md ./
COPY .trn ./.trn

RUN terrane verify core.trn.v.md \
 && terrane build . --native --no-verify -o /app/server

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl \
 && rm -rf /var/lib/apt/lists/*
COPY --from=build /app/server /usr/local/bin/server
EXPOSE 3000
HEALTHCHECK CMD curl --fail http://0.0.0.0:3000 || exit 1
CMD ["/usr/local/bin/server", "--host", "0.0.0.0", "--port", "3000"]
