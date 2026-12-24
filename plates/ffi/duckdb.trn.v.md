# ffi/duckdb

Capability-gated dynamic C FFI binding to DuckDB (`libduckdb.so` / `libduckdb.dylib` / `duckdb.dll`)
built on `ffi/cabi`, with prepared statements and schema-checked CEL `WHERE` parameterized query
execution via `ext/cel/sql` and `ext/sql/driver` (`$1`/`$2` DuckDB placeholders).

## Constants
- `DUCKDB_SUCCESS = 0`
- `DUCKDB_ERROR = 1`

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
- Max fn params: <= 10
- Overflow: checked

## Invariants
- `DuckDb`: `len(syms) == 18`
- `DuckResult`: `len(raw) == 8`

## Behavior

### `duckdb_rc_ok(rc: int) -> bool`
Returns `true` iff `rc == DUCKDB_SUCCESS` (`0`).
- Returns `result == (rc == 0)`

| rc | returns |
| --- | --- |
| 0 | true |
| 1 | false |

### `duckdb_build_select(table: bytes, cols: bytes, where_clause: bytes) -> bytes`
Builds a quoted `SELECT <cols> FROM "<table>" [WHERE <where_clause>]` query for DuckDB. Returns
`""` on invalid table identifier or empty `cols`.
- Given `len(table) <= 128 and len(cols) <= 4096 and len(where_clause) <= 16384`
- Returns `len(result) >= 0`

| table | cols | where_clause | returns |
| --- | --- | --- | --- |
| "events" | "id, val" | "id >= $1" | "SELECT id, val FROM \"events\" WHERE id >= $1" |
| "events" | "count(*)" | "" | "SELECT count(*) FROM \"events\"" |
| "bad;drop" | "id" | "" | "" |

### `duckdb_open_lib(lib_path: bytes, db_path: bytes) -> DuckDb`
Dynamically loads `libduckdb` (probing `libduckdb.so`, `libduckdb.dylib`, `duckdb.dll` when
`lib_path` is empty), opens `db_path` (empty or `":memory:"` for in-memory), and opens a connection.
- Given `len(lib_path) <= 4096 and len(db_path) <= 4096`
- Unchecked: `dynamic C FFI libduckdb boundary`

### `duckdb_open(db_path: bytes) -> DuckDb`
Opens `db_path` using auto-discovered `libduckdb`.
- Given `len(db_path) <= 4096`
- Unchecked: `dynamic C FFI libduckdb boundary`

### `duckdb_is_open(d: DuckDb) -> bool`
Returns `true` iff `d` holds a loaded library, database handle, and connection handle.
- Unchecked: `inspects FFI handle fields on DuckDb`

### `duckdb_version(d: DuckDb) -> bytes`
Returns `duckdb_library_version()` as UTF-8 bytes.
- Unchecked: `dynamic C FFI libduckdb boundary`

### `duckdb_query(d: DuckDb, sql: bytes) -> DuckResult`
Executes `sql` via `duckdb_query`, returning a `DuckResult` (caller destroys with `duckdb_destroy_result`).
- Given `len(sql) <= 65535`
- Unchecked: `dynamic C FFI libduckdb boundary`

### `duckdb_exec(d: DuckDb, sql: bytes) -> int`
Executes `sql`, immediately destroys the result struct, and returns `DUCKDB_SUCCESS` (`0`) or `DUCKDB_ERROR` (`1`).
- Given `len(sql) <= 65535`
- Unchecked: `dynamic C FFI libduckdb boundary`

### `duckdb_query_cel(d: DuckDb, table: bytes, cols: bytes, cel_expr: bytes, schema_cols: bytes) -> DuckResult`
Compiles a schema-checked CEL `WHERE` predicate via `ext/cel/sql::compile_where(..., 2)` (`$1`/`$2`),
prepares the SQL via `duckdb_prepare`, binds all typed parameters (`null`/`i64`/`varchar`), executes
via `duckdb_execute_prepared`, and destroys the prepared statement.
- Given `len(table) <= 128 and len(cols) <= 4096`
- Unchecked: `dynamic C FFI libduckdb boundary`

### `duckdb_row_count(d: DuckDb, res: DuckResult) -> int`
Returns the number of rows in `res` via `duckdb_row_count`.
- Unchecked: `dynamic C FFI libduckdb boundary`

### `duckdb_col_count(d: DuckDb, res: DuckResult) -> int`
Returns the number of columns in `res` via `duckdb_column_count`.
- Unchecked: `dynamic C FFI libduckdb boundary`

### `duckdb_val_i64(d: DuckDb, res: DuckResult, col: int, row: int) -> int`
Reads `(col, row)` as a 64-bit integer via `duckdb_value_int64`.
- Unchecked: `dynamic C FFI libduckdb boundary`

### `duckdb_val_text(d: DuckDb, res: DuckResult, col: int, row: int) -> bytes`
Reads `(col, row)` as UTF-8 text via `duckdb_value_varchar` and frees the C string via `duckdb_free`.
- Unchecked: `dynamic C FFI libduckdb boundary`

### `duckdb_val_f64(d: DuckDb, res: DuckResult, col: int, row: int) -> f64`
Reads `(col, row)` as IEEE-754 `f64` via `duckdb_value_double`.
- Unchecked: `dynamic C FFI libduckdb boundary`

### `duckdb_result_error(d: DuckDb, res: DuckResult) -> bytes`
Returns the error message string from a failed `DuckResult` via `duckdb_result_error`.
- Unchecked: `dynamic C FFI libduckdb boundary`

### `duckdb_destroy_result(d: DuckDb, res: DuckResult) -> unit`
Frees native memory owned by `res` via `duckdb_destroy_result`.
- Unchecked: `dynamic C FFI libduckdb boundary`

### `duckdb_close(d: DuckDb) -> unit`
Disconnects the connection, closes the database, and unloads `libduckdb`.
- Unchecked: `dynamic C FFI libduckdb boundary`
