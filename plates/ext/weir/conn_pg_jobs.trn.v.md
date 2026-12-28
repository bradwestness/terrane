# ext/weir/conn_pg_jobs

Thin, opt-in PostgreSQL durable job queue & transactional outbox connector adapter
(`ext/weir/conn_pg_jobs`) wiring `ext/jobs/pg_store` (`FOR UPDATE SKIP LOCKED`) into
`ext/weir/host` as a pluggable fault-isolated `SourcePollFn` consumer and resilient
`SinkWriteFn` outbox/DLQ writer for multi-pod production services.

## Permissions
- Only: `alloc, async, clock, fs, io, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/time` (allow: `alloc, clock`)
- `ext/postgres` (allow: `alloc, clock, fs, net, rng`)
- `ext/jobs` (allow: `alloc, async, clock, fs, http, io, net, rng`)
- `ext/weir/envelope` (allow: `alloc`)

## Limits
- Wasm size: <= 352 KB
- Memory: <= 8 MB
- Fuel: <= 20,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Pass `pg_jobs_source_poll(weir_host_ingestor(h), cfg, queue, worker_id, lease_ms, signal_id)` to `weir_host_spawn_source` to durably claim and route PostgreSQL `FOR UPDATE SKIP LOCKED` jobs across horizontally scaled Weir pods.
- Pass `pg_outbox_sink_write(cfg, topic)` as a resilient Weir sink or durable DLQ sink so events shed during downstream broker outages are committed safely to PostgreSQL `_terrane_outbox`.

## Behavior

### `pg_jobs_source_poll(ingest: ext/weir/envelope::IngestFn, cfg: ext/postgres/client::PgConfig, queue: bytes, worker_id: bytes, lease_ms: int, signal_id: bytes) -> ext/weir/envelope::SourcePollFn`
Creates a fault-isolated PostgreSQL `ext/jobs/pg_store` durable queue consumer closure for
`weir_host_spawn_source`. Connects to PostgreSQL, ensures `_terrane_jobs` / `_terrane_outbox`
exist, atomically claims the next due job from `queue` via `FOR UPDATE SKIP LOCKED`, routes its
payload through `ingest(ev)`, and marks the job completed (or schedules exponential-backoff retry
on routing failure). Returns `0` when idle, `1` when a job was processed, or `STEP_TRANSIENT`
(`-1`) on PostgreSQL connection/query failure so `WeirHost`'s per-worker circuit breaker isolates
the outage.
- Unchecked: `constructs live PostgreSQL SourcePollFn closure; covered by OrderHub E2E suite`

### `pg_outbox_sink_write(cfg: ext/postgres/client::PgConfig, topic: bytes) -> ext/weir/envelope::SinkWriteFn`
Creates a durable PostgreSQL transactional-outbox `SinkWriteFn` closure backed by
`ext/jobs/pg_store`. Persists `(topic, RouteResult.out_key, RouteResult.out_payload)` into
`_terrane_outbox` and returns `0` on durable commit or `-1` on PostgreSQL failure.
- Unchecked: `constructs live PostgreSQL outbox SinkWriteFn closure; covered by OrderHub E2E suite`
