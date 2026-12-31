# ext/sql/tests/sql_v1_2_suite

Native test suite for `ext/sql/query` (dialect-aware parameterized `SELECT`/`INSERT`/`UPDATE`/`DELETE`,
identifier injection rejection, pagination) and `ext/sql/migrate` (cross-dialect `schema_migrations`
DDL, BLAKE3 checksums, pending-version planning, and drift detection).

## Permissions
- Only: `alloc`

## Dependencies
- `std` (allow: `alloc`)
- `ext/sql` (allow: `alloc`)

## Tests

### `test_query_builder_all_dialects_and_injection() -> bool`
Verifies `SELECT`/`INSERT`/`UPDATE`/`DELETE` placeholder emission (`?1`, `$1`, `?`, `@p1`), `ORDER BY`, `LIMIT`/`OFFSET` vs MSSQL `OFFSET...FETCH NEXT`, `params` TLV counts/values, and injection rejection.

### `test_cross_dialect_migrate_ddl_and_drift() -> bool`
Verifies `migration_table_ddl` across SQLite/Postgres/MySQL/MSSQL, `migration_record_insert`, pending planning in `migration_plan_diff`, and BLAKE3 checksum mismatch detection.
