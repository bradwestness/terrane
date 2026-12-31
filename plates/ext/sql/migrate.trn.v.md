# ext/sql/migrate

Portable cross-dialect SQL schema migration planner & BLAKE3 checksum drift verifier (`Only: alloc`)
for SQLite (`DIALECT_SQLITE`), PostgreSQL (`DIALECT_POSTGRES`), MySQL (`DIALECT_MYSQL`), and
Microsoft SQL Server (`DIALECT_MSSQL`). Generates dialect-native `schema_migrations` DDL,
applied-version queries, parameterized recording `INSERT`s, and deterministic pending/conflict plans
so every SQL driver (`ext/sqlite`, `ext/postgres`, `ext/mysql`, `ext/mssql`) shares one verified
migration protocol.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 48 KB
- Memory: <= 1 MB
- Fuel: <= 1,500,000
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Call `migration_table_ddl(dialect, "schema_migrations")` to bootstrap the tracking table, fetch existing `<version>\t<checksum>\n` rows using `migration_select_applied_sql`, plan pending migrations & detect checksum drift with `migration_plan_diff`, and record each applied migration via `migration_record_insert`.

## Behavior

### `migration_checksum(sql: bytes) -> bytes`

Computes the canonical 64-character lowercase hexadecimal BLAKE3 digest of migration SQL `sql`.

- Returns `len(result) == 64`

| sql | returns |
| --- | --- |
| "" | "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262" |

### `migration_table_ddl(dialect: int, table_name: bytes) -> bytes`

Generates an idempotent `CREATE TABLE` DDL statement for the migration tracking table across
SQLite, PostgreSQL, MySQL, and MSSQL (defaulting `table_name` to `"schema_migrations"` when empty;
returning `""` on invalid identifier or unsupported dialect).

- Returns `len(result) >= 0`

| dialect | table_name | returns |
| --- | --- | --- |
| 0 | "schema_migrations" | "" |
| 1 | "bad;drop" | "" |
| 2 | "schema_migrations" | "CREATE TABLE IF NOT EXISTS \"schema_migrations\" (\"version\" BIGINT PRIMARY KEY, \"name\" TEXT NOT NULL, \"checksum\" TEXT NOT NULL, \"applied_at\" BIGINT NOT NULL)" |

### `migration_select_applied_sql(dialect: int, table_name: bytes) -> bytes`

Generates a portable `SELECT` statement returning `(version, checksum)` ordered by ascending
`version` (or `""` on invalid identifier or unsupported dialect).

- Returns `len(result) >= 0`

| dialect | table_name | returns |
| --- | --- | --- |
| 0 | "schema_migrations" | "" |
| 3 | "schema_migrations" | "SELECT `version`, `checksum` FROM `schema_migrations` ORDER BY `version` ASC" |

### `migration_record_insert(dialect: int, table_name: bytes, version: int, name: bytes, checksum: bytes, applied_at_sec: int) -> ext/sql/query::BuiltSql`

Builds a parameterized `INSERT INTO <table_name> (version, name, checksum, applied_at) VALUES (...)`
using `ext/sql/query` with dialect-native placeholders (`?1`, `$1`, `?`, `@p1`).

- Returns `(result.ok == false) or (len(result.sql) > 0 and len(result.params) >= 4)`

### `migration_pack_entry(version: int, name: bytes, sql: bytes) -> bytes`

Encodes a single migration definition into a `\x1e`-terminated pack record
`<version>\x1f<name>\x1f<sql>\x1e` suitable for concatenation into `migration_plan_diff`.

- Given `version > 0`
- Returns `len(result) >= 4`

### `migration_plan_diff(dialect: int, table_name: bytes, defined_pack: bytes, applied_tsv: bytes) -> MigrationPlan`

Plans pending migrations from `\x1e`-separated `<version>\x1f<name>\x1f<sql>` definitions against
newline-delimited applied `<version>\t<checksum>` rows. Enforces strictly increasing positive
versions and verifies BLAKE3 checksums for already-applied versions, returning `ok == false` with
`conflict_version > 0` if any applied migration was modified on disk.

- Returns `result.pending_count >= 0 and result.conflict_version >= 0`
