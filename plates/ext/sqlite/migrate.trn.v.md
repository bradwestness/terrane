# ext/sqlite/migrate

Production SQLite pragma presets (WAL, `busy_timeout`, `synchronous=NORMAL`, `foreign_keys=ON`)
and transactional, SHA-256 checksum-verified schema migration runner (`_terrane_migrations`).

## Permissions
- Only: `alloc, io, fs`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/fs` (allow: `alloc, fs`)

## Constants
- `MIGRATE_ALREADY_APPLIED = 0`
- `MIGRATE_APPLIED = 1`
- `MIGRATE_ERR_SQL = -1`
- `MIGRATE_ERR_CHECKSUM = -2`
- `MIGRATE_ERR_INVALID = -3`

## Limits
- Wasm size: <= 320 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Behavior

### `configure_production(db: ext/sqlite/db::SqliteDb, busy_timeout_ms: int) -> bool`

Applies production single-node SQLite settings: `PRAGMA journal_mode=WAL`,
`PRAGMA synchronous=NORMAL`, `PRAGMA foreign_keys=ON`, and `PRAGMA busy_timeout=<ms>`
(clamped to `0..=600000`).

### `ensure_migrations_table(db: ext/sqlite/db::SqliteDb) -> bool`

Creates the `_terrane_migrations (version INTEGER PRIMARY KEY, name TEXT NOT NULL, checksum TEXT NOT NULL)`
tracking table if it does not already exist.

### `current_version(db: ext/sqlite/db::SqliteDb) -> int`

Returns the highest applied migration version (`>= 0`), or `-1` if `db` is closed or the table
cannot be queried.

### `apply_migration(db: ext/sqlite/db::SqliteDb, version: int, name: bytes, sql: bytes) -> int`

Idempotently applies version `version` (`> 0`) inside a `BEGIN IMMEDIATE ... COMMIT` transaction
using `SHA-256(sql)` hex as the migration checksum. Returns `MIGRATE_ALREADY_APPLIED` (`0`) if
`version` is already recorded with the same checksum, `MIGRATE_ERR_CHECKSUM` (`-2`) if recorded
with a different checksum (tamper/drift), `MIGRATE_APPLIED` (`1`) if `sql` succeeded and was
recorded atomically, `MIGRATE_ERR_SQL` (`-1`) if SQL execution failed (rolled back), or
`MIGRATE_ERR_INVALID` (`-3`) for invalid arguments.

### `apply_migrations_pack(db: ext/sqlite/db::SqliteDb, packed_specs: bytes) -> int`

Applies a batch of migrations encoded as `\x1e`-separated records of
`<version>\x1f<name>\x1f<sql>`, returning the total count of newly applied migrations (`>= 0`)
or a negative `MIGRATE_ERR_*` code on the first failure.

### `checkpoint_wal(db: ext/sqlite/db::SqliteDb) -> bool`

Runs `PRAGMA wal_checkpoint(PASSIVE);` to flush committed WAL frames back into the primary
SQLite database file without blocking active readers (ideal on `MOBILE_EVENT_PAUSE` or desktop
hide-to-tray).

- Unchecked: `executes SQLite PRAGMA wal_checkpoint(PASSIVE) against WASI file-backed SqliteDb`

### `checkpoint_and_close(db: ext/sqlite/db::SqliteDb) -> bool`

Runs `PRAGMA wal_checkpoint(TRUNCATE);` and cleanly closes `db` so 100% of committed data rests
in the primary `.db` file with zero dangling `-wal` frames across app updates and container restarts.

- Unchecked: `executes SQLite PRAGMA wal_checkpoint(TRUNCATE) and closes SqliteDb`
