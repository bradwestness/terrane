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
- `ext/http` (allow: `alloc, clock, rng, fs, http, io, net`)
- `ext/pave` (allow: `alloc`)

## Limits
- Wasm size: <= 288 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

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
