# ext/host/scope

Singleton `HostRuntime` and per-request scoped DI container (`RequestScope`) unifying lifecycle
state, OS signal polling (`SIGINT`/`SIGTERM`), pluggable logging, OpenTelemetry spans & Prometheus
metrics, opaque `Secret` Bearer authentication, and HTTP middleware finalization.

## Permissions
- Only: `alloc, async, clock, fs, http, io, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/time` (allow: `clock`)
- `std/http` (allow: `alloc, net`)
- `ext/http` (allow: `alloc, clock, rng, fs, http, io, net`)
- `ext/config` (allow: `alloc`)
- `ext/otel` (allow: `alloc, async, clock, fs, http, io, net, rng`)
- `ext/log` (allow: `alloc, async, clock, fs, http, io, net, rng`)

## Limits
- Wasm size: <= 352 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Behavior

### `host_runtime_new(service_name: bytes, drain_timeout_ms: int, mw: ext/http/middleware::ServerMiddleware) -> HostRuntime`

Creates a singleton `HostRuntime` initialized in `PHASE_INIT` with an env-configured `Logger`,
`OtlpConfig`, `SpanBatch`, Prometheus request counter + latency histogram, and a non-blocking OS
signal descriptor (`std/http/serve::signal_fd()`).

### `host_runtime_with_logger(rt: HostRuntime, log: ext/log/logger::Logger) -> unit`

Replaces `rt.log` with a custom-configured `Logger` (e.g. `SINK_MEMORY` in tests or multi-sink
in production).

### `host_check_signal(rt: HostRuntime) -> bool`

Polls `rt.sig_fd` non-blockingly (`timeout_ms = 0`); if `SIGINT`/`SIGTERM` arrived, transitions
`rt.state` into `PHASE_STOPPING` at `clock::mono_ms()`, emits a shutdown log entry, and returns `true`.

### `host_shutdown_flush(rt: HostRuntime) -> bool`

Flushes buffered OTLP traces and logs via `ext/otel/export` and `ext/log/logger`, closes `sig_fd`
if open, marks `rt.state` as `PHASE_STOPPED`, and returns `true` if all flushes succeeded.

### `host_metrics_response(rt: HostRuntime) -> bytes`

Renders `rt`'s Prometheus / OpenMetrics exposition (`http_requests_total`,
`http_request_duration_ms`, and `process_*` runtime memory/FD gauges via `sys.mem_stats`)
as a `200 OK` `text/plain; version=0.0.4; charset=utf-8` HTTP response envelope.

- Returns `len(result) >= 8`

### `scope_begin(rt: HostRuntime, method: bytes, path: bytes, req_headers: bytes, timeout_ms: int) -> RequestScope`

Begins a scoped HTTP request lifetime: admits the request in `rt.state`, mints a monotonic
`req_id` (`"req-<N>"`), starts an OTel `SPAN_KIND_SERVER` span (propagating inbound `traceparent`
and Pave HTMX attributes), stamps `start_ns` & `deadline_ns`, and allocates a pure-`alloc` `LogBuf`.

### `scope_authenticate_bearer(sc: RequestScope, expected: ext/config/secret::Secret, principal_name: bytes) -> bool`

Verifies `Authorization: Bearer <token>` on `sc.req_headers` against opaque `expected` in constant
time without exposing the secret. On match, records `sc.authenticated = true` and `sc.principal = principal_name`.

### `scope_log_debug(sc: RequestScope, target: bytes, msg: bytes) -> unit`

Records a `LVL_DEBUG` entry into `sc`'s pure-`alloc` scoped `LogBuf` (zero I/O during handler).

### `scope_log_info(sc: RequestScope, target: bytes, msg: bytes) -> unit`

Records a `LVL_INFO` entry into `sc`'s pure-`alloc` scoped `LogBuf`.

### `scope_log_warn(sc: RequestScope, target: bytes, msg: bytes) -> unit`

Records a `LVL_WARN` entry into `sc`'s pure-`alloc` scoped `LogBuf`.

### `scope_log_error(sc: RequestScope, target: bytes, msg: bytes) -> unit`

Records a `LVL_ERROR` entry into `sc`'s pure-`alloc` scoped `LogBuf`.

### `scope_add_timing(sc: RequestScope, timing: bytes) -> unit`

Appends a `Server-Timing` fragment (e.g. `"db;dur=0.42"`) to `sc.extra_timing`.

### `scope_is_timed_out(sc: RequestScope) -> bool`

Returns `true` if `sc.deadline_ns > 0` and `clock::mono_ns() >= sc.deadline_ns`.

### `scope_end(rt: HostRuntime, sc: RequestScope, resp_env: bytes) -> bytes`

Finalizes a scoped request: applies `rt.mw` middleware, finishes the OTel span and attaches
`traceparent`, `Server-Timing`, and `X-Request-Id` headers, flushes `sc.logs` plus a structured
access log through `rt.log`, decrements `rt.state.in_flight`, and returns the final response envelope.

- Returns `len(result) >= 8`

### `with_scope(rt: HostRuntime, method: bytes, path: bytes, req_headers: bytes, timeout_ms: int, handler: ScopedHandler) -> bytes`

Runs `handler(sc)` inside an automatically managed `RequestScope` (`scope_begin` -> `handler(sc)`
-> `scope_end`), guaranteeing middleware application, OTel span completion, structured log
flushing, and `in_flight` release on every return path.

- Returns `len(result) >= 8`

### `host_run_startup(rt: HostRuntime, hook: LifecycleHook) -> bool`

Runs `hook()` inside the `PHASE_INIT -> PHASE_STARTING -> PHASE_STARTED` lifecycle transition,
automatically recording `host_service_started` + `host_mark_started` on `true` or
`host_mark_failed` on `false`.
