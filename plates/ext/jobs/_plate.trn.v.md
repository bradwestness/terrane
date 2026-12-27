# ext/jobs

Durable, Z3-verified **Background Job Queues & Transactional Outbox** (`plates/ext/jobs`) for
Terrane services, **Pave** web/desktop/mobile apps, and **Weir** event-flow topologies.

Provides:
- **`ext/jobs/core` (`Only: alloc`):** Exhaustively verified job lifecycle FSM (Mermaid
  `stateDiagram-v2`), Z3-proved bounded exponential backoff + deterministic jitter (`RetryPolicy`),
  queue/kind/idempotency validators, typed `JobRecord`/`OutboxRecord`/`JobOutcome`/`JobStats`
  structures, and RFC 8259 JSON formatters.
- **`ext/jobs/sql_codec` (`Only: alloc`):** Zero-interpolation parameterized SQLite & PostgreSQL
  DDL (`_terrane_jobs` with active idempotency partial unique index + `_terrane_outbox`) and query
  builders (including PostgreSQL single-round-trip `FOR UPDATE SKIP LOCKED` atomic claims).
- **`ext/jobs/sqlite_store` (`Only: alloc, io, fs`):** Embedded zero-dependency SQLite 3.55.0
  durable job queue & transactional outbox adapter built on `ext/sqlite/{db,migrate}`—supports
  atomic domain + job/outbox commits inside callers' `with_tx` transactions, lease expiry recovery,
  and DLQ inspection/replay.
- **`ext/jobs/pg_store` (`Only: alloc, clock, fs, net, rng`):** Horizontally scalable multi-pod
  PostgreSQL v3.0 durable job queue & transactional outbox adapter using `FOR UPDATE SKIP LOCKED`
  over `ext/postgres/{client,migrate,wire}`.
- **`ext/jobs/otel` (`Only: alloc, async, clock, io, rng`):** OpenTelemetry tracing spans,
  lock-free Prometheus counters/gauges/latency histograms, and batched OTLP/HTTP JSON exports.
- **`ext/jobs/runner` (`Only: alloc, async, clock, fs, http, io, net, rng`):** `SIGINT`/`SIGTERM`-aware
  supervised worker & transactional outbox relay loops built on `ext/host/worker::Supervisor`.

## Permissions
- Only: `alloc, async, clock, fs, http, io, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/time` (allow: `alloc, clock`)
- `ext/sql` (allow: `alloc`)
- `ext/sqlite` (allow: `alloc, io, fs`)
- `ext/postgres` (allow: `alloc, clock, fs, net, rng`)
- `ext/host` (allow: `alloc, async, clock, fs, http, io, net, rng`)
- `ext/otel` (allow: `alloc, async, clock, io, rng`)

## Limits
- Wasm size: <= 352 KB
- Memory: <= 8 MB
- Fuel: <= 50,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked
