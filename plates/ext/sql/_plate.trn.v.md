# ext/sql

Common SQL dialect, parameterized-placeholder, read/write safety, typed bind-parameter substrate,
fluent parameterized query builder (`ext/sql/query`), and cross-dialect schema migration planner
(`ext/sql/migrate`) shared across `ext/sqlite`, `ext/postgres`, `ext/mysql`, `ext/mssql`, and
`terrane gen db`.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 1 MB
- Fuel: <= 1,500,000
- Max file lines: <= 500
- Overflow: checked
