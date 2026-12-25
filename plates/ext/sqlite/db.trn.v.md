# ext/sqlite/db

Ergonomic, parameterized SQLite 3 database wrapper (`SqliteDb`) backed by ahead-of-time native
`ext/sqlite/wasm/sqlite3` (`sqlite3.wasm`, SQLite 3.55.0 with a custom WASI Preview 1 VFS).

## Permissions
- Only: `alloc, io, fs`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/fs` (allow: `alloc, fs`)
- `ext/sql` (allow: `alloc`)

## Constants
- `SQLITE_OK = 0`
- `SQLITE_ROW = 100`
- `SQLITE_DONE = 101`
- `COL_INT = 1`
- `COL_FLOAT = 2`
- `COL_TEXT = 3`
- `COL_BLOB = 4`
- `COL_NULL = 5`

## Limits
- Wasm size: <= 320 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Guidance
- Zero-dependency embedded SQLite 3.55.0 (`sqlite3.wasm` AOT, `Only: alloc, io, fs`). Call `ext/sqlite/migrate::configure_production(db, 5000)` on file DBs for WAL + `busy_timeout`, use `with_tx` and parameterized `prepare`/`bind_*` or `query_json_tlv`, and keep `SqliteDb`/`SqlitePool` handles outside `(arena_scope ...)` (internal Wasm memory is OS-heap safe).

## Behavior

### `open_memory() -> SqliteDb`

Opens a fresh in-memory SQLite 3 database (`":memory:"`).

### `open_file(dir: bytes, filename: bytes) -> SqliteDb`

Opens (or creates) a file-backed SQLite 3 database named `filename` inside the sandboxed WASI
preopen directory `dir`.

### `open_file_readonly(dir: bytes, filename: bytes) -> SqliteDb`

Opens an existing file-backed SQLite 3 database `filename` inside `dir` mounted read-only
(`fs_ro = true`).

### `is_open(db: SqliteDb) -> bool`

Returns `true` iff `db` holds an active open SQLite connection handle.

### `close(db: SqliteDb) -> bool`

Closes `db` and releases its SQLite connection handle.

### `last_error(db: SqliteDb) -> bytes`

Returns the last SQLite error message recorded on `db` (or empty bytes).

### `changes(db: SqliteDb) -> int`

Returns the number of rows modified by the most recent `INSERT`, `UPDATE`, or `DELETE` statement.

### `last_insert_rowid(db: SqliteDb) -> int`

Returns the `rowid` of the most recent successful `INSERT` into a rowid table.

### `exec(db: SqliteDb, sql: bytes) -> bool`

Executes one or more semicolon-separated SQL statements (ideal for schema DDL and transactions).

### `prepare(db: SqliteDb, sql: bytes) -> int`

Compiles parameterized SQL statement `sql` and returns a positive statement handle (`> 0`), or `0`
on syntax/schema error.

### `bind_null(db: SqliteDb, stmt: int, idx: int) -> bool`

Binds `NULL` to 1-based parameter `idx` on prepared statement `stmt`.

### `bind_int(db: SqliteDb, stmt: int, idx: int, val: int) -> bool`

Binds 64-bit signed integer `val` to 1-based parameter `idx` on prepared statement `stmt`.

### `bind_text(db: SqliteDb, stmt: int, idx: int, val: bytes) -> bool`

Binds UTF-8 text `val` to 1-based parameter `idx` on prepared statement `stmt` (SQL-injection-safe).

### `step(db: SqliteDb, stmt: int) -> int`

Advances prepared statement `stmt`, returning `SQLITE_ROW` (`100`), `SQLITE_DONE` (`101`), or a
SQLite error code.

### `reset(db: SqliteDb, stmt: int) -> bool`

Resets prepared statement `stmt` and clears its bound parameters for reuse.

### `finalize(db: SqliteDb, stmt: int) -> bool`

Finalizes prepared statement `stmt` and frees its handle.

### `col_count(db: SqliteDb, stmt: int) -> int`

Returns the number of result columns for the current row of `stmt`.

### `col_type(db: SqliteDb, stmt: int, col: int) -> int`

Returns the SQLite storage class (`COL_INT`..`COL_NULL`) of 0-based column `col`.

### `col_int(db: SqliteDb, stmt: int, col: int) -> int`

Returns the 64-bit integer value of 0-based column `col` on the current row of `stmt`.

### `col_text(db: SqliteDb, stmt: int, col: int) -> bytes`

Returns the UTF-8 text value of 0-based column `col` on the current row of `stmt`.

### `col_text_into(db: SqliteDb, stmt: int, col: int, dst: bytes, dst_off: int) -> int`

Copies the UTF-8 text value of 0-based column `col` directly from SQLite linear memory into
`dst[dst_off..]` with zero heap allocation, returning the number of bytes copied (`>= 0`).

### `query_json(db: SqliteDb, stmt: int) -> bytes`

Steps prepared statement `stmt` to completion and formats all result rows as a JSON array of objects
(`[{"col":val,...}]`), or empty bytes on error.

### `exec_one_text(db: SqliteDb, sql: bytes, arg1: bytes) -> bool`

Prepares `sql`, binds `?1 = arg1`, steps to completion, and finalizes.

### `exec_one_int(db: SqliteDb, sql: bytes, arg1: int) -> bool`

Prepares `sql`, binds `?1 = arg1`, steps to completion, and finalizes.

### `exec_two_text(db: SqliteDb, sql: bytes, arg1: bytes, arg2: bytes) -> bool`

Prepares `sql`, binds `?1 = arg1` and `?2 = arg2`, steps to completion, and finalizes.

### `query_scalar_int(db: SqliteDb, sql: bytes) -> int`

Executes a single-row integer query (e.g. `SELECT count(*) FROM ...`) and returns column 0, or
`-1` if no row or error.

### `query_all_json(db: SqliteDb, sql: bytes) -> bytes`

Prepares `sql`, executes `query_json`, finalizes, and returns the JSON array bytes.

### `with_tx(db: SqliteDb, body: TxFn) -> int`

Executes closure `body` inside an atomic SQLite transaction (`BEGIN` -> `body(db)` -> `COMMIT`
when `result >= 0`, or automatic `ROLLBACK` when `result < 0` or `COMMIT` fails). Returns `-1` if
`db` is closed or `BEGIN`/`COMMIT` fails, otherwise returns `body`'s result code.

### `bind_tlv(db: SqliteDb, stmt: int, params_tlv: bytes) -> bool`

Binds all typed parameters in `ext/sql/driver` / `ext/cel/sql` `params_tlv` onto 1-based `?1..?N`
slots of prepared statement `stmt`.

- Unchecked: `binds parameters into live WASI sqlite3 statement handle; covered by E2E Suite #92`

### `query_json_tlv(db: SqliteDb, sql: bytes, params_tlv: bytes) -> bytes`

Prepares `sql`, binds `ext/sql/driver` / `ext/cel/sql` `params_tlv`, executes `query_json`,
finalizes, and returns the JSON array bytes (or `""` on error).

- Unchecked: `executes parameterized query over live WASI sqlite3 handle; covered by E2E Suite #92`
