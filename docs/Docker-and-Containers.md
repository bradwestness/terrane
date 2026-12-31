# Docker, Compose & Daemonless OCI Images

Terrane compiles to **100% static, zero-libc ELF64 binaries** for `linux/amd64` and `linux/arm64` from any host OS (Linux, macOS, or Windows). Combined with Terrane's pure-Terrane OCI Distribution v1.1 engine (`plates/cli/oci`), you get three ergonomic container workflows out of the box—with no `musl` cross-toolchains, no `cargo-chef` caching hacks, and `< 1 MB` `FROM scratch` production images (see also the [17 KB `FROM scratch` Containers Walkthrough Video](https://youtu.be/9wnkiaQYSqQ)).

---

## 1. Daemonless `FROM scratch` OCI Images (`terrane bundle --target oci`)

Like Go's `ko` or .NET's `PublishContainer`, `terrane bundle` builds complete, bit-exact reproducible **`FROM scratch` OCI Image Spec v1.0** container tarballs directly on your workstation—**without a `Dockerfile` or a running Docker daemon**:

```bash
# Single-arch Linux OCI image tarball (defaults to host Linux arch; also accepts oci-amd64 / oci-arm64)
terrane bundle examples/notes --target oci --tag v1.0.0 -o notes.tar

# Load directly into Docker or Podman and run
docker load -i notes.tar
docker run --rm -p 8080:8080 notes:v1.0.0

# Multi-arch OCI Image Index tarball (linux/amd64 + linux/arm64 in one command!)
terrane bundle examples/notes --target oci-multi --tag v1.0.0 -o notes-multi.tar
```

### What's inside the `FROM scratch` layer
Every generated image is deterministic (`1970-01-01T00:00:00Z` timestamps, sorted entries, identical SHA-256 digests across builds) and hardened by default:
- `/usr/local/bin/<app>` (`0755`) — your static, Z3-verified native ELF64 binary
- `/etc/passwd` & `/etc/group` (`0644`) — non-root user `terrane` (`65532:65532`), configured as `User: "65532:65532"`
- `/tmp/` (`01777`) — writable scratch directory for non-root execution
- `/etc/ssl/certs/ca-certificates.crt` (`0644`, `SSL_CERT_FILE` env set) — copied automatically from the host when the Plate uses `net` or `http` capabilities, so outbound TLS 1.3 works inside `FROM scratch`
- `ExposedPorts` — automatically inferred as `8080/tcp` for HTTP/Pave/Weir Plates (or overridden with `--port <n>`, `--port 0` to omit)
- **Dual-compatible tarball:** Single-arch tarballs include both OCI Image Layout v1.0 (`oci-layout`, `index.json`, `blobs/sha256/...`) and Docker `manifest.json`, so `docker load -i`, `podman load -i`, `skopeo`, and `ctr images import` all work seamlessly.

---

## 2. Direct Registry Push (`terrane plate push --image`)

Push a verified `FROM scratch` container image (single-arch or `linux/amd64` + `linux/arm64` multi-arch OCI Image Index) straight to `ghcr.io`, Docker Hub, or any OCI v1.1 registry—still with **zero Docker daemon required**:

```bash
export TERRANE_OCI_TOKEN="$GITHUB_TOKEN"

# Push a multi-arch (amd64 + arm64) FROM scratch image directly to GHCR
terrane plate push examples/notes ghcr.io/org/notes:v1.0.0 \
  --image --target oci-multi --port 8080
```

Capability isolation stays intact: `terrane-build` remains strictly offline (`no net/http`), while `terrane-net` compiles the static Linux binaries via sibling `terrane-build` and pushes blobs + manifests over HTTPS with Bearer token exchange.

---

## 3. Generating `Dockerfile` + `compose.yaml` (`terrane gen docker`)

When your team or CI/CD pipeline prefers standard checked-in `Dockerfile` and `compose.yaml` files, generate them directly from your Plate's `## Dependencies` and `## Permissions`:

```bash
# Auto-detect HTTP port, TLS CA certs, and backing services (Postgres, Redis, Kafka, Service Bus, OTel, etc.)
terrane gen docker examples/ruleflow

# Or specify additional backing services and port explicitly
terrane gen docker my_app --services postgres,redis,kafka,otel --port 8080
```

`terrane gen docker` writes three production-ready files:
1. **`Dockerfile`** — Multi-stage build using the official multi-arch `ghcr.io/bradwestness/terrane:<ver>` toolchain image (running `terrane verify . && terrane build . --native`), copying only `/etc/passwd`, `/etc/group`, `/tmp`, optional CA certificates, and your static binary into **`FROM scratch`** running as `USER 65532:65532`.
2. **`.dockerignore`** — Excludes `.git`, `.terrane`, `.trn/build`, `*.tar`, `*.wasm`, and `.env` while keeping `*.trn.v.md` specs and `.trn/` implementations.
3. **`compose.yaml`** — Pre-wires `app` (`build: .`, `depends_on` with `condition: service_healthy`, matching `DATABASE_URL`, `REDIS_URL`, `KAFKA_BROKERS`, `SERVICEBUS_CONNECTION_STRING`, `OTEL_EXPORTER_OTLP_ENDPOINT`, etc.) alongside every detected backing service with pinned images, healthchecks, localhost port bindings (`127.0.0.1`), and persistent named volumes.

### Supported Auto-Detected & `--services` Backing Services

| Dependency / `--services` Token | Backing Container(s) | Auto-Wired Env Var(s) |
| :--- | :--- | :--- |
| `ext/postgres` (`postgres`, `pg`) | `postgres:16-alpine` (healthcheck + volume) | `DATABASE_URL` |
| `ext/redis`, `ext/cache` (`redis`, `valkey`) | `redis:7-alpine` (healthcheck) | `REDIS_URL` |
| `ext/kafka` (`kafka`, `redpanda`) | `apache/kafka:3.9.0` (KRaft single-node) | `KAFKA_BROKERS` |
| `ext/servicebus` (`servicebus`, `asb`) | `mssql/server:2022-latest` + `servicebus-emulator:latest` | `SERVICEBUS_CONNECTION_STRING` |
| `ext/mysql` (`mysql`) | `mysql:8.4` (healthcheck + volume) | `MYSQL_URL` |
| `ext/mongo` (`mongo`) | `mongo:7` (volume) | `MONGO_URL` |
| `ext/nats` (`nats`) | `nats:2-alpine` (`-js`) | `NATS_URL` |
| `ext/amqp` (`rabbitmq`, `amqp`) | `rabbitmq:3-management-alpine` (healthcheck) | `AMQP_URL` |
| `ext/s3` (`s3`, `minio`) | `minio/minio:latest` (volume + console `:9001`) | `S3_ENDPOINT`, `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY` |
| `ext/otel` (`otel`, `jaeger`) | `jaegertracing/all-in-one:latest` (OTLP `:4318`, UI `:16686`) | `OTEL_EXPORTER_OTLP_ENDPOINT` |

---

## 4. Local Hot-Reload with Backing Containers (`terrane dev --compose`)

Instead of rebuilding a Docker image on every edit, run your backing services (Postgres, Redis, Kafka, Jaeger, etc.) in Docker/Podman while hot-reloading your Terrane binary natively on the host in milliseconds:

```bash
# Start backing services from compose.yaml (skipping `app`), rewrite container hostnames
# to 127.0.0.1, inject env vars into the live app, and hot-reload on save
terrane dev my_app --compose

# Use a custom compose file and stop backing containers on exit
terrane dev my_app --compose --compose-file deploy/compose.dev.yaml --compose-down
```

How `terrane dev --compose` works:
- Auto-detects `docker` or `podman` (override with `TERRANE_CONTAINER_CLI=podman`).
- Parses `compose.yaml` in pure Terrane, excludes the `app` / `build:` service, and runs `<cli> compose -f <file> up -d <backing_services...>`.
- Rewrites container service hostnames inside `app.environment` (e.g., `postgres:5432` → `127.0.0.1:5432`, `redis:6379` → `127.0.0.1:6379`) without altering URI schemes, writes `.terrane/dev/compose.env`, and injects them directly into the hot-reloading child process on POSIX.
- By default leaves backing containers warm between dev sessions for instant restarts; pass `--compose-down` to stop them on clean exit.

---

## 5. Ephemeral Container Integration Tests (`ext/testcontainers`)

For automated test suites (CI or local) that need isolated, ephemeral databases or message brokers per test run, see **[[XML, Testcontainers, Bench & FFI|Ext-XML-Testcontainers-Bench-and-FFI]]** (`ext/testcontainers`) and **[[Azure Service Bus|Ext-ServiceBus]]** (`tc_with_servicebus`).
