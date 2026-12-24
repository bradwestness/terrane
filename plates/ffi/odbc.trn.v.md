# ffi/odbc

Capability-gated dynamic C FFI binding to the system ODBC 3.x Driver Manager (`libodbc.so.2`
unixODBC on Linux, `libiodbc.dylib` / `libodbc.dylib` on macOS, `odbc32.dll` on Windows) built on
`ffi/cabi` with 10-argument `SQLBindParameter` support and schema-checked CEL `WHERE` parameterized
queries via `ext/cel/sql` and `ext/sql/driver` (`?` placeholders).

## Constants
- `SQL_SUCCESS = 0`
- `SQL_SUCCESS_WITH_INFO = 1`
- `SQL_NO_DATA = 100`
- `SQL_ERROR = -1`
- `SQL_HANDLE_ENV = 1`
- `SQL_HANDLE_DBC = 2`
- `SQL_HANDLE_STMT = 3`
- `SQL_C_CHAR = 1`
- `SQL_C_SBIGINT = -25`
- `SQL_C_DOUBLE = 8`
- `SQL_VARCHAR = 12`
- `SQL_BIGINT = -5`
- `SQL_PARAM_INPUT = 1`
- `SQL_NTS = -3`
- `SQL_NULL_DATA = -1`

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
- `OdbcConn`: `len(syms) == 15`

## Behavior

### `odbc_rc_ok(rc: int) -> bool`
Returns `true` iff `rc == SQL_SUCCESS` (`0`) or `rc == SQL_SUCCESS_WITH_INFO` (`1`).
- Returns `result == (rc == 0 or rc == 1)`

| rc | returns |
| --- | --- |
| 0 | true |
| 1 | true |
| -1 | false |
| 100 | false |

### `odbc_rc_no_data(rc: int) -> bool`
Returns `true` iff `rc == SQL_NO_DATA` (`100`).
- Returns `result == (rc == 100)`

| rc | returns |
| --- | --- |
| 100 | true |
| 0 | false |

### `odbc_build_select(table: bytes, cols: bytes, where_clause: bytes) -> bytes`
Builds a quoted `SELECT <cols> FROM "<table>" [WHERE <where_clause>]` query for ODBC. Returns
`""` on invalid table identifier or empty `cols`.
- Given `len(table) <= 128 and len(cols) <= 4096 and len(where_clause) <= 16384`
- Returns `len(result) >= 0`

| table | cols | where_clause | returns |
| --- | --- | --- | --- |
| "orders" | "id, total" | "id = ?" | "SELECT id, total FROM \"orders\" WHERE id = ?" |
| "orders" | "id" | "" | "SELECT id FROM \"orders\"" |
| "bad;drop" | "id" | "" | "" |

### `odbc_open_lib(lib_path: bytes, conn_str: bytes) -> OdbcConn`
Loads the ODBC Driver Manager (`libodbc.so.2`, `libodbc.so`, `libiodbc.dylib`, `odbc32.dll`),
allocates `SQL_HANDLE_ENV` (ODBC v3) and `SQL_HANDLE_DBC`, and connects via `SQLDriverConnect`
when `conn_str` is non-empty (or returns an initialized `henv` + `hdbc` handle when `conn_str` is empty).
- Given `len(lib_path) <= 4096 and len(conn_str) <= 8192`
- Unchecked: `dynamic C FFI ODBC Driver Manager boundary`

### `odbc_connect(conn_str: bytes) -> OdbcConn`
Connects to an ODBC data source using the auto-discovered system Driver Manager.
- Given `len(conn_str) <= 8192`
- Unchecked: `dynamic C FFI ODBC Driver Manager boundary`

### `odbc_has_env(c: OdbcConn) -> bool`
Returns `true` iff the ODBC Driver Manager library and `SQL_HANDLE_ENV` initialized cleanly.
- Unchecked: `inspects FFI handle fields on OdbcConn`

### `odbc_is_connected(c: OdbcConn) -> bool`
Returns `true` iff `c` holds an active connected `SQL_HANDLE_DBC`.
- Unchecked: `inspects FFI handle fields on OdbcConn`

### `odbc_stmt_alloc(c: OdbcConn) -> int`
Allocates a `SQL_HANDLE_STMT` on `c`, returning a non-zero `SQLHSTMT` or `0` on failure.
- Unchecked: `dynamic C FFI ODBC boundary`

### `odbc_stmt_free(c: OdbcConn, stmt: int) -> unit`
Frees `stmt` via `SQLFreeHandle(SQL_HANDLE_STMT, stmt)`.
- Unchecked: `dynamic C FFI ODBC boundary`

### `odbc_exec_direct(c: OdbcConn, stmt: int, sql: bytes) -> int`
Executes `sql` directly on `stmt` via `SQLExecDirect`, returning the ODBC `SQLRETURN` code.
- Given `len(sql) <= 65535`
- Unchecked: `dynamic C FFI ODBC boundary`

### `odbc_prepare(c: OdbcConn, stmt: int, sql: bytes) -> int`
Prepares `sql` on `stmt` via `SQLPrepare`.
- Given `len(sql) <= 65535`
- Unchecked: `dynamic C FFI ODBC boundary`

### `odbc_bind_i64(c: OdbcConn, stmt: int, param_idx: int, val_buf: buf) -> int`
Binds 1-based parameter `param_idx` to the 64-bit integer stored in `val_buf[0]` using the
10-argument `SQLBindParameter` C ABI call.
- Given `len(val_buf) >= 1 and param_idx >= 1`
- Unchecked: `dynamic C FFI ODBC boundary`

### `odbc_bind_text(c: OdbcConn, stmt: int, param_idx: int, text_z: bytes, len_buf: buf) -> int`
Binds 1-based parameter `param_idx` to NUL-terminated `text_z` (with length indicator in `len_buf[0]`)
using the 10-argument `SQLBindParameter` C ABI call.
- Given `len(len_buf) >= 1 and param_idx >= 1`
- Unchecked: `dynamic C FFI ODBC boundary`

### `odbc_execute(c: OdbcConn, stmt: int) -> int`
Executes a prepared `stmt` via `SQLExecute`.
- Unchecked: `dynamic C FFI ODBC boundary`

### `odbc_query_cel(c: OdbcConn, stmt: int, table: bytes, cols: bytes, cel_expr: bytes, schema_cols: bytes) -> int`
Compiles a schema-checked CEL `WHERE` predicate via `ext/cel/sql::compile_where(..., 3)` (`?`),
prepares `SELECT <cols> FROM "<table>" WHERE ...`, binds all typed parameters via `SQLBindParameter`,
and executes `stmt` via `SQLExecute`.
- Given `len(table) <= 128 and len(cols) <= 4096`
- Unchecked: `dynamic C FFI ODBC boundary`

### `odbc_fetch(c: OdbcConn, stmt: int) -> int`
Fetches the next row on `stmt` via `SQLFetch` (`SQL_SUCCESS`, `SQL_SUCCESS_WITH_INFO`, or `SQL_NO_DATA`).
- Unchecked: `dynamic C FFI ODBC boundary`

### `odbc_col_i64(c: OdbcConn, stmt: int, col_1based: int) -> int`
Reads 1-based column `col_1based` of the current row as a 64-bit integer via `SQLGetData(SQL_C_SBIGINT)`.
- Unchecked: `dynamic C FFI ODBC boundary`

### `odbc_col_text(c: OdbcConn, stmt: int, col_1based: int, max_len: int) -> bytes`
Reads 1-based column `col_1based` of the current row as UTF-8 text via `SQLGetData(SQL_C_CHAR)`.
- Given `max_len >= 1 and max_len <= 1048576`
- Unchecked: `dynamic C FFI ODBC boundary`

### `odbc_diag_message(c: OdbcConn, handle_type: int, handle: int) -> bytes`
Retrieves the primary diagnostic message (`SQLSTATE: message`) via `SQLGetDiagRec`.
- Unchecked: `dynamic C FFI ODBC boundary`

### `odbc_close(c: OdbcConn) -> unit`
Disconnects `hdbc`, frees `hdbc` and `henv`, and unloads the ODBC Driver Manager library.
- Unchecked: `dynamic C FFI ODBC boundary`
