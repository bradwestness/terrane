# ext/jobs/runner

Supervised background job worker & transactional outbox relay loops (`ext/jobs/runner`) built
on `ext/host/worker::Supervisor`, `ext/jobs/{core,sqlite_store,pg_store,otel}`, and `std/time/clock`.

Provides pluggable `JobHandlerFn` and `OutboxPublishFn` closures so Pave web/desktop apps and
Weir event topologies can process durable SQLite or PostgreSQL queues with automatic lease
reclamation, exponential backoff, dead-letter routing, OpenTelemetry tracing/metrics, and
graceful `SIGINT`/`SIGTERM` draining.

## Permissions
- Only: `alloc, async, clock, fs, http, io, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/time` (allow: `alloc, clock`)
- `ext/sqlite` (allow: `alloc, io, fs`)
- `ext/postgres` (allow: `alloc, clock, fs, net, rng`)
- `ext/host` (allow: `alloc, async, clock, fs, http, io, net, rng`)
- `ext/otel` (allow: `alloc, async, clock, io, rng`)
- `ext/jobs/core` (allow: `alloc`)
- `ext/jobs/sqlite_store` (allow: `alloc, io, fs`)
- `ext/jobs/pg_store` (allow: `alloc, clock, fs, net, rng`)
- `ext/jobs/otel` (allow: `alloc, async, clock, io, rng`)

## Limits
- Wasm size: <= 352 KB
- Memory: <= 8 MB
- Fuel: <= 50,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Implement a `JobHandlerFn` closure returning `job_outcome_ok()`, `job_outcome_retry(err)`, or `job_outcome_fatal(err)` and drive it via `sqlite_worker_poll_once` (deterministic tests / custom loops) or `sqlite_worker_run` / `pg_worker_poll_once` (supervised production workers).
- Implement an `OutboxPublishFn` closure returning `0` on publish success (e.g. `ext/kafka`, `ext/nats`, `ext/amqp`, `ext/weir`, or webhook) and `< 0` on transient failure, and drive it via `sqlite_outbox_relay_once` / `sqlite_outbox_relay_run` or `pg_outbox_relay_once`.

## Behavior

### `sqlite_worker_poll_once(db: ext/sqlite/db::SqliteDb, queue: bytes, worker_id: bytes, policy: ext/jobs/core::RetryPolicy, metrics: ext/jobs/otel::JobOtelMetrics, batch: ext/otel/span::SpanBatch, parent: ext/otel/context::TraceCtx, handler: JobHandlerFn, now_ms: int, seed: int) -> int`

Claims at most one due job from SQLite `queue`, opens an OTel execution span, invokes `handler(job)`,
commits completion or failure (retry with backoff / dead-letter), finishes the span and metrics,
and returns `1` if a job was processed or `0` if the queue was idle.

- Returns `result == 0 or result == 1`
- Unchecked: `executes SQLite job claim + closure dispatch + OTel recording; verified by jobs E2E suite`

### `sqlite_worker_run(db: ext/sqlite/db::SqliteDb, sup: ext/host/worker::Supervisor, queue: bytes, worker_id: bytes, policy: ext/jobs/core::RetryPolicy, metrics: ext/jobs/otel::JobOtelMetrics, poll_interval_ms: int, max_jobs: int, handler: JobHandlerFn) -> int`

Runs a `SIGINT`/`SIGTERM`-aware supervised SQLite worker loop, periodically reclaiming expired
leases, sleeping cancelably when idle, and returning total jobs processed (`>= 0`) once
`max_jobs` is reached (when `max_jobs > 0`) or cancellation is requested.

- Returns `result >= 0`
- Unchecked: `runs supervised SQLite worker loop; verified by jobs E2E suite`

### `sqlite_outbox_relay_once(db: ext/sqlite/db::SqliteDb, policy: ext/jobs/core::RetryPolicy, metrics: ext/jobs/otel::JobOtelMetrics, publisher: OutboxPublishFn, now_ms: int, seed: int) -> int`

Claims one due pending SQLite outbox event, invokes `publisher(ev)`, marks it published (`0`
return) or schedules retry/dead-letter (`< 0` return), records OTel counters, and returns `1`
if an event was processed or `0` if none was due.

- Returns `result == 0 or result == 1`
- Unchecked: `executes SQLite outbox relay + closure dispatch; verified by jobs E2E suite`

### `sqlite_outbox_relay_run(db: ext/sqlite/db::SqliteDb, sup: ext/host/worker::Supervisor, policy: ext/jobs/core::RetryPolicy, metrics: ext/jobs/otel::JobOtelMetrics, poll_interval_ms: int, max_events: int, publisher: OutboxPublishFn) -> int`

Runs a `SIGINT`/`SIGTERM`-aware supervised SQLite outbox relay loop returning total events
processed (`>= 0`).

- Returns `result >= 0`
- Unchecked: `runs supervised SQLite outbox relay loop; verified by jobs E2E suite`

### `pg_worker_poll_once(conn: ext/postgres/client::PgConn, queue: bytes, worker_id: bytes, policy: ext/jobs/core::RetryPolicy, metrics: ext/jobs/otel::JobOtelMetrics, batch: ext/otel/span::SpanBatch, parent: ext/otel/context::TraceCtx, handler: JobHandlerFn, now_ms: int, seed: int) -> int`

PostgreSQL `FOR UPDATE SKIP LOCKED` counterpart of `sqlite_worker_poll_once`: claims one due job,
executes `handler(job)`, records completion or retry/DLQ + OTel span/metrics, and returns `1` if
processed or `0` if idle.

- Returns `result == 0 or result == 1`
- Unchecked: `executes PostgreSQL SKIP LOCKED worker poll + OTel; verified by jobs E2E suite`

### `pg_outbox_relay_once(conn: ext/postgres/client::PgConn, policy: ext/jobs/core::RetryPolicy, metrics: ext/jobs/otel::JobOtelMetrics, publisher: OutboxPublishFn, now_ms: int, seed: int) -> int`

PostgreSQL `FOR UPDATE SKIP LOCKED` counterpart of `sqlite_outbox_relay_once`: relays one due
outbox event via `publisher(ev)`, marks published or retry/DLQ, updates OTel metrics, and returns
`1` if processed or `0` if idle.

- Returns `result == 0 or result == 1`
- Unchecked: `executes PostgreSQL SKIP LOCKED outbox relay; verified by jobs E2E suite`
