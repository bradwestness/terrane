# ffi/sqlite

Capability-gated dynamic C FFI binding to the system `libsqlite3` shared library (`libsqlite3.so.0`
on Linux, `libsqlite3.dylib` on macOS, `sqlite3.dll` on Windows) built on `ffi/cabi`, with
schema-checked CEL `WHERE` parameterized query execution via `ext/cel/sql` and `ext/sql/driver`.

Requires zero build-time C compiler or static linking; callers must explicitly opt into `ffi`.

## Constants
- `SYS_SQLITE_OK = 0`
- `SYS_SQLITE_ROW = 100`
- `SYS_SQLITE_DONE = 101`

## Permissions
- Only: `alloc, ffi`

## Dependencies
- `ffi/cabi` (allow: `alloc, ffi`)
- `std/alloc` (allow: `alloc`)
- `ext/sql` (allow: `alloc`)
- `ext/cel` (allow: `alloc`)

## Limits
- Wasm size: <= 96 KB
- Memory: <= 4 MB
- Fuel: <= 5,000,000
- Overflow: checked

## Invariants
- `SysSqliteDb`: `len(syms) == 16`

## Behavior

### `sys_sqlite_rc_ok(rc: int) -> bool`

Returns `true` iff `rc == SYS_SQLITE_OK` (`0`).

- Returns `result == (rc == 0)`

| rc | returns |
| --- | --- |
| 0 | true |
| 1 | false |
| 100 | false |

### `sys_sqlite_rc_row(rc: int) -> bool`

Returns `true` iff `rc == SYS_SQLITE_ROW` (`100`).

- Returns `result == (rc == 100)`

| rc | returns |
| --- | --- |
| 100 | true |
| 101 | false |
| 0 | false |

### `sys_sqlite_rc_done(rc: int) -> bool`

Returns `true` iff `rc == SYS_SQLITE_DONE` (`101`).

- Returns `result == (rc == 101)`

| rc | returns |
| --- | --- |
| 101 | true |
| 100 | false |
| 0 | false |

### `sys_sqlite_build_select(table: bytes, cols: bytes, where_clause: bytes) -> bytes`

Builds a quoted `SELECT <cols> FROM "<table>" [WHERE <where_clause>]` SQL statement for SQLite.
Returns `""` if `table` is not a valid SQL identifier or `cols` is empty.

- Given `len(table) <= 128 and len(cols) <= 4096 and len(where_clause) <= 16384`
- Returns `len(result) >= 0`

| table | cols | where_clause | returns |
| --- | --- | --- | --- |
| "users" | "id, name" | "id = ?1" | "SELECT id, name FROM \"users\" WHERE id = ?1" |
| "users" | "id" | "" | "SELECT id FROM \"users\"" |
| "bad;drop" | "id" | "" | "" |

### `sys_sqlite_open_lib(lib_path: bytes, db_path: bytes) -> SysSqliteDb`

Dynamically loads `libsqlite3` (if `lib_path` is empty, probes `libsqlite3.so.0`,
`/lib64/libsqlite3.so.0`, `libsqlite3.dylib`, and `sqlite3.dll`), resolves the core SQLite C API
symbols, and opens `db_path` (e.g. `":memory:"` or a file path).

- Given `len(lib_path) <= 4096 and len(db_path) <= 4096`
- Unchecked: `dynamic C FFI libsqlite3 boundary`

### `sys_sqlite_open(db_path: bytes) -> SysSqliteDb`

Opens `db_path` using the auto-discovered system `libsqlite3` shared library.

- Given `len(db_path) <= 4096`
- Unchecked: `dynamic C FFI libsqlite3 boundary`

### `sys_sqlite_is_open(conn: SysSqliteDb) -> bool`

Returns `true` iff `conn` holds both a valid library handle and an open `sqlite3*` database handle.

- Unchecked: `inspects FFI handle fields on SysSqliteDb`

### `sys_sqlite_version(conn: SysSqliteDb) -> bytes`

Returns the runtime `sqlite3_libversion()` string from the loaded `libsqlite3` shared library.

- Unchecked: `dynamic C FFI libsqlite3 boundary`

### `sys_sqlite_exec(conn: SysSqliteDb, sql: bytes) -> int`

Executes one or more SQL statements via `sqlite3_exec`, returning `SYS_SQLITE_OK` (`0`) on success.

- Given `len(sql) <= 65535`
- Unchecked: `dynamic C FFI libsqlite3 boundary`

### `sys_sqlite_prepare(conn: SysSqliteDb, sql: bytes) -> int`

Prepares a SQL statement via `sqlite3_prepare_v2`, returning a non-zero `sqlite3_stmt*` handle or
`0` on error.

- Given `len(sql) <= 65535`
- Unchecked: `dynamic C FFI libsqlite3 boundary`

### `sys_sqlite_bind_null(conn: SysSqliteDb, stmt: int, idx: int) -> int`

Binds SQL `NULL` to 1-based parameter `idx` on prepared statement `stmt`.

- Unchecked: `dynamic C FFI libsqlite3 boundary`

### `sys_sqlite_bind_i64(conn: SysSqliteDb, stmt: int, idx: int, v: int) -> int`

Binds 64-bit integer `v` to 1-based parameter `idx` on prepared statement `stmt`.

- Unchecked: `dynamic C FFI libsqlite3 boundary`

### `sys_sqlite_bind_text(conn: SysSqliteDb, stmt: int, idx: int, text: bytes) -> int`

Binds UTF-8 `text` (using `SQLITE_TRANSIENT` so SQLite owns a copy) to 1-based parameter `idx`.

- Given `len(text) <= 65535`
- Unchecked: `dynamic C FFI libsqlite3 boundary`

### `sys_sqlite_bind_params(conn: SysSqliteDb, stmt: int, plist: bytes) -> int`

Binds every typed parameter in an `ext/sql/driver` parameter TLV `plist` onto `stmt` (1-based).
Returns `SYS_SQLITE_OK` (`0`) if all parameters bound cleanly, or the first non-zero SQLite error.

- Unchecked: `dynamic C FFI libsqlite3 boundary`

### `sys_sqlite_prepare_cel(conn: SysSqliteDb, table: bytes, cols: bytes, cel_expr: bytes, schema_cols: bytes) -> int`

Compiles a schema-checked CEL `WHERE` predicate (`cel_expr`) via `ext/cel/sql::compile_where`,
prepares `SELECT <cols> FROM "<table>" WHERE <compiled_sql>`, and binds every typed parameter onto
the returned `sqlite3_stmt*` handle (or returns `0` on compilation/prepare/bind failure).

- Given `len(table) <= 128 and len(cols) <= 4096`
- Unchecked: `dynamic C FFI libsqlite3 boundary`

### `sys_sqlite_step(conn: SysSqliteDb, stmt: int) -> int`

Advances prepared statement `stmt` by one row via `sqlite3_step` (`SYS_SQLITE_ROW` = `100`,
`SYS_SQLITE_DONE` = `101`).

- Unchecked: `dynamic C FFI libsqlite3 boundary`

### `sys_sqlite_col_i64(conn: SysSqliteDb, stmt: int, col: int) -> int`

Reads 0-based column `col` of the current row as a 64-bit integer via `sqlite3_column_int64`.

- Unchecked: `dynamic C FFI libsqlite3 boundary`

### `sys_sqlite_col_text(conn: SysSqliteDb, stmt: int, col: int) -> bytes`

Reads 0-based column `col` of the current row as UTF-8 bytes via `sqlite3_column_text` +
`sqlite3_column_bytes`.

- Unchecked: `dynamic C FFI libsqlite3 boundary`

### `sys_sqlite_col_f64(conn: SysSqliteDb, stmt: int, col: int) -> f64`

Reads 0-based column `col` of the current row as an IEEE-754 `f64` via `sqlite3_column_double`.

- Unchecked: `dynamic C FFI libsqlite3 boundary`

### `sys_sqlite_finalize(conn: SysSqliteDb, stmt: int) -> int`

Finalizes and frees prepared statement `stmt` via `sqlite3_finalize`.

- Unchecked: `dynamic C FFI libsqlite3 boundary`

### `sys_sqlite_changes(conn: SysSqliteDb) -> int`

Returns the number of rows modified by the most recent DML statement via `sqlite3_changes`.

- Unchecked: `dynamic C FFI libsqlite3 boundary`

### `sys_sqlite_errmsg(conn: SysSqliteDb) -> bytes`

Returns the most recent SQLite error message string via `sqlite3_errmsg`.

- Unchecked: `dynamic C FFI libsqlite3 boundary`

### `sys_sqlite_close(conn: SysSqliteDb) -> int`

Closes the `sqlite3*` database handle via `sqlite3_close` and unloads the `libsqlite3` shared library.

- Unchecked: `dynamic C FFI libsqlite3 boundary`
