# integration/ffi/odbc/main

Real-library integration suite exercising `ffi/odbc` against genuine `unixODBC` (`libodbc.so.2`)
and a live ODBC 3.x driver (`SQLite3` via `libsqliteodbc` or PostgreSQL via `odbc-postgresql`).

## Permissions
- Only: `alloc, clock, fs, io, ffi`

## Dependencies
- `std/core` (allow: `pure`)
- `std/cli` (allow: `alloc`)
- `ffi/odbc` (allow: `alloc, ffi`)

## Behavior

### `main() -> int`
Connects using `--conn <connection_string>` (8-arg `SQLDriverConnect`), creates a table, inserts
rows, executes a 10-arg `SQLBindParameter` CEL query (`odbc_query_cel`), fetches and verifies
typed `i64`/`text` columns, and returns `0` on success.
- Unchecked: `live real-library unixODBC integration suite`
