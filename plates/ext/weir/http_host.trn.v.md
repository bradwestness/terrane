# ext/weir/http_host

Optional unified HTTP API, webhook receiver, Kubernetes probe, Prometheus `/metrics`, and
zero-Node Weir Control-Plane UI server (`ext/weir/http_host`) layered on top of
`ext/weir/host::WeirHost` and `ext/http/app`.

Mounts your application's custom HTTP API routes alongside `POST /webhooks/:signal_id`,
`GET /healthz` (stays `200 OK` even when an individual background consumer is in backoff or
`circuit_open`), criticality-aware `GET /readyz`, `GET /api/workers`, unified `GET /metrics`, and
the Weir Control-Plane UI (`/`, `/simulate`, `/api/snapshot`, `/api/topology`, `/api/mermaid`,
`/events`) on one single-binary HTTP listener sharing the host's coordinated graceful-drain
`CancelToken`.

## Permissions
- Only: `alloc, async, clock, fs, io, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/async` (allow: `alloc, async`)
- `std/crypto` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/time` (allow: `alloc, clock`)
- `std/http` (allow: `alloc, net`)
- `ext/http` (allow: `alloc, async, clock, fs, io, net, rng`)
- `ext/weir/envelope` (allow: `alloc`)
- `ext/weir/runtime` (allow: `alloc`)
- `ext/weir/ui` (allow: `alloc`)
- `ext/weir/host` (allow: `alloc, async, clock, fs, io, net, rng`)

## Limits
- Wasm size: <= 256 KB
- Memory: <= 8 MB
- Fuel: <= 20,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Pass `weir_http_noop_api()` when you only want Weir webhooks, probes, `/api/workers`, `/metrics`, and the control-plane dashboard, or pass your own `ApiHandlerFn` to serve custom application REST/Pave endpoints on the same port without letting transient consumer outages interrupt HTTP traffic.

## Behavior

### `weir_http_noop_api() -> ApiHandlerFn`
Returns a default no-op `ApiHandlerFn` that always returns `false` so all requests pass directly
to Weir's built-in webhooks, health probes, `/api/workers`, `/api/dlq`, `/metrics`, and
control-plane UI.
- Unchecked: `constructs trivial no-op ApiHandlerFn closure`

### `weir_verify_webhook_sig(secret: bytes, timestamp_hdr: bytes, sig_hdr: bytes, body: bytes, now_sec: int, max_skew_sec: int) -> bool`
Verifies an HMAC-SHA256 webhook signature in constant time (`std/crypto/mac::hmac_sha256` over
`"<timestamp>.<body>"` compared with `std/crypto/encoding::ct_eq`, accepting optional `"sha256="`
prefix) and enforces timestamp replay window `|now_sec - timestamp| <= max_skew_sec`.
- When `len(secret) == 0`, returns `result == false`

| secret | timestamp_hdr | sig_hdr | body | now_sec | max_skew_sec | returns |
| --- | --- | --- | --- | --- | --- | --- |
| "whsec_test" | "1700000000" | "sha256=85876387ad9d6be57a04653bc0729da757049f58afb10ba6cac3bedaecf4fda3" | "{\"ok\":true}" | 1700000010 | 300 | true |
| "whsec_test" | "1700000000" | "sha256=85876387ad9d6be57a04653bc0729da757049f58afb10ba6cac3bedaecf4fda3" | "{\"ok\":false}" | 1700000010 | 300 | false |
| "whsec_test" | "1700000000" | "sha256=85876387ad9d6be57a04653bc0729da757049f58afb10ba6cac3bedaecf4fda3" | "{\"ok\":true}" | 1700000900 | 300 | false |

### `weir_http_handle(h: ext/weir/host::WeirHost, title: bytes, req: ext/http/app::Request, res: ext/http/app::Response, custom_api: ApiHandlerFn) -> unit`
Unified HTTP request dispatcher for `ext/http/app`: tries `custom_api(req, res)` first, then
handles `GET /healthz`, `GET /readyz`, `GET /api/workers`, `POST /webhooks/<signal_id>`,
`GET /metrics`, Ops Console v2 mutations (guarded by optional `weir_host_set_admin_token` bearer
auth: `POST /api/workers/<name>/{pause,resume}`, `POST /api/valves/<id>/override`,
`POST /api/sinks/<id>/reset-breaker`, `GET /api/dlq`, `POST /api/dlq/replay-all`,
`POST /api/dlq/<id>/{replay,discard}`, `POST /api/inject`), and Weir Control-Plane UI routes
(`/`, `/simulate`, `/api/simulate`, `/partials/stocks`, `/partials/ops`, `/api/snapshot`,
`/api/topology`, `/api/mermaid`, `/events`).
- Unchecked: `dispatches custom HTTP API, webhook ingestion, probes, admin ops mutations, metrics, and control-plane UI`

### `weir_http_serve_listener(h: ext/weir/host::WeirHost, title: bytes, host_addr: bytes, lfd0: int, port: int, http_workers: int, custom_api: ApiHandlerFn) -> int`
Serves `weir_http_handle` on caller-owned `SO_REUSEPORT` listener `(lfd0, port)` until `h`'s
`CancelToken` is triggered or `SIGINT`/`SIGTERM` arrives, then drains all background source
workers cleanly via `weir_host_stop`. Does not close `lfd0`.
- Unchecked: `runs unified HTTP API + Weir control-plane server alongside background source threads`

### `weir_http_serve(h: ext/weir/host::WeirHost, title: bytes, host_addr: bytes, port: int, http_workers: int, custom_api: ApiHandlerFn) -> int`
One-call production entrypoint: binds `host_addr:port` with `SO_REUSEPORT`, serves custom HTTP API
+ webhooks + probes + control-plane UI alongside all spawned background source workers, and drains
cleanly on `SIGINT`/`SIGTERM`. Returns `0` on clean shutdown or `1` on bind failure.
- Unchecked: `binds HTTP listener and runs unified WeirHost service`
