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

Creates a fresh `OpsMetrics` tracker initialized to `requests_total = 0`, `errors_5xx = 0`, and
`ready = true`.

- Returns `result.requests_total == 0 and result.errors_5xx == 0 and result.ready == true`

### `ops_set_ready(m: OpsMetrics, ready: bool) -> unit`

Updates the service readiness flag reflected by `/readyz` (`200 OK` vs `503 Service Unavailable`)
and the `pave_app_ready` Prometheus gauge.

- Returns `m.ready == ready`

### `ops_record_req(m: OpsMetrics, status: int) -> unit`

Increments `m.requests_total` (saturating safely) and increments `m.errors_5xx` whenever
`status >= 500`.

- Unchecked: `updates saturating OpsMetrics counters`

### `ops_prometheus_text(m: OpsMetrics, service_name: bytes) -> bytes`

Formats `m` in standard Prometheus text exposition format (`pave_http_requests_total`,
`pave_http_errors_5xx_total`, `pave_app_ready`), escaping label values safely.

- Returns `len(result) >= 32`

### `handle_ops_routes(res: ext/http/app::Response, req: ext/http/app::Request, m: OpsMetrics, service_name: bytes) -> bool`

Handles `GET /healthz` (`200 OK` JSON), `GET /readyz` (`200 OK` or `503 Service Unavailable` JSON),
and `GET /metrics` (`200 OK` Prometheus text exposition) directly on `res`, returning `true` if
matched.

- Unchecked: `mounts /healthz, /readyz, and /metrics on ext/http/app::Response`
