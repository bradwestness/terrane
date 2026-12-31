# ext/weir/host

Fault-isolated, multi-source / multi-sink **Weir Service Host** (`ext/weir/host`) for running a
single-binary Terrane service combining heterogeneous background event consumers (Kafka, AMQP,
NATS, scheduled cron/interval pollers, durable `ext/jobs` queues, or custom adapters), a shared
thread-safe `WeirEngine` + rules-engine router, resilient per-sink fan-out with automatic DLQ
shedding, and an optional unified HTTP server hosting custom application API routes,
`POST /webhooks/:signal_id` ingress, `/healthz`, criticality-aware `/readyz`, `/api/workers`,
unified Prometheus `/metrics`, and the zero-Node Weir Control-Plane UI.

Every background source worker runs on its own OS thread with its own independent
`CircuitBreaker` and AWS full-jitter exponential backoff (`ext/resilience/{breaker,backoff}`). A
transient broker outage (`STEP_TRANSIENT`) backs off, opens the circuit, probes in `HALF_OPEN`,
and auto-recovers **only that consumer**—never crashing or interrupting the HTTP API, webhook
ingress, or sibling consumers.

## Constants
- `MAX_WORKERS = 32`
- `MAX_SINKS = 32`
- `VALVE_AUTO = 0`
- `VALVE_FORCE_OPEN = 1`
- `VALVE_FORCE_SHED = 2`

## Permissions
- Only: `alloc, async, clock, fs, io, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/async` (allow: `alloc, async`)
- `std/json` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/time` (allow: `alloc, clock`)
- `std/http` (allow: `alloc, net`)
- `ext/resilience` (allow: `alloc, clock, rng`)
- `ext/host` (allow: `alloc, async, clock, fs, http, io, net, rng`)
- `ext/otel` (allow: `alloc, async, clock, io, rng`)
- `ext/weir/stock` (allow: `alloc`)
- `ext/weir/graph` (allow: `alloc`)
- `ext/weir/runtime` (allow: `alloc`)
- `ext/weir/otel` (allow: `alloc, async, clock, io, rng`)
- `ext/weir/envelope` (allow: `alloc`)

## Limits
- Wasm size: <= 256 KB
- Memory: <= 8 MB
- Fuel: <= 20,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Create a `WeirHost` via `weir_host_new(service_name, graph, router_fn, sink_dispatch_fn)`, register sinks (`weir_host_register_sink`), spawn heterogeneous background sources (`weir_host_spawn_source`, `weir_host_spawn_interval`, `weir_host_spawn_cron`), and optionally expose custom HTTP API + webhooks + control-plane UI via `weir_host_serve` or `weir_host_serve_listener`.
- Use `weir_host_noop_api()` when you want Weir's built-in webhooks, probes, `/api/workers`, `/metrics`, and dashboard without custom HTTP API routes, or pass your own `ApiHandlerFn` to serve application endpoints on the same port.
- Use `ext/weir/conn_{http,kafka,amqp,nats,jobs}` for opt-in protocol connectors (outbound HTTP webhooks, Kafka, AMQP, NATS, and SQLite durable queues/outbox).

## Behavior

### `weir_host_new(service_name: bytes, g: ext/weir/graph::WeirGraph, router: ext/weir/envelope::ValveRouterFn, sink_dispatch: ext/weir/envelope::SinkWriteFn) -> WeirHost`
Creates a thread-safe `WeirHost` wrapping a validated `WeirEngine` atomic mirror, `WeirOtelMetrics`,
monotonic lifecycle phase (`ext/host/lifecycle`), root `CancelToken`, CAS spinlock, and up to
`MAX_WORKERS` (`32`) background source slots and `MAX_SINKS` (`32`) tracked sink slots.
- Unchecked: `allocates WeirHost state with hardware atomic lock, engine mirror, and cancel token`

### `weir_host_token(h: WeirHost) -> ext/host/worker::CancelToken`
Returns the host's root `CancelToken` shared across all background workers and HTTP listeners for
coordinated `SIGINT`/`SIGTERM` shutdown.
- Unchecked: `trivial field accessor on WeirHost`

### `weir_host_is_ok(h: WeirHost) -> bool`
Returns `true` iff the underlying `WeirEngine` topology validated cleanly.
- Unchecked: `reads engine.ok field`

### `weir_host_register_sink(h: WeirHost, sink_id: bytes, sink_kind: int, is_dlq: bool, policy: ext/weir/envelope::WorkerPolicy) -> int`
Registers a named sink (or primary DLQ sink when `is_dlq == true`) with its own independent
`CircuitBreaker` and full-jitter retry policy, returning its assigned index `0..31` or `-1` on
invalid/duplicate ID or capacity exhaustion.
- Returns `-1 <= result < 32`
- Unchecked: `registers sink metadata and breaker state under HostLock`

### `weir_host_spawn_source(h: WeirHost, name: bytes, signal_id: bytes, source_kind: int, channel: bytes, policy: ext/weir/envelope::WorkerPolicy, poll: ext/weir/envelope::SourcePollFn) -> int`
Registers and spawns an isolated OS-thread background source worker for `signal_id`. The worker
runs `poll(tok)` in a per-tick `(arena_scope ...)`: returning `>= 0` marks it `WORKER_HEALTHY`;
returning `STEP_TRANSIENT` (`-1`) applies AWS full-jitter exponential backoff and trips its own
`CircuitBreaker` to `WORKER_CIRCUIT_OPEN` with `HALF_OPEN` auto-recovery; returning `STEP_FATAL`
(`-2`) halts only this worker in `WORKER_FATAL` without affecting sibling workers or the HTTP API.
Returns the worker index `0..31` or `-1` on error.
- Returns `-1 <= result < 32`
- Unchecked: `spawns fault-isolated OS thread running resilient worker loop`

### `weir_host_spawn_interval(h: WeirHost, name: bytes, signal_id: bytes, channel: bytes, interval_ms: int, policy: ext/weir/envelope::WorkerPolicy, on_tick: ext/weir/envelope::SourcePollFn) -> int`
Spawns a fault-isolated periodic interval poller (e.g., email inbox check, external API poller, or
reconciliation job) running `on_tick(tok)` every `interval_ms` milliseconds with full per-worker
jittered retry and circuit-breaker isolation.
- Returns `-1 <= result < 32`
- Unchecked: `spawns interval-paced fault-isolated background worker thread`

### `weir_host_spawn_cron(h: WeirHost, name: bytes, signal_id: bytes, channel: bytes, expr: ext/host/cron::CronExpr, policy: ext/weir/envelope::WorkerPolicy, on_tick: ext/weir/envelope::SourcePollFn) -> int`
Spawns a fault-isolated UTC cron-scheduled source worker driven by `ext/host/cron::cron_next_after`
with cancelable sleep and per-worker jittered retry / circuit-breaker recovery on transient errors.
- Returns `-1 <= result < 32`
- Unchecked: `spawns cron-scheduled fault-isolated background worker thread`

### `weir_host_spawn_cron_tz(h: WeirHost, name: bytes, signal_id: bytes, channel: bytes, expr: ext/host/cron::CronExpr, tz_id: bytes, policy: ext/weir/envelope::WorkerPolicy, on_tick: ext/weir/envelope::SourcePollFn) -> int`
Spawns a fault-isolated DST-safe IANA timezone-aware cron worker driven by
`ext/host/cron::cron_next_after_tz` (e.g., `"America/Chicago"`, `"Europe/London"` — rejecting
bare numeric offsets such as `"-06:00"` with `-1`).
- Returns `-1 <= result < 32`
- Unchecked: `spawns timezone-aware cron-scheduled fault-isolated background worker thread`

### `weir_host_ingest(h: WeirHost, ev: ext/weir/envelope::SignalEnvelope) -> int`
Unified thread-safe ingestion pipeline called by background source workers, HTTP webhook ingress,
and custom HTTP API handlers. Runs `router(ev)`, applies bounded stock & damping-gate conservation
under `HostLock`, dispatches to the target sink through its independent `CircuitBreaker` +
full-jitter retry loop (automatically shedding to the registered DLQ sink when damped or when the
primary sink is open/failing), and updates `WeirOtelMetrics`. Returns the routed topology node
index (`>= 0`) or `-1` on invalid host/routing.
- Returns `result >= -1`
- Unchecked: `executes thread-safe Weir routing, sink breaker dispatch, DLQ shedding, and OTel accounting`

### `weir_host_ingestor(h: WeirHost) -> ext/weir/envelope::IngestFn`
Returns a pluggable `IngestFn` closure bound to `h` for wiring decoupled protocol source
connectors (`ext/weir/conn_{kafka,amqp,nats,jobs}`) directly into `weir_host_ingest(h, ev)`.
- Unchecked: `constructs IngestFn closure bound to WeirHost`

### `weir_host_worker_state(h: WeirHost, worker_idx: int) -> int`
Returns the live `WORKER_*` state (`0..=5`) of `worker_idx` (or `WORKER_STOPPED` if out of range).
- Returns `0 <= result <= 5`
- Unchecked: `reads atomic-synchronized worker state slot`

### `weir_host_worker_restarts(h: WeirHost, worker_idx: int) -> int`
Returns the cumulative transient retry/restart count recorded for `worker_idx`.
- Returns `result >= 0`
- Unchecked: `reads atomic-synchronized worker restart counter`

### `weir_host_worker_events(h: WeirHost, worker_idx: int) -> int`
Returns the cumulative processed event count recorded for `worker_idx`.
- Returns `result >= 0`
- Unchecked: `reads atomic-synchronized worker event counter`

### `weir_host_sink_delivered(h: WeirHost, sink_idx: int) -> int`
Returns the cumulative successfully delivered event count for `sink_idx`.
- Returns `result >= 0`
- Unchecked: `reads atomic-synchronized sink delivered counter`

### `weir_host_sink_dlq_shed(h: WeirHost, sink_idx: int) -> int`
Returns the cumulative count of events shed from `sink_idx` to the DLQ sink due to sink breaker
openness or exhausted retries.
- Returns `result >= 0`
- Unchecked: `reads atomic-synchronized sink DLQ shed counter`

### `weir_host_engine_snapshot(h: WeirHost) -> ext/weir/runtime::WeirEngine`
Returns a lock-protected, immutable point-in-time snapshot of `h`'s live `WeirEngine` for UI
rendering, conservation inspection, or custom HTTP API endpoints.
- Unchecked: `copies live engine buffers under HostLock`

### `weir_host_is_live(h: WeirHost) -> bool`
Returns `true` while the host process and core `WeirEngine` are alive (`phase != STOPPED` and not
failed), remaining `true` even when individual background consumers are in `BACKOFF` or
`CIRCUIT_OPEN` so Kubernetes does not crash-loop the HTTP API.
- Unchecked: `checks HostState liveness under HostLock`

### `weir_host_is_ready(h: WeirHost) -> bool`
Returns `true` iff the host is `STARTED` and no `CRIT_CRITICAL` worker is currently in
`WORKER_CIRCUIT_OPEN` or `WORKER_FATAL`.
- Unchecked: `evaluates HostState readiness and critical worker states under HostLock`

### `weir_host_is_degraded(h: WeirHost) -> bool`
Returns `true` when any active worker is in `WORKER_BACKOFF`, `WORKER_CIRCUIT_OPEN`, or
`WORKER_FATAL`, or any sink circuit breaker is currently `OPEN`.
- Unchecked: `scans worker and sink health slots under HostLock`

### `weir_host_workers_json(h: WeirHost) -> bytes`
Serializes host liveness/readiness/degraded status, every registered background worker (name,
signal, source kind, channel, live state, breaker state, criticality, consecutive failures,
restarts, processed events, next retry timestamp), and every registered sink as RFC 8259 JSON.
- Returns `len(result) >= 2`
- Unchecked: `formats RFC 8259 JSON worker/sink telemetry under HostLock`

### `weir_host_prometheus_text(h: WeirHost, extra_prom: bytes) -> bytes`
Renders unified Prometheus / OpenMetrics text combining `WeirOtelMetrics`, per-stock levels,
process runtime metrics, per-worker health/restart/breaker gauges & counters, per-sink
delivery/failure/DLQ-shed counters, and optional `extra_prom`.
- Returns `len(result) >= 32`
- Unchecked: `composes unified WeirHost Prometheus exposition text under HostLock`

### `weir_host_stop(h: WeirHost, drain_timeout_ms: int) -> bool`
Triggers the shared `CancelToken`, transitions `HostState` to `STOPPING`, joins every spawned
background source thread via `std/async/atomic::thread_join`, and marks `HostState` `STOPPED`.
- Unchecked: `coordinates graceful worker cancellation and OS thread joins`

### `weir_host_enable_dedup(h: WeirHost, ttl_ms: int) -> unit`
Enables bounded TTL inbound deduplication on `h` (keyed on `SignalEnvelope.key`, clamping `ttl_ms`
to `100..=86400000`; `ttl_ms <= 0` disables deduplication).
- Unchecked: `updates WeirHost dedup configuration under HostLock`

### `weir_host_dedup_dropped(h: WeirHost) -> int`
Returns the cumulative count of duplicate inbound events dropped by `h`'s deduplication guard.
- Returns `result >= 0`
- Unchecked: `reads atomic dedup dropped counter on WeirHost`

### `weir_host_dlq_len(h: WeirHost) -> int`
Returns the current count of un-replayed events captured in `h`'s bounded in-memory DLQ ring.
- Returns `result >= 0`
- Unchecked: `reads active DLQ count under HostLock`

### `weir_host_dlq_json(h: WeirHost, limit: int) -> bytes`
Serializes active captured DLQ events in `h` (up to `limit`) as RFC 8259 JSON.
- Returns `len(result) >= 2`
- Unchecked: `serializes WeirHost DLQ ring under HostLock`

### `weir_host_dlq_replay_by_id(h: WeirHost, id: int) -> bool`
Removes captured DLQ event `id` from `h`'s DLQ ring and re-ingests it through `h` (bypassing
inbound deduplication), returning `true` iff item `id` existed and was re-ingested.
- Unchecked: `pops item from WeirHost DLQ and re-ingests through router and sinks`

### `weir_host_dlq_replay_all(h: WeirHost, max_count: int) -> int`
Drains up to `clamp(max_count, 1, 512)` oldest active events from `h`'s DLQ ring and re-ingests
each one (bypassing inbound deduplication), returning the count replayed (`>= 0`).
- Returns `result >= 0`
- Unchecked: `drains WeirHost DLQ ring and re-ingests each event`

### `weir_host_set_webhook_secret(h: WeirHost, secret: bytes, max_skew_sec: int) -> unit`
Configures optional HMAC-SHA256 webhook signature enforcement for `POST /webhooks/:id` (empty
`secret` disables enforcement; `max_skew_sec` clamped to `1..=86400`, default `300`).
- Unchecked: `stores webhook HMAC secret and replay window under HostLock`

### `weir_host_webhook_secret(h: WeirHost) -> bytes`
Returns the currently configured webhook HMAC secret (or `""` if disabled).
- Unchecked: `reads configured webhook secret under HostLock`

### `weir_host_webhook_skew_sec(h: WeirHost) -> int`
Returns the configured maximum webhook timestamp replay skew in seconds (`>= 0`).
- Returns `result >= 0`
- Unchecked: `reads atomic webhook skew configuration on WeirHost`

### `weir_host_set_admin_token(h: WeirHost, token: bytes) -> unit`
Configures an optional bearer token protecting mutating Ops Console APIs (`/api/workers/...`,
`/api/valves/...`, `/api/sinks/...`, `/api/dlq/...`, `/api/inject`). Empty `token` disables auth
for local development.
- Unchecked: `stores admin bearer token in WeirHost atomic string table under HostLock`

### `weir_host_admin_token(h: WeirHost) -> bytes`
Returns the currently configured Ops Console admin bearer token (or `""` if disabled).
- Unchecked: `reads configured admin bearer token under HostLock`

### `weir_host_worker_pause(h: WeirHost, name: bytes) -> bool`
Pauses the named background source worker so its OS thread idles without invoking `poll` until
resumed, returning `true` iff a worker with `name` exists.
- Unchecked: `sets atomic worker_paused flag by worker name`

### `weir_host_worker_resume(h: WeirHost, name: bytes) -> bool`
Resumes a paused background source worker by `name`, returning `true` iff a worker with `name`
exists.
- Unchecked: `clears atomic worker_paused flag by worker name`

### `weir_host_worker_is_paused(h: WeirHost, worker_idx: int) -> bool`
Returns `true` iff `worker_idx` is currently paused.
- Unchecked: `reads atomic worker_paused slot`

### `weir_host_set_valve_override(h: WeirHost, valve_id: bytes, mode: int) -> bool`
Sets an operator override on topology valve `valve_id` (`VALVE_AUTO=0`, `VALVE_FORCE_OPEN=1`, or
`VALVE_FORCE_SHED=2`), returning `true` iff `valve_id` is a valid node in `h.graph`.
- Unchecked: `stores atomic valve_override slot for topology node`

### `weir_host_valve_override(h: WeirHost, node_idx: int) -> int`
Returns the current operator override mode (`0..=2`) for topology node `node_idx`.
- Returns `0 <= result <= 2`
- Unchecked: `reads atomic valve_override slot`

### `weir_host_reset_sink_breaker(h: WeirHost, sink_id: bytes) -> bool`
Manually closes and resets the circuit breaker (`STATE_CLOSED`, `failures=0`, `open_until=0`) for
registered sink `sink_id`, returning `true` iff `sink_id` exists.
- Unchecked: `resets sink circuit breaker fields under HostLock`

### `weir_host_dlq_discard_by_id(h: WeirHost, id: int) -> bool`
Permanently discards captured DLQ event `id` from `h`'s DLQ ring without re-ingesting it,
returning `true` iff item `id` was active and discarded.
- Unchecked: `deactivates DLQ slot under HostLock without replay`
