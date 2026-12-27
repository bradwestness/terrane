# Pave: Persistence, Observability, Testing & Deployment

*Part of the [[Pave Web Framework|Pave-Web-Framework]] documentation.*

This guide covers connecting databases to Pave, mounting production health/readiness/Prometheus endpoints (`ext/pave/ops`), structured logging and OpenTelemetry, zero-socket in-process controller testing (`ext/pave/testing`), live-reload development, profiling, and single-binary deployment.

> **Spec-first note:** Declare capabilities and `## Dependencies` in `_plate.trn.v.md`; your AI agent reads module signatures and `## Guidance` steering directly via `terrane mcp` (`terrane_std_catalog`) and synthesizes `.trn/`. Expand any **Under the hood** block to inspect the `.trn`.

---

## 1. Data Persistence & Multi-Pod Scale-Out with Pave

Pave is intentionally **non-prescriptive** about your database, cache, and messaging backplane:
- **On-device Desktop/Mobile & single-node tools:** Embedded SQLite (`ext/sqlite/{db,migrate}` + `ext/pave/storage`) gives zero-dependency, offline-first persistence that survives deploys and app updates.
- **Concurrent multi-pod Web services:** Swap your persistence seam directly to PostgreSQL (`ext/postgres/{pool,client,migrate}`), MySQL (`ext/mysql`), SQL Server (`ext/mssql`), MongoDB (`ext/mongo`), or Cassandra (`ext/cassandra`), and pair it with pluggable transport-agnostic cache and live-update backplanes (`ext/cache/backplane`, `ext/pave/pubsub_backplane`).

### Keeping Storage Swappable (`store.trn.v.md` or `## Interface` + `## Bindings`)
Keep persistence isolated behind a single repository module so your compiled `views/*.html`, `Only: alloc` core logic, and HTTP controllers never import a specific database driver:
- **Compile-time swap via `## Interface` + `## Bindings`:** Declare a spec-only `store_api.trn.v.md` (`## Interface`) and bind it in `_plate.trn.v.md` (`## Bindings`) to `store_sqlite` for local/Desktop/Mobile builds or `store_postgres` for multi-pod Web deploys — zero controller rewrites and zero runtime vtable overhead.
- **Dialect-neutral SQL & codegen:** `ext/sql/driver` rewrites canonical `:1, :2` placeholders to `?1` (SQLite), `$1` (Postgres), `?` (MySQL), or `@p1` (MSSQL), and `terrane gen db` generates typed record codecs + safe CEL `WHERE` query lowering across dialects.
- **Upfront choice:** `terrane_pave_plan` (`pave-architect`) interviews for `persistence: "none" | "sqlite" | "postgres" | "mysql" | "mssql" | "mongo"` so production web apps can start directly on a client/server database.

### Multi-Pod Scale-Out Matrix (Zero Broker Lock-In)

| Concern | On-Device / Single-Node | Multi-Pod Web Scale-Out | Notes |
| :--- | :--- | :--- | :--- |
| **Primary DB** | `ext/sqlite/{db,migrate}` + `ext/pave/storage` (`PAVE_DATA_DIR`) | `ext/postgres/{pool,client,migrate}`, `ext/mysql`, `ext/mssql`, `ext/mongo`, `ext/cassandra`, `ext/clickhouse` | Use `ext/sqlite/migrate::checkpoint_wal` / `checkpoint_and_close` on single-node SQLite; use `ext/otel/db` across all drivers. |
| **Sessions & Flash** | `ext/pave/{guard,flash}` | **Same** — stateless AEAD-encrypted cookies (`ext/auth/session`) | Multi-pod ready out of the box with zero sticky sessions (share `SESSION_SECRET`). |
| **Cache & Busting** | `ext/cache/l1` (`Only: alloc`) | `ext/cache/hybrid` + transport-agnostic `ext/cache/backplane` | Plug in **any** transport (Postgres `LISTEN`/`NOTIFY`, `ext/nats`, `ext/kafka`, `ext/amqp`, or `ext/cache/redis_l2` for Redis/Valkey). |
| **Live SSE / WS Fan-Out** | `ext/pave/pubsub` (`PubSubHub`) | `ext/pave/pubsub` (`pubsub_apply_backplane`) + `ext/pave/pubsub_backplane` | Transport-agnostic JSON envelope with Z3-proved self-origin loop suppression — ride over Postgres `LISTEN`/`NOTIFY`, NATS, Kafka, AMQP, or Redis/Valkey. |
| **File / Media Uploads** | Local `ext/pave/storage` / Android `filesDir` | S3 / R2 / MinIO / object storage via `ext/aws/sigv4` | Keeps web pods 100% stateless. |
| **Health & Metrics** | `ext/pave/ops` + `ext/otel/http` | `/healthz`, `/readyz` (DB pool check), `/metrics`, W3C `traceparent` | Kubernetes-ready out of the box. |

### Embedded SQLite (On-Device & Single-Node Default)
For Desktop/Mobile apps (`examples/mobile_notes`), local-first tools, and single-node web apps (`examples/notes`), pair Pave with **`ext/sqlite/db`** + **`ext/sqlite/migrate`** + **`ext/pave/storage`** (embedded SQLite 3.55.0 compiled ahead-of-time via `## Wasm` streaming AOT—zero `libsqlite3.so` / `sqlite3.dll` required):

<details>
<summary>Under the hood: durable SQLite open + WAL migrations + checkpoint</summary>

```lisp
(use ext/pave/storage as pstg)
(use ext/sqlite/db as sq)
(use ext/sqlite/migrate as mig)

; Resolves PAVE_DATA_DIR (volume mount / Android filesDir) or OS app-data dir (never .terrane/):
(let dir (call pstg::ensure_app_data_dir "cc.westness.notes"))
(let db (call sq::open_file dir "notes.db"))
(let _p (call mig::configure_production db 5000))
(let _m (call mig::apply_migration db 1 "init_notes"
  "CREATE TABLE IF NOT EXISTS notes (id INTEGER PRIMARY KEY AUTOINCREMENT, title TEXT NOT NULL);"))

; On pause / shutdown:
(let _cp (call mig::checkpoint_wal db))
(let _cl (call mig::checkpoint_and_close db))
```

</details>

### Pluggable Cross-Pod SSE / WebSocket Fan-Out (`ext/pave/pubsub_backplane`)
When scaling live SSE or WebSocket apps across multiple pods, broadcast locally and publish the compact JSON envelope from **`ext/pave/pubsub_backplane`** over whichever broker or database notification channel your stack already operates (Postgres `LISTEN`/`NOTIFY`, NATS, Kafka, AMQP, or Redis/Valkey):

<details>
<summary>Under the hood: transport-agnostic cross-pod PubSub fan-out</summary>

```lisp
(use ext/pave/pubsub as ps)
(use ext/pave/pubsub_backplane as psbp)

; 1. On Pod A when a mutation occurs: deliver to local subscribers & emit backplane JSON
(let _local (call ps::pubsub_publish_sse hub "room:42" "note" html_frag "evt-7"))
(let wire (call psbp::ps_bp_encode_sse pod_id "room:42" "note" html_frag "evt-7"))
; Publish `wire` via your chosen transport (ext/nats, ext/kafka, ext/amqp, Postgres NOTIFY, or ext/redis)

; 2. On every pod's backplane subscriber callback: suppresses self-origin echoes automatically
(let _peer_delivered (call ps::pubsub_apply_backplane hub pod_id incoming_wire))
```

</details>

---

## 2. Observability: `/healthz`, `/readyz`, Prometheus `/metrics`, Logs & OTel

### Built-In Ops Mounts (`ext/pave/ops`)
Mount Kubernetes-ready liveness, readiness, and Prometheus text-exposition endpoints (including full RED counters, `4xx`/`5xx` splits, active in-flight gauge, SSE subscriber gauge, 11-bucket millisecond latency histogram, and composite extra metrics) in one line using **`ext/pave/ops`** (`Only: alloc, net`):

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/pave/ops as ops)

; Allocate once before serve_app_listener:
(let metrics (call ops::ops_new))

; Inside your AppHandler:
; Automatically serves:
;   GET /healthz -> 200 {"status":"ok","service":"billing"}
;   GET /readyz  -> 200 {"ready":true,...} or 503 {"ready":false,...}
;   GET /metrics -> 200 Prometheus text exposition:
;                   pave_http_requests_total{service="billing"}
;                   pave_http_errors_4xx_total{service="billing"}
;                   pave_http_errors_5xx_total{service="billing"}
;                   pave_http_active_requests{service="billing"}
;                   pave_pubsub_subscribers{service="billing"}
;                   pave_http_request_duration_ms_{bucket,sum,count}{service="billing"}
;                   pave_app_ready{service="billing"}
; Use handle_ops_routes_with_extra to merge cache/Weir/runtime metrics on the same /metrics endpoint:
(if (call ops::handle_ops_routes_with_extra res req metrics "billing" extra_prom) (then (ret unit)))

; Record timed responses, track active requests / SSE subscribers, & toggle readiness:
(do (call ops::ops_inc_active metrics))
(do (call ops::ops_record_req_timed metrics status_code elapsed_ms))
(do (call ops::ops_dec_active metrics))
(do (call ops::ops_set_sse_subscribers metrics sse_count))
(do (call ops::ops_set_ready metrics false))
```

</details>

### Full OpenTelemetry Tracing & Lock-Free Multi-Core Metrics (`ext/otel/http`)
For distributed W3C `traceparent` tracing, browser `Server-Timing`, `ConnPool` gauges, process runtime metrics, and batched OTLP/HTTP JSON export directly on `ext/http/app` and Pave apps, pair `ext/pave/ops` with **`ext/otel/http`**:
- **`http_otel_new()` + `app_begin_span(req, m)` + `app_finish_span(s, res, status, batch, m, extra_timing)`**: Zero-copy server spans with automatic `pave.request`/`pave.target`/`pave.trigger` attributes, `Server-Timing` + `traceparent` headers on `app::Response`, and lock-free multi-core RED + latency histogram updates.
- **`http_otel_sync_pool(m, active_conns, deferred_conns)`**: Syncs `ext/http/server::ConnPool` active and deferred-request gauges.
- **`app_handle_otel_metrics(res, req, m, extra_prom)` / `http_otel_export_otlp_json(service, ts_ns, m)`**: Serves Prometheus `/metrics` (merged with `prom_push_runtime_metrics` and optional `ext/cache/otel` or Weir metrics) and exports all 9 HTTP instruments in a single batched OTLP JSON payload via `ext/otel/otlp::MetricBatch`.

### Structured Logging & Config
- **`ext/log`:** Structured JSON/key-value logging with level filtering.
- **`ext/config`:** Typed environment/CLI/file configuration loading.
- **`ext/http/server::format_access_log`:** Elapsed-time access log formatting.

---

## 3. Zero-Socket In-Process Controller Testing (`ext/pave/testing`)

Test your real `ext/http/app::AppHandler`—including routes, compiled views, CSP headers, CSRF guards, `422` `FormErrors`, and `/healthz`/`/readyz`/`/metrics`—**completely in memory with zero TCP sockets, zero port conflicts, and sub-millisecond execution** using **`ext/pave/testing`**:

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use std/core/cursor as cur)
(use ext/pave/ops as ops)
(use ext/pave/testing as t)

(let m (call ops::ops_new))
(let h (call make_handler m))

; 1. Assert /healthz and /readyz (200 -> 503)
(let r_hz (call t::test_get h "/healthz"))
(if (or (ne (get r_hz status) 200)
        (not (call t::test_resp_contains r_hz "\"status\":\"ok\"")))
  (then (ret false)))

(do (call ops::ops_set_ready m false))
(let r_rz (call t::test_get h "/readyz"))
(if (ne (get r_rz status) 503) (then (ret false)))

; 2. Assert compiled view + strict CSP header
(let r_idx (call t::test_get h "/"))
(let csp   (call t::test_resp_header r_idx "Content-Security-Policy"))
(if (lt (call cur::index_of_slice csp 0 "'nonce-") 0) (then (ret false)))

; 3. Assert Pave HATEOAS POST (`Pave-Request: true` + URL-encoded form body)
(let r_post (call t::test_pave_post h "/notes" "title=Ship+Pave"))
(if (ne (get r_post status) 200) (then (ret false)))
```

</details>

### `ext/pave/testing` Helpers

| Function | What It Sends |
| :--- | :--- |
| `test_request(h, method, target, headers, body)` | Arbitrary HTTP/1.1 method, target, `Name: Val\n` headers, and body -> `TestResponse { status, headers, body, raw }` |
| `test_get(h, target)` | `GET <target>` |
| `test_post_form(h, target, form_body)` | `POST <target>` with `Content-Type: application/x-www-form-urlencoded` |
| `test_pave_get(h, target)` | `GET <target>` with `Pave-Request: true` |
| `test_pave_post(h, target, form_body)` | `POST <target>` with `Pave-Request: true` + form content type |
| `test_resp_header(r, name)` | Case-insensitive trimmed response header lookup |
| `test_resp_contains(r, needle)` | Byte substring check against `r.body` |

Put your unit and controller tests under `<plate>/tests/*.trn.v.md` and run `terrane test .`—test suites are automatically excluded from production builds and Plate Merkle hashes.

---

## 4. Fast Dev Loop, Profiling & Single-Binary Deployment

### Live-Reload Development (`terrane dev`)
Mount `papp::handle_dev_and_favicon(res, req, boot_token)` in your handler and embed `ext/pave/dev::dev_reload_script()` when `--dev` is active:

```bash
terrane dev . --open
```

`terrane dev` watches `.trn.v.md`, `.trn`, `views/`, `assets/`, and `client/`, rebuilds incrementally via `.trno` caching, swaps the running server cleanly, and automatically reloads open browser tabs via `/__dev/boot`.

### Built-In Performance Profiling
Smoke out hot functions and unintended per-request allocations before deploying:

```bash
terrane profile . -- --port 8080
```

See [[CLI Reference|CLI-Reference]] for `terrane profile` options (`--samples`, `--allocs`, flamegraph/summary output).

### Single-Binary Native AOT Production Build
Compile your verified server, compiled templates, fingerprinted `(embed)` assets, Pave Wasm browser client, and embedded SQLite into one self-contained native executable:

```bash
# Verify every Z3 contract, view tag balance, asset hash, and capability ceiling
terrane verify .

# Build for host (or cross-compile: --target linux-x86_64 | linux-arm64 | macos-arm64 | windows-x86_64)
terrane build . --native -o ./dist/my-app
```

---

**Previous:** [[Real-Time SSE, WebSockets & PubSub|Pave-Realtime-SSE-and-WebSockets]] · **Back to:** [[Pave Web Framework|Pave-Web-Framework]]
