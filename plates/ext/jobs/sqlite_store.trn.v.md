# ext/jobs/sqlite_store

Embedded zero-dependency SQLite 3.55.0 durable background job queue & transactional outbox
storage adapter (`ext/jobs/sqlite_store`) built on `ext/sqlite/{db,migrate}` and
`ext/jobs/{core,sql_codec}`.

Supports atomic domain + job/outbox writes inside callers' `ext/sqlite/db::with_tx` transactions,
idempotency-key deduplication, priority/delayed scheduling, atomic `BEGIN IMMEDIATE` claiming,
lease heartbeats, expired-lease crash recovery, exponential-backoff retries, dead-letter queue
inspection/replay, and transactional outbox relaying.

## Permissions
- Only: `alloc, io, fs`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/fs` (allow: `alloc, fs`)
- `std/json` (allow: `alloc`)
- `ext/sql` (allow: `alloc`)
- `ext/sqlite` (allow: `alloc, io, fs`)
- `ext/jobs/core` (allow: `alloc`)
- `ext/jobs/sql_codec` (allow: `alloc`)

## Limits
- Wasm size: <= 352 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Call `sqlite_jobs_migrate(db)` once after `ext/sqlite/migrate::configure_production(db, 5000)`.
- Call `sqlite_jobs_enqueue(...)` or `sqlite_outbox_insert(...)` inside your own `ext/sqlite/db::with_tx` transaction so domain state mutations and background jobs/outbox events commit or roll back atomically.

## Behavior

### `sqlite_jobs_migrate(db: ext/sqlite/db::SqliteDb) -> int`

Idempotently applies the SHA-256-verified `_terrane_jobs` and `_terrane_outbox` schema migration
(version `9001`). Returns `1` if newly applied, `0` if already applied, or `< 0` on error.

- Unchecked: `runs SQLite DDL migration via ext/sqlite/migrate; verified by jobs E2E suite`

### `sqlite_jobs_enqueue(db: ext/sqlite/db::SqliteDb, queue: bytes, kind: bytes, payload: bytes, idempotency_key: bytes, priority: int, run_at_ms: int, max_attempts: int, now_ms: int) -> int`

Enqueues a durable job (safe to call inside an active `with_tx` transaction). If `idempotency_key`
is non-empty and an active (`Pending` or `Running`) job with the same `(queue, idempotency_key)`
already exists, returns that existing job ID without inserting a duplicate. Returns the positive
job ID (`> 0`), or `-1` on invalid arguments or SQL error.

- Unchecked: `inserts/deduplicates durable job in SqliteDb; verified by jobs E2E suite`

### `sqlite_jobs_claim(db: ext/sqlite/db::SqliteDb, queue: bytes, worker_id: bytes, lease_ms: int, now_ms: int) -> ext/jobs/core::JobRecord`

Atomically claims the highest-priority due `Pending` job (`run_at_ms <= now_ms`) from `queue`
inside a `BEGIN IMMEDIATE` transaction, increments `attempt`, sets `status = JOB_RUNNING`, and
assigns `lease_until_ms = now_ms + lease_ms`. Returns a `JobRecord` with `id == 0` if no job is due.

- Unchecked: `executes atomic SQLite claim transaction; verified by jobs E2E suite`

### `sqlite_jobs_heartbeat(db: ext/sqlite/db::SqliteDb, job_id: int, worker_id: bytes, lease_ms: int, now_ms: int) -> bool`

Extends the lease of a `Running` job owned by `worker_id` to `now_ms + lease_ms`.

- Unchecked: `updates SQLite lease_until_ms for owning worker; verified by jobs E2E suite`

### `sqlite_jobs_complete(db: ext/sqlite/db::SqliteDb, job_id: int, worker_id: bytes, now_ms: int) -> bool`

Marks a `Running` job owned by `worker_id` as `JOB_COMPLETED` (`2`).

- Unchecked: `marks SQLite job completed; verified by jobs E2E suite`

### `sqlite_jobs_fail(db: ext/sqlite/db::SqliteDb, job_id: int, worker_id: bytes, attempt: int, max_attempts: int, error_msg: bytes, fatal: bool, policy: ext/jobs/core::RetryPolicy, now_ms: int, seed: int) -> int`

Records a job execution failure: if `fatal` is `true` or `attempt >= max_attempts`, transitions
the job to `JOB_DEAD_LETTER` (`3`); otherwise schedules a retry (`JOB_PENDING = 0`) at
`compute_next_run_at(policy, attempt, now_ms, seed)`. Returns the new status (`0` or `3`), or `-1`
if the job was not owned/running.

- Unchecked: `updates SQLite job retry/DLQ state; verified by jobs E2E suite`

### `sqlite_jobs_reclaim_expired(db: ext/sqlite/db::SqliteDb, policy: ext/jobs/core::RetryPolicy, now_ms: int, seed: int) -> int`

Sweeps up to 64 `Running` jobs whose `lease_until_ms <= now_ms` (from crashed workers), returning
each to `JOB_PENDING` (with backoff) or `JOB_DEAD_LETTER` if `attempt >= max_attempts`. Returns
the number of reclaimed jobs (`>= 0`).

- Unchecked: `reclaims lease-expired SQLite jobs; verified by jobs E2E suite`

### `sqlite_jobs_requeue_dlq(db: ext/sqlite/db::SqliteDb, job_id: int, now_ms: int) -> bool`

Replays a `JOB_DEAD_LETTER` (`3`) job back to `JOB_PENDING` (`0`) with `attempt = 0` and
`run_at_ms = now_ms`.

- Unchecked: `requeues SQLite DLQ job; verified by jobs E2E suite`

### `sqlite_jobs_cancel(db: ext/sqlite/db::SqliteDb, job_id: int, now_ms: int) -> bool`

Cancels a `JOB_PENDING` (`0`) job (`JOB_CANCELLED = 4`).

- Unchecked: `cancels pending SQLite job; verified by jobs E2E suite`

### `sqlite_jobs_stats(db: ext/sqlite/db::SqliteDb, queue: bytes) -> ext/jobs/core::JobStats`

Aggregates per-state job counts for `queue` (or across all queues when `queue` is empty).

- Unchecked: `queries SQLite job state counts; verified by jobs E2E suite`

### `sqlite_jobs_dlq_json(db: ext/sqlite/db::SqliteDb, queue: bytes, limit: int) -> bytes`

Returns an RFC 8259 JSON array of dead-lettered jobs for `queue` (or all queues when empty),
ordered newest-first up to `limit` (`1..=100`).

- Unchecked: `queries SQLite DLQ rows and formats JSON; verified by jobs E2E suite`

### `sqlite_outbox_insert(db: ext/sqlite/db::SqliteDb, topic: bytes, partition_key: bytes, payload: bytes, headers_json: bytes, max_attempts: int, now_ms: int) -> int`

Stages an event in `_terrane_outbox` (designed to run inside your domain `with_tx` transaction)
for reliable asynchronous relay to Kafka, NATS, AMQP, Weir, or webhooks. Returns positive outbox
ID (`> 0`) or `-1` on error.

- Unchecked: `inserts transactional outbox row in SqliteDb; verified by jobs E2E suite`

### `sqlite_outbox_claim_one(db: ext/sqlite/db::SqliteDb, now_ms: int) -> ext/jobs/core::OutboxRecord`

Returns the next due `OUTBOX_PENDING` event (`next_attempt_ms <= now_ms`), or an empty record
(`id == 0`) if none is due.

- Unchecked: `reads due SQLite outbox row; verified by jobs E2E suite`

### `sqlite_outbox_mark_published(db: ext/sqlite/db::SqliteDb, outbox_id: int, now_ms: int) -> bool`

Marks a pending outbox event as `OUTBOX_PUBLISHED` (`1`).

- Unchecked: `updates SQLite outbox row to published; verified by jobs E2E suite`

### `sqlite_outbox_mark_failed(db: ext/sqlite/db::SqliteDb, outbox_id: int, attempts: int, max_attempts: int, error_msg: bytes, policy: ext/jobs/core::RetryPolicy, now_ms: int, seed: int) -> int`

Records an outbox relay failure, scheduling exponential backoff or transitioning to
`OUTBOX_DEAD_LETTER` (`2`) once `attempts + 1 >= max_attempts`. Returns new status (`0` or `2`),
or `-1` on error.

- Unchecked: `updates SQLite outbox retry/DLQ state; verified by jobs E2E suite`

### `sqlite_outbox_pending_count(db: ext/sqlite/db::SqliteDb) -> int`

Returns the number of pending (`status = 0`) events currently waiting in `_terrane_outbox`.

- Unchecked: `queries SQLite pending outbox count; verified by jobs E2E suite`
