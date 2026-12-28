# cli/gen/docker

Pure-Terrane, Z3-verified generator for `FROM scratch` multi-stage `Dockerfile`, `.dockerignore`,
and auto-wired `compose.yaml` files from Plate `## Dependencies` / `## Permissions` (or explicit
`--services` CSV), plus a deterministic `compose.yaml` backing-service and localhost-rewritten
environment extractor for `terrane dev --compose`.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 2 MB
- Fuel: <= 10,000,000
- Overflow: checked

## Constants
- `SVC_HTTP = 1`
- `SVC_POSTGRES = 2`
- `SVC_REDIS = 4`
- `SVC_KAFKA = 8`
- `SVC_SERVICEBUS = 16`
- `SVC_MYSQL = 32`
- `SVC_MONGO = 64`
- `SVC_NATS = 128`
- `SVC_RABBITMQ = 256`
- `SVC_S3 = 512`
- `SVC_OTEL = 1024`
- `SVC_TLS = 2048`

## Behavior

### `docker_detect_services(spec_text: bytes) -> int`

Scans concatenated Plate `.trn.v.md` specs and returns a bitmask of detected services (`SVC_*`).

- Given `len(spec_text) <= 2097152`
- Returns `0 <= result <= 4095`

| spec_text | returns |
| --- | --- |
| "" | 0 |
| "ext/http" | 2049 |
| "ext/postgres ext/redis ext/otel" | 3078 |

### `docker_parse_services_csv(csv: bytes) -> int`

Parses a comma-separated list of service names (`postgres`, `pg`, `redis`, `valkey`, `kafka`,
`servicebus`, `asb`, `mysql`, `mongo`, `nats`, `rabbitmq`, `amqp`, `s3`, `minio`, `otel`,
`jaeger`, `http`, `tls`) into a `SVC_*` bitmask.

- Given `len(csv) <= 1024`
- Returns `0 <= result <= 4095`

| csv | returns |
| --- | --- |
| "" | 0 |
| "postgres,redis" | 2054 |
| "kafka,otel,http" | 3081 |

### `docker_render_dockerfile(app_name: bytes, version: bytes, port: int, svc_mask: int) -> bytes`

Renders a reproducible `FROM scratch` multi-stage `Dockerfile` using `ghcr.io/bradwestness/terrane:<version>`,
non-root user `65532:65532`, optional `/etc/ssl/certs/ca-certificates.crt`, and `ENTRYPOINT ["/usr/local/bin/<app>"]`.

- Given `len(app_name) <= 128 and len(version) <= 64 and 0 <= port <= 65535 and 0 <= svc_mask <= 4095`
- Returns `len(result) >= 64`

### `docker_render_dockerignore() -> bytes`

Renders a `.dockerignore` excluding build/cache/VCS artifacts while keeping specs and `.trn/`.

- Returns `len(result) >= 16`

### `docker_render_compose(app_name: bytes, port: int, svc_mask: int) -> bytes`

Renders a `compose.yaml` wiring the `app` service to every backing service in `svc_mask` with
pinned images, localhost port bindings, healthchecks, persistent volumes, and matching env vars.

- Given `len(app_name) <= 128 and 0 <= port <= 65535 and 0 <= svc_mask <= 4095`
- Returns `len(result) >= 32`

### `docker_extract_compose_dev_plan(compose_yaml: bytes) -> bytes`

Parses `compose.yaml` into a TLV dev plan for `terrane dev --compose`:
`[0, u32 svc_cnt, (u32 backing_svc_name)*, u32 env_cnt, (u32 "KEY=LOCALHOST_VAL")*]`.
Services declaring `build:` (or named `app`) are treated as the host-run app; all other services
are returned as backing containers, and container hostnames inside the app's `environment:` map
are rewritten to `127.0.0.1` for native host hot-reload.

- Given `len(compose_yaml) <= 1048576`
- Returns `len(result) >= 9`
