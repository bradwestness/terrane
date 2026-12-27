# ext/jobs/sql_codec

Pure (`Only: alloc`) portable SQL schema DDL and parameterized query builders for both SQLite
(`ext/sql/driver::DIALECT_SQLITE = 1`) and PostgreSQL (`ext/sql/driver::DIALECT_POSTGRES = 2`),
covering `_terrane_jobs` (with active idempotency partial unique index and `FOR UPDATE SKIP LOCKED`
atomic claiming on PostgreSQL) and `_terrane_outbox` (transactional outbox).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `ext/sql` (allow: `alloc`)

## Constants
- `JOBS_MIGRATION_VERSION = 9001`

## Limits
- Wasm size: <= 24 KB
- Memory: <= 512 KB
- Fuel: <= 2,000,000
- Max fn params: <= 8
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Behavior

### `jobs_schema_ddl(dialect: int) -> bytes`

Returns the idempotent `CREATE TABLE IF NOT EXISTS` and index DDL for `_terrane_jobs` and
`_terrane_outbox` tailored to `dialect` (`DIALECT_SQLITE = 1` or `DIALECT_POSTGRES = 2`), or
empty bytes for unsupported dialects.

- When `dialect == 1 or dialect == 2`, returns `len(result) >= 128`
- When `dialect != 1 and dialect != 2`, returns `len(result) == 0`

### `jobs_sql_enqueue(dialect: int) -> bytes`

Returns the parameterized `INSERT INTO _terrane_jobs (...) VALUES (...)` query for `dialect`
(`?1..?10` for SQLite, `$1..$10 ... RETURNING id` for PostgreSQL).

- When `dialect == 1 or dialect == 2`, returns `len(result) >= 64`

### `jobs_sql_find_active_idem(dialect: int) -> bytes`

Returns the parameterized query selecting an active (`status IN (0, 1)`) job id matching
`(queue, idempotency_key)`.

- When `dialect == 1 or dialect == 2`, returns `len(result) >= 32`

### `jobs_sql_claim_pg() -> bytes`

Returns PostgreSQL's single-round-trip `FOR UPDATE SKIP LOCKED` CTE query atomically claiming
the highest-priority due `Pending` job for `(queue=$1, now_ms=$2, worker_id=$3, lease_until_ms=$4)`.

- Returns `len(result) >= 128`

### `jobs_sql_claim_select_sqlite() -> bytes`

Returns SQLite's parameterized `SELECT` choosing the next highest-priority due `Pending` job
inside an immediate transaction.

- Returns `len(result) >= 64`

### `jobs_sql_claim_update(dialect: int) -> bytes`

Returns the parameterized `UPDATE _terrane_jobs SET status = 1, attempt = attempt + 1, ...`
statement transitioning a claimed job to `Running`.

- When `dialect == 1 or dialect == 2`, returns `len(result) >= 48`

### `jobs_sql_heartbeat(dialect: int) -> bytes`

Returns the parameterized lease-extension `UPDATE` guarded by `id`, `status = 1`, and `worker_id`.

- When `dialect == 1 or dialect == 2`, returns `len(result) >= 48`

### `jobs_sql_complete(dialect: int) -> bytes`

Returns the parameterized `UPDATE` marking a `Running` job `Completed` (`status = 2`) for its
owning `worker_id`.

- When `dialect == 1 or dialect == 2`, returns `len(result) >= 48`

### `jobs_sql_fail(dialect: int) -> bytes`

Returns the parameterized `UPDATE` transitioning a failed `Running` job to `Pending` (`0`) or
`DeadLetter` (`3`) with next `run_at_ms` and `last_error`.

- When `dialect == 1 or dialect == 2`, returns `len(result) >= 48`

### `jobs_sql_select_expired(dialect: int) -> bytes`

Returns the parameterized `SELECT id, attempt, max_attempts` query finding `Running` jobs whose
`lease_until_ms <= now_ms`.

- When `dialect == 1 or dialect == 2`, returns `len(result) >= 32`

### `jobs_sql_reclaim_one(dialect: int) -> bytes`

Returns the parameterized `UPDATE` reclaiming a single lease-expired `Running` job back to
`Pending` (`0`) or `DeadLetter` (`3`).

- When `dialect == 1 or dialect == 2`, returns `len(result) >= 48`

### `jobs_sql_requeue_dlq(dialect: int) -> bytes`

Returns the parameterized `UPDATE` replaying a `DeadLetter` (`3`) job back to `Pending` (`0`)
with `attempt = 0`.

- When `dialect == 1 or dialect == 2`, returns `len(result) >= 48`

### `jobs_sql_cancel(dialect: int) -> bytes`

Returns the parameterized `UPDATE` cancelling a `Pending` (`0`) job (`status = 4`).

- When `dialect == 1 or dialect == 2`, returns `len(result) >= 32`

### `jobs_sql_stats(dialect: int) -> bytes`

Returns the parameterized `SELECT status, COUNT(*)` aggregate query for a queue (or all queues
when queue is empty).

- When `dialect == 1 or dialect == 2`, returns `len(result) >= 32`

### `jobs_sql_list_dlq(dialect: int) -> bytes`

Returns the parameterized `SELECT` listing `DeadLetter` jobs ordered newest-first with `LIMIT`.

- When `dialect == 1 or dialect == 2`, returns `len(result) >= 48`

### `outbox_sql_insert(dialect: int) -> bytes`

Returns the parameterized `INSERT INTO _terrane_outbox (...)` query (`RETURNING id` on PostgreSQL).

- When `dialect == 1 or dialect == 2`, returns `len(result) >= 64`

### `outbox_sql_claim_pg() -> bytes`

Returns PostgreSQL's `FOR UPDATE SKIP LOCKED` query claiming one due pending outbox event.

- Returns `len(result) >= 64`

### `outbox_sql_select_due_sqlite() -> bytes`

Returns SQLite's parameterized `SELECT` fetching the next due pending outbox event.

- Returns `len(result) >= 64`

### `outbox_sql_mark_published(dialect: int) -> bytes`

Returns the parameterized `UPDATE` marking an outbox event `Published` (`status = 1`).

- When `dialect == 1 or dialect == 2`, returns `len(result) >= 32`

### `outbox_sql_mark_failed(dialect: int) -> bytes`

Returns the parameterized `UPDATE` scheduling outbox retry or dead-lettering after publish failure.

- When `dialect == 1 or dialect == 2`, returns `len(result) >= 48`
