# ext/pave/ops

Built-in operational observability mounts (`/healthz`, `/readyz`, Prometheus `/metrics`) and
lightweight `OpsMetrics` counters for `ext/http/app` web services (`Only: alloc, net`).

## Permissions
- Only: `alloc, net`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/http` (allow: `alloc, net`)
- `ext/http` (allow: `alloc, net`)

## Limits
- Wasm size: <= 48 KB
- Memory: <= 1 MB
- Fuel: <= 1,500,000
- Overflow: checked

## Guidance
- Allocate `ops_new()` once outside `(arena_scope ...)`, mark ready with `ops_set_ready(ops, true)`, and dispatch `GET /healthz`, `GET /readyz`, and Prometheus `GET /metrics` in one call via `handle_ops_routes`.

## Behavior

### `ops_new() -> OpsMetrics`

Creates a fresh `OpsMetrics` tracker initialized to `requests_total = 0`, `errors_4xx = 0`,
`errors_5xx = 0`, `active_requests = 0`, `sse_subscribers = 0`, an empty 11-bucket millisecond
latency histogram, and `ready = true`.

- Returns `result.requests_total == 0 and result.errors_5xx == 0 and result.ready == true`

### `ops_set_ready(m: OpsMetrics, ready: bool) -> unit`

Updates the service readiness flag reflected by `/readyz` (`200 OK` vs `503 Service Unavailable`)
and the `pave_app_ready` Prometheus gauge.

- Returns `m.ready == ready`

### `ops_record_req(m: OpsMetrics, status: int) -> unit`

Increments `m.requests_total` (saturating safely), `m.errors_4xx` when `400 <= status < 500`, and
`m.errors_5xx` whenever `status >= 500`.

- Unchecked: `updates saturating OpsMetrics counters`

### `ops_record_req_timed(m: OpsMetrics, status: int, dur_ms: int) -> unit`

Records both the HTTP status counters and a latency observation `dur_ms` (`>= 0`) into the
explicit-bucket `pave_http_request_duration_ms` histogram (`[1, 5, 10, 25, 50, 100, 250, 500, 1000, 5000, +Inf]`).

- Unchecked: `updates OpsMetrics counters and explicit-bucket latency histogram`

### `ops_inc_active(m: OpsMetrics) -> unit`

Increments the in-flight `pave_http_active_requests` gauge.

- Unchecked: `updates saturating active_requests gauge`

### `ops_dec_active(m: OpsMetrics) -> unit`

Decrements the in-flight `pave_http_active_requests` gauge (clamped `>= 0`).

- Unchecked: `updates saturating active_requests gauge`

### `ops_set_sse_subscribers(m: OpsMetrics, count: int) -> unit`

Sets the active Pave SSE / WebSocket `PubSubHub` subscriber gauge (`pave_pubsub_subscribers`, clamped `>= 0`).

- Returns `m.sse_subscribers >= 0`

### `ops_prometheus_text(m: OpsMetrics, service_name: bytes) -> bytes`

Formats `m` in standard Prometheus text exposition format (`pave_http_requests_total`,
`pave_http_errors_4xx_total`, `pave_http_errors_5xx_total`, `pave_http_active_requests`,
`pave_pubsub_subscribers`, `pave_app_ready`, and `pave_http_request_duration_ms` histogram),
escaping label values safely.

- Returns `len(result) >= 32`

### `ops_prometheus_text_with_extra(m: OpsMetrics, service_name: bytes, extra_prom: bytes) -> bytes`

Formats `ops_prometheus_text(m, service_name)` and appends optional `extra_prom` metrics (e.g.
`ext/cache/otel`, `ext/weir/ui`, or `ext/otel/http`) into a single Prometheus `/metrics` scrape.

- Returns `len(result) >= 32`

### `handle_ops_routes(res: ext/http/app::Response, req: ext/http/app::Request, m: OpsMetrics, service_name: bytes) -> bool`

Handles `GET /healthz` (`200 OK` JSON), `GET /readyz` (`200 OK` or `503 Service Unavailable` JSON),
and `GET /metrics` (`200 OK` Prometheus text exposition) directly on `res`, returning `true` if
matched.

- Unchecked: `mounts /healthz, /readyz, and /metrics on ext/http/app::Response`

### `handle_ops_routes_with_extra(res: ext/http/app::Response, req: ext/http/app::Request, m: OpsMetrics, service_name: bytes, extra_prom: bytes) -> bool`

Same as `handle_ops_routes`, composing `extra_prom` into `GET /metrics`.

- Unchecked: `mounts /healthz, /readyz, and composite /metrics on ext/http/app::Response`
