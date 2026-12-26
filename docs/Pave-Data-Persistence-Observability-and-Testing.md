# Pave: Persistence, Observability, Testing & Deployment

*Part of the [[Pave Web Framework|Pave-Web-Framework]] documentation.*

This guide covers connecting databases to Pave, mounting production health/readiness/Prometheus endpoints (`ext/pave/ops`), structured logging and OpenTelemetry, zero-socket in-process controller testing (`ext/pave/testing`), live-reload development, profiling, and single-binary deployment.

> **Spec-first note:** Declare capabilities and `## Dependencies` in `_plate.trn.v.md`; your AI agent reads module signatures and `## Guidance` steering directly via `terrane mcp` (`terrane_std_catalog`) and synthesizes `.trn/`. Expand any **Under the hood** block to inspect the `.trn`.

---

## 1. Data Persistence with Pave

### Embedded SQLite (Zero External Dependencies)
For single-binary apps, local-first tools, and read-heavy web apps, pair Pave with **`ext/sqlite/db`** (embedded SQLite 3.55.0 compiled ahead-of-time into your native binary via `## Wasm` streaming AOT—zero `libsqlite3.so` / `sqlite3.dll` required). `runtime/wasm_aot` allocates Wasm linear memory on the OS heap, making `ext/sqlite/db` 100% safe inside `ext/http/app`'s per-request `arena_scope`:

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/sqlite/db as sqlite)

; Open once per worker (e.g. inside app_worker_run or main with workers=1):
(let db (call sqlite::open "app.db"))
(do (call sqlite::exec db "CREATE TABLE IF NOT EXISTS notes (id INTEGER PRIMARY KEY, title TEXT NOT NULL)"))

; Wrap multi-statement mutations in closure-based transactions (`with_tx` auto-commits or rolls back):
(let ok (call sqlite::with_tx db (lambda sqlite::TxBody (cap (db sqlite::Db) (title bytes))
  (params)
  ...)))
```

</details>

See [`examples/notes/`](https://github.com/bradwestness/terrane/tree/main/examples/notes) for a complete Pave + SQLite + JSON API + CLI app.

### Client/Server Databases & Typed Query Generation (`terrane gen` + CEL)
Terrane ships first-party pure-Terrane wire-protocol drivers across `plates/ext/`:
- **Relational:** `ext/postgres` (v3 wire + TLS 1.3 + pipelining), `ext/mysql` (TLS + `caching_sha2_password` + prepared statements), `ext/mssql` (TDS 8.0 + Entra `FEDAUTH`), `ext/clickhouse`
- **Document / KV / Messaging:** `ext/mongo` (BSON + SCRAM + zstd), `ext/redis` (RESP3 + Pub/Sub), `ext/cassandra` (CQL v4), `ext/storage/cache` (in-memory TTL cache)
- **Typed Codegen + CEL Predicates:** Run `terrane gen` on SQL schemas, OpenAPI specs, Protobuf, or GraphQL schemas to generate VerifiedMark-checked record plates with slice-native JSON codecs (`decode_*_json_slice`, `encode_*_json_into`) and unified Google CEL query predicates (`ext/cel/*`) lowered safely to parameterized SQL `WHERE` / BSON / CQL filters—no hand-concatenated SQL strings.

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
