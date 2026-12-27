# ext/jobs/tests/jobs_suite

Pure (`Only: alloc`) unit tests for `ext/jobs/core` and `ext/jobs/sql_codec`: lifecycle state
machine transitions, failure retry vs dead-letter routing, capped exponential backoff with
deterministic jitter, identifier validation, RFC 8259 JSON serialization, and SQLite/PostgreSQL
DDL & `FOR UPDATE SKIP LOCKED` query codecs.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/json` (allow: `alloc`)
- `ext/sql` (allow: `alloc`)
- `ext/jobs` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 2 MB
- Fuel: <= 10,000,000
- Overflow: checked

## Tests

### `test_job_fsm_backoff_and_validators() -> bool`
Verifies job FSM terminal rejections, DLQ replay, failure status routing, retry policy clamping,
exponential backoff & jitter bounds, and queue/kind/idempotency validators.

### `test_job_json_and_sql_codec_dialects() -> bool`
Verifies RFC 8259 JSON serialization of `JobStats`, `JobRecord`, and `OutboxRecord` plus SQLite
and PostgreSQL DDL (`_terrane_jobs`, `_terrane_outbox`), `FOR UPDATE SKIP LOCKED` claims, and
unsupported-dialect rejection.
