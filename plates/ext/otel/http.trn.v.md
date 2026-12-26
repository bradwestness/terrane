# ext/otel/http

One-way OpenTelemetry instrumentation adapters across HTTP servers, **Pave** web apps (hypermedia
attributes + browser `Server-Timing`), HTTP clients (`traceparent` propagation), SQLite/DB
operations, Prometheus `/metrics` endpoints, and CLI commands (`TRACEPARENT` env propagation).

## Permissions
- Only: `alloc, async, clock, rng, fs, http, io, net`

## Dependencies
- `std/alloc` (allow: `alloc`)
- `std/io` (allow: `alloc, io`)
- `std/http` (allow: `alloc`)
- `ext/http` (allow: `alloc, async, clock, rng, fs, http, io, net`)
- `ext/pave` (allow: `alloc`)

## Limits
- Wasm size: <= 320 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Invariants
- `HttpOtelMetrics`: `len(request_duration_ms.bounds) == 10 and len(request_duration_ms.buckets) == 11`

## Behavior

### `inject_traceparent_header(req_headers: bytes, ctx: ext/otel/context::TraceCtx) -> bytes`

Returns `req_headers` with `traceparent: <w3c-traceparent>\n` appended when `ctx.valid` is `true`,
or a copy of `req_headers` unchanged when invalid.

### `prometheus_metrics_response(body_text: bytes) -> bytes`

Wraps rendered Prometheus / OpenMetrics exposition text in a `200 OK` HTTP response envelope with
`Content-Type: text/plain; version=0.0.4; charset=utf-8`.

- Returns `len(result) >= 8`

### `begin_http_request(req_headers: bytes, method: bytes, path: bytes) -> ext/otel/span::Span`

Extracts inbound `traceparent` from `req_headers` (deriving a child span) or mints a fresh root
`TraceCtx`, starts a `SPAN_KIND_SERVER` span stamped with `http.request.method`, `url.path`, and
(when present) Pave hypermedia attributes (`pave.request`, `pave.target`, `pave.trigger`).

### `finish_http_response(s: ext/otel/span::Span, resp_env: bytes, batch: ext/otel/span::SpanBatch, req_counter: ext/otel/metrics::AtomicCounter, dur_hist: ext/otel/metrics::AtomicHist, extra_timing: bytes) -> bytes`

Ends server span `s`, records `http.response.status_code`, updates `req_counter` and `dur_hist`,
enqueues `s` into `batch`, and attaches `traceparent` and `Server-Timing` (`app;dur=...` plus
optional `extra_timing`) headers onto `resp_env`.

- Returns `len(result) >= len(resp_env)`

### `traced_client_send(c: ext/http/client::HttpClient, parent: ext/otel/context::TraceCtx, batch: ext/otel/span::SpanBatch, method: bytes, path_or_url: bytes, req_headers: bytes, body: bytes) -> ext/http/client::ClientResult`

Starts a `SPAN_KIND_CLIENT` child span under `parent`, injects W3C `traceparent` into outbound
headers, executes `ext/http/client::client_send`, records `http.response.status_code` and retry
attempts, pushes the span into `batch`, and returns the `ClientResult`.

### `begin_db_span(parent: ext/otel/context::TraceCtx, db_system: bytes, operation: bytes) -> ext/otel/span::Span`

Starts a `SPAN_KIND_CLIENT` child span tagged with `db.system` and `db.operation.name`.

### `finish_db_span(s: ext/otel/span::Span, batch: ext/otel/span::SpanBatch, ok: bool, err_msg: bytes) -> bytes`

Ends DB span `s`, records OK/Error status, enqueues `s` into `batch`, and returns a W3C
`Server-Timing` entry (`db;dur=...`) ready to compose with `finish_http_response`.

- Returns `len(result) >= 6`

### `begin_cli_span(cmd_name: bytes) -> ext/otel/span::Span`

Reads `TRACEPARENT` from process environment variables (`std/io/console::env_get`), derives a
child context (or mints a root context), and starts an `INTERNAL` CLI span tagged with
`cli.command`.

### `finish_cli_span(s: ext/otel/span::Span, batch: ext/otel/span::SpanBatch, exit_code: int) -> int`

Records `process.exit.code`, marks span status OK/Error, ends and pushes `s` into `batch`, and
returns `exit_code`.

### `http_otel_new() -> HttpOtelMetrics`

Allocates lock-free multi-core `ext/otel/metrics` RED and `ConnPool` transport instruments for
`ext/http/app` and Pave services (`http_server_requests_total`, `http_server_responses_{2,3,4,5}xx_total`,
`http_server_active_requests`, `http_conn_pool_active_connections`, `http_conn_pool_deferred_requests`,
and `http_server_request_duration_ms`).

- Returns `len(result.request_duration_ms.bounds) == 10 and len(result.request_duration_ms.buckets) == 11`

### `http_otel_sync_pool(m: HttpOtelMetrics, active_conns: int, deferred_conns: int) -> unit`

Updates the `ConnPool` active-connection and deferred-request gauges on `m`.

- Unchecked: `updates atomic ConnPool gauges; covered by ext/otel E2E tests`

### `app_begin_span(req: ext/http/app::Request, m: HttpOtelMetrics) -> ext/otel/span::Span`

Zero-copy `ext/http/app` server span starter: extracts W3C `traceparent` from `req`, stamps
`http.request.method`, `url.path`, and Pave hypermedia attributes (`pave.request`, `pave.target`,
`pave.trigger`), and atomically increments `http_server_active_requests`.

- Unchecked: `starts ext/http/app server span and increments active_requests gauge; covered by ext/otel E2E tests`

### `app_finish_span(s: ext/otel/span::Span, res: ext/http/app::Response, status: int, batch: ext/otel/span::SpanBatch, m: HttpOtelMetrics, extra_timing: bytes) -> int`

Ends `ext/http/app` server span `s`, atomically decrements `http_server_active_requests`, records
`http.response.status_code`, status-class counters, and `http_server_request_duration_ms`, attaches
`Server-Timing` and W3C `traceparent` headers directly onto `res`, pushes `s` into `batch`, and
returns non-negative duration in nanoseconds.

- Returns `result >= 0`
- Unchecked: `ends server span, updates atomic RED metrics, and emits response headers; covered by ext/otel E2E tests`

### `http_otel_prometheus_text(m: HttpOtelMetrics, extra_prom: bytes) -> bytes`

Renders all `HttpOtelMetrics` counters, gauges, and explicit-bucket latency histogram plus live
process runtime metrics (`prom_push_runtime_metrics`) and optional `extra_prom` (e.g.
`ext/cache/otel` or `ext/weir/ui`) in Prometheus / OpenMetrics text format.

- Returns `len(result) >= 32`
- Unchecked: `formats Prometheus exposition text; covered by ext/otel E2E tests`

### `http_otel_export_otlp_json(service_name: bytes, ts_ns: int, m: HttpOtelMetrics) -> bytes`

Bundles all `HttpOtelMetrics` counters, gauges, and latency histogram into a single batched
OTLP/HTTP JSON `ExportMetricsServiceRequest` via `ext/otel/otlp::MetricBatch`.

- Returns `len(result) >= 2`
- Unchecked: `encodes batched OTLP JSON metrics; covered by ext/otel E2E tests`

### `app_handle_otel_metrics(res: ext/http/app::Response, req: ext/http/app::Request, m: HttpOtelMetrics, extra_prom: bytes) -> bool`

Handles `GET /metrics` directly on `ext/http/app::Response` with `http_otel_prometheus_text`,
returning `true` if matched.

- Unchecked: `mounts GET /metrics on ext/http/app::Response; covered by ext/otel E2E tests`
