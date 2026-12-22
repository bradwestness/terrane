# ext/postgres/migrate

Transactional, SHA-256 checksum-verified PostgreSQL schema migration runner
(`_terrane_migrations`) built on `ext/postgres/client`.

## Permissions
- Only: `alloc, net`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/net` (allow: `alloc, net`)

## Constants
- `MIGRATE_ALREADY_APPLIED = 0`
- `MIGRATE_APPLIED = 1`
- `MIGRATE_ERR_SQL = -1`
- `MIGRATE_ERR_CHECKSUM = -2`
- `MIGRATE_ERR_INVALID = -3`

## Limits
- Wasm size: <= 256 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Behavior

### `pg_ensure_migrations_table(conn: ext/postgres/client::PgConn) -> bool`

Creates `_terrane_migrations (version BIGINT PRIMARY KEY, name TEXT NOT NULL, checksum TEXT NOT NULL)`
if it does not already exist.

### `pg_current_version(conn: ext/postgres/client::PgConn) -> int`

Returns the highest applied migration version (`>= 0`), or `-1` on error.

### `pg_apply_migration(conn: ext/postgres/client::PgConn, version: int, name: bytes, sql: bytes) -> int`

Idempotently applies migration `version` (`> 0`) inside a PostgreSQL transaction using
`SHA-256(sql)` hex as its checksum. Returns `0` if already applied with matching checksum, `-2` on
checksum tamper/drift, `1` if newly applied, `-1` on SQL error (rolled back), or `-3` on invalid
arguments.
