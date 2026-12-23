# ext/sql

Common SQL dialect, parameterized-placeholder, read/write safety, and typed bind-parameter
substrate shared across `ext/sqlite`, `ext/postgres`, `terrane gen db`, and upcoming
`ext/mysql` / `ext/mssql` drivers.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 512 KB
- Fuel: <= 1,000,000
- Overflow: checked
