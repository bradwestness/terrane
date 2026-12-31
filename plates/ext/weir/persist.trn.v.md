# ext/weir/persist

Crash-surviving **Persistent SQLite DLQ & Automatic Stock Checkpointing** (`ext/weir/persist`,
`Only: alloc, fs, io`) backed by embedded zero-dependency `ext/sqlite/db`. Persists dead-lettered
Weir events with `attempt_count`, `max_attempts`, and automatic **poison-pill** tagging across
process restarts, and saves/restores `WeirEngine` stock snapshots so services resume with exact
mass conservation (`engine_is_conserved(eng) == true`) on startup.

## Permissions
- Only: `alloc, fs, io`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `ext/sqlite` (allow: `alloc, fs, io`)
- `ext/weir/runtime` (allow: `alloc`)

## Limits
- Wasm size: <= 352 KB
- Memory: <= 8 MB
- Fuel: <= 20,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Call `persist_init(db)` once on startup (with `ext/sqlite/db::open_file` + `configure_production` in production, or `open_memory` in tests).
- Call `persist_checkpoint_restore(db, service_name, eng)` on startup to restore the latest persisted stock snapshot before spawning sources, and `persist_checkpoint_save(db, service_name, eng, now_ms)` periodically or on graceful shutdown.
- Push failed/shed events via `persist_dlq_push` (automatically flagging `poison = 1` once `attempt_count >= max_attempts`), inspect with `persist_dlq_list_json`, replay via `persist_dlq_take_by_id`, or permanently delete poison pills with `persist_dlq_discard`.

## Behavior

### `persist_init(db: ext/sqlite/db::SqliteDb) -> bool`
Creates the `weir_dlq` and `weir_stock_checkpoints` tables and indexes idempotently in `db`.
- Unchecked: `executes SQLite DDL over WASI handle; covered by E2E suite`

### `persist_dlq_push(db: ext/sqlite/db::SqliteDb, signal_id: bytes, reason: bytes, key: bytes, amount: int, payload: bytes, headers_kv: bytes, attempt_count: int, max_attempts: int, ts_ms: int) -> int`
Persists one dead-lettered event into `weir_dlq` using parameterized SQLite bindings (SQL-injection
safe), setting `poison = 1` automatically when `attempt_count >= max_attempts`. Returns the
inserted row ID (`>= 1`) or `-1` on error.
- Returns `result >= -1`
- Unchecked: `executes parameterized SQLite INSERT over WASI handle; covered by E2E suite`

### `persist_dlq_count(db: ext/sqlite/db::SqliteDb) -> int`
Returns total rows currently stored in `weir_dlq` (`>= 0`).
- Returns `result >= 0`
- Unchecked: `queries SQLite COUNT(*); covered by E2E suite`

### `persist_dlq_poison_count(db: ext/sqlite/db::SqliteDb) -> int`
Returns total poison-pill rows (`poison = 1`) currently stored in `weir_dlq` (`>= 0`).
- Returns `result >= 0`
- Unchecked: `queries SQLite COUNT(*) WHERE poison = 1; covered by E2E suite`

### `persist_dlq_list_json(db: ext/sqlite/db::SqliteDb, limit: int) -> bytes`
Serializes up to `clamp(limit, 1, 512)` oldest persisted DLQ rows as RFC 8259 JSON
`{"count":N,"poison_count":P,"items":[...]}`.
- Returns `len(result) >= 2`
- Unchecked: `queries SQLite weir_dlq rows into JSON; covered by E2E suite`

### `persist_dlq_take_by_id(db: ext/sqlite/db::SqliteDb, id: int) -> PersistDlqItem`
Loads and removes persisted DLQ row `id` from `weir_dlq`, returning `result.id == id` (with
`attempt_count`, `max_attempts`, and `poison`), or an empty `PersistDlqItem` (`result.id == 0`)
if absent.
- Returns `result.id >= 0`
- Unchecked: `reads and deletes SQLite weir_dlq row; covered by E2E suite`

### `persist_dlq_discard(db: ext/sqlite/db::SqliteDb, id: int) -> bool`
Permanently deletes row `id` from `weir_dlq`, returning `true` iff a row was deleted.
- Unchecked: `executes parameterized SQLite DELETE; covered by E2E suite`

### `persist_checkpoint_save(db: ext/sqlite/db::SqliteDb, service_name: bytes, eng: ext/weir/runtime::WeirEngine, ts_ms: int) -> bool`
Serializes `eng` via `engine_snapshot_json` and stores a durable checkpoint row in
`weir_stock_checkpoints`.
- Unchecked: `persists WeirEngine JSON snapshot in SQLite; covered by E2E suite`

### `persist_checkpoint_restore(db: ext/sqlite/db::SqliteDb, service_name: bytes, eng: ext/weir/runtime::WeirEngine) -> int`
Loads the most recent persisted checkpoint for `service_name` from `weir_stock_checkpoints` and
restores all matching stock levels into `eng` via `engine_restore_snapshot_json` while preserving
exact mass conservation (`engine_is_conserved(eng) == true`). Returns the count of restored stocks
(`>= 0`).
- Returns `result >= 0`
- Unchecked: `restores latest SQLite stock snapshot into live WeirEngine; covered by E2E suite`
