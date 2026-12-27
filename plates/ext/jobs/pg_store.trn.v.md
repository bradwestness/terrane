# ext/jobs/pg_store

Horizontally scalable multi-pod PostgreSQL v3.0 durable background job queue & transactional
outbox adapter (`ext/jobs/pg_store`) built on `ext/postgres/{client,migrate,wire}` and
`ext/jobs/{core,sql_codec}`.

Uses single-round-trip `FOR UPDATE SKIP LOCKED` CTE claiming so multiple Kubernetes pods can poll
the same queue concurrently with zero lock contention, and supports atomic domain + job/outbox
writes inside callers' `ext/postgres/client::pg_with_tx` transactions.

## Permissions
- Only: `alloc, clock, fs, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/net` (allow: `alloc, fs, net`)
- `ext/sql` (allow: `alloc`)
- `ext/postgres` (allow: `alloc, clock, fs, net, rng`)
- `ext/jobs/core` (allow: `alloc`)
- `ext/jobs/sql_codec` (allow: `alloc`)

## Limits
- Wasm size: <= 288 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Call `pg_jobs_migrate(conn)` once at service startup, call `pg_jobs_enqueue(...)` / `pg_outbox_insert(...)` inside `ext/postgres/client::pg_with_tx` for atomic transactional outbox writes, and poll `pg_jobs_claim(...)` (`FOR UPDATE SKIP LOCKED`) safely from any number of concurrent pods.

## Behavior

### `pg_jobs_migrate(conn: ext/postgres/client::PgConn) -> int`

Idempotently applies the SHA-256-verified PostgreSQL `_terrane_jobs` and `_terrane_outbox`
schema migration (version `9001`).

- Unchecked: `executes PostgreSQL DDL migration via ext/postgres/migrate; verified by jobs E2E suite`

### `pg_jobs_enqueue(conn: ext/postgres/client::PgConn, queue: bytes, kind: bytes, payload: bytes, idempotency_key: bytes, priority: int, run_at_ms: int, max_attempts: int, now_ms: int) -> int`

Enqueues a durable PostgreSQL job (safe inside `pg_with_tx`), deduplicating active
`(queue, idempotency_key)` jobs and returning positive job ID (`> 0`) or `-1` on error.

- Unchecked: `executes parameterized PostgreSQL INSERT RETURNING id; verified by jobs E2E suite`

### `pg_jobs_claim(conn: ext/postgres/client::PgConn, queue: bytes, worker_id: bytes, lease_ms: int, now_ms: int) -> ext/jobs/core::JobRecord`

Atomically claims the highest-priority due `Pending` job in a single round-trip via PostgreSQL
`FOR UPDATE SKIP LOCKED`. Returns a `JobRecord` with `id == 0` when no job is due.

- Unchecked: `executes PostgreSQL FOR UPDATE SKIP LOCKED CTE claim; verified by jobs E2E suite`

### `pg_jobs_heartbeat(conn: ext/postgres/client::PgConn, job_id: int, worker_id: bytes, lease_ms: int, now_ms: int) -> bool`

Extends the lease of a `Running` job owned by `worker_id`.

- Unchecked: `executes PostgreSQL heartbeat UPDATE; verified by jobs E2E suite`

### `pg_jobs_complete(conn: ext/postgres/client::PgConn, job_id: int, worker_id: bytes, now_ms: int) -> bool`

Marks a `Running` job owned by `worker_id` as `JOB_COMPLETED` (`2`).

- Unchecked: `executes PostgreSQL complete UPDATE; verified by jobs E2E suite`

### `pg_jobs_fail(conn: ext/postgres/client::PgConn, job_id: int, worker_id: bytes, attempt: int, max_attempts: int, error_msg: bytes, fatal: bool, policy: ext/jobs/core::RetryPolicy, now_ms: int, seed: int) -> int`

Transitions a failed `Running` job to `JOB_PENDING` (`0`) with exponential backoff or
`JOB_DEAD_LETTER` (`3`), returning the new status or `-1` on error.

- Unchecked: `executes PostgreSQL fail/DLQ UPDATE; verified by jobs E2E suite`

### `pg_jobs_reclaim_expired(conn: ext/postgres/client::PgConn, policy: ext/jobs/core::RetryPolicy, now_ms: int, seed: int) -> int`

Reclaims up to 64 lease-expired `Running` jobs back to `JOB_PENDING` or `JOB_DEAD_LETTER`,
returning the reclaimed count (`>= 0`).

- Unchecked: `executes PostgreSQL expired-lease reclaim sweep; verified by jobs E2E suite`

### `pg_jobs_requeue_dlq(conn: ext/postgres/client::PgConn, job_id: int, now_ms: int) -> bool`

Replays a `JOB_DEAD_LETTER` (`3`) job back to `JOB_PENDING` (`0`) with `attempt = 0`.

- Unchecked: `executes PostgreSQL DLQ requeue UPDATE; verified by jobs E2E suite`

### `pg_jobs_cancel(conn: ext/postgres/client::PgConn, job_id: int, now_ms: int) -> bool`

Cancels a `JOB_PENDING` (`0`) job (`JOB_CANCELLED = 4`).

- Unchecked: `executes PostgreSQL cancel UPDATE; verified by jobs E2E suite`

### `pg_jobs_stats(conn: ext/postgres/client::PgConn, queue: bytes) -> ext/jobs/core::JobStats`

Aggregates per-state job counts for `queue` (or all queues when empty).

- Unchecked: `executes PostgreSQL GROUP BY status stats query; verified by jobs E2E suite`

### `pg_outbox_insert(conn: ext/postgres/client::PgConn, topic: bytes, partition_key: bytes, payload: bytes, headers_json: bytes, max_attempts: int, now_ms: int) -> int`

Stages a transactional outbox event in `_terrane_outbox` (safe inside `pg_with_tx`), returning
the positive outbox ID (`> 0`) or `-1` on error.

- Unchecked: `executes PostgreSQL outbox INSERT RETURNING id; verified by jobs E2E suite`

### `pg_outbox_claim_one(conn: ext/postgres/client::PgConn, now_ms: int) -> ext/jobs/core::OutboxRecord`

Selects the next due pending outbox event using `FOR UPDATE SKIP LOCKED` (returning `id == 0`
when empty).

- Unchecked: `executes PostgreSQL outbox SKIP LOCKED SELECT; verified by jobs E2E suite`

### `pg_outbox_mark_published(conn: ext/postgres/client::PgConn, outbox_id: int, now_ms: int) -> bool`

Marks a pending outbox event as `OUTBOX_PUBLISHED` (`1`).

- Unchecked: `executes PostgreSQL outbox published UPDATE; verified by jobs E2E suite`

### `pg_outbox_mark_failed(conn: ext/postgres/client::PgConn, outbox_id: int, attempts: int, max_attempts: int, error_msg: bytes, policy: ext/jobs/core::RetryPolicy, now_ms: int, seed: int) -> int`

Records an outbox publish failure with backoff or transitions to `OUTBOX_DEAD_LETTER` (`2`),
returning the new status (`0` or `2`) or `-1` on error.

- Unchecked: `executes PostgreSQL outbox retry/DLQ UPDATE; verified by jobs E2E suite`
