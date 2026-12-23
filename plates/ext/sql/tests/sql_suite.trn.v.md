# ext/sql/tests/sql_suite

Unit tests for `ext/sql/driver` (dialect placeholder rewriting, literal/comment skipping,
read-only SQL capability guards, safe identifier quoting, and typed parameter TLV packing).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `ext/sql` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 512 KB
- Fuel: <= 1,000,000
- Overflow: checked

## Tests

### `test_dialects_and_read_only_guard() -> bool`
Verifies placeholder rewriting across SQLite/Postgres/MySQL/MSSQL, string-literal & `--` comment
skipping, read-only SQL validation (rejecting stacked queries and writes), and identifier quoting.

### `test_typed_param_packing() -> bool`
Verifies roundtrip packing and indexed decoding of `null`, `int`, `bool`, and `text` SQL parameters.
