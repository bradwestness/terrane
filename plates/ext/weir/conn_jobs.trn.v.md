# ext/weir/conn_jobs

Thin, opt-in durable queue & transactional outbox connector adapter (`ext/weir/conn_jobs`) wiring
`ext/jobs/sqlite_store` into `ext/weir/host` as a pluggable fault-isolated `SourcePollFn` durable
job consumer and a durable `SinkWriteFn` outbox/DLQ writer.

## Permissions
- Only: `alloc, async, clock, fs, io, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/async` (allow: `alloc, async`)
- `std/time` (allow: `alloc, clock`)
- `ext/sqlite` (allow: `alloc, fs, io`)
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
- Pass `sqlite_jobs_source_poll(weir_host_ingestor(h), db_dir, db_file, queue, worker_id, lease_ms, signal_id)` to `weir_host_spawn_source` to durably drain `ext/jobs` tasks through Weir's rules engine and stocks.
- Pass `sqlite_outbox_sink_write(db_dir, db_file, topic)` as a resilient Weir sink or durable DLQ sink so events shed during downstream outages are safely persisted to `_terrane_outbox` for replay.

## Behavior

### `sqlite_jobs_source_poll(ingest: ext/weir/envelope::IngestFn, db_dir: bytes, db_file: bytes, queue: bytes, worker_id: bytes, lease_ms: int, signal_id: bytes) -> ext/weir/envelope::SourcePollFn`
Creates a fault-isolated `ext/jobs` SQLite durable queue consumer closure for
`weir_host_spawn_source`. Opens/migrates `(db_dir, db_file)` safely inside each poll step, claims
the next due job from `queue`, routes its payload through `ingest(ev)`, and marks the job
completed (or failed with backoff on routing error). Returns `0` when idle, `1` when a job was
processed, or `STEP_TRANSIENT` (`-1`) on SQLite I/O error.
- Unchecked: `constructs SQLite durable jobs SourcePollFn closure; covered by E2E multi-source tests`

### `sqlite_outbox_sink_write(db_dir: bytes, db_file: bytes, topic: bytes) -> ext/weir/envelope::SinkWriteFn`
Creates a durable transactional-outbox `SinkWriteFn` closure backed by `ext/jobs/sqlite_store`.
Persists `(topic, RouteResult.out_key, RouteResult.out_payload)` into `_terrane_outbox` in
`(db_dir, db_file)` (ideal for guaranteed downstream relay or durable DLQ capture), retrying
boundedly on transient SQLite lock/sharing contention before failing. Returns `0` on durable
commit or `-1` on SQLite failure.
- Unchecked: `constructs SQLite durable outbox SinkWriteFn closure; covered by E2E multi-source tests`
