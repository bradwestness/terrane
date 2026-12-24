# ffi/oracle

Capability-gated dynamic C FFI binding to Oracle Database via ODPI-C (`libodpic.so` on Linux,
`libodpic.dylib` on macOS, `odpic.dll` on Windows) built on `ffi/cabi` with 10-argument
`dpiConn_create`, prepared statement execution, typed positional binding (`int64`, `bytes`, `null`),
query row fetching, and schema-checked CEL `WHERE` parameterized queries via `ext/cel/sql`
(rewriting SQLite `?1`/`:1` placeholders to Oracle `:1`, `:2` positional binds).

## Constants
- `DPI_SUCCESS = 0`
- `DPI_FAILURE = -1`
- `DPI_MAJOR_VERSION = 5`
- `DPI_MINOR_VERSION = 0`
- `DPI_NATIVE_TYPE_INT64 = 3000`
- `DPI_NATIVE_TYPE_DOUBLE = 3003`
- `DPI_NATIVE_TYPE_BYTES = 3004`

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
- `OracleConn`: `len(syms) == 14`

## Behavior

### `oracle_rc_ok(rc: int) -> bool`
Returns `true` iff `rc == DPI_SUCCESS` (`0`).
- Returns `result == (rc == 0)`

| rc | returns |
| --- | --- |
| 0 | true |
| -1 | false |

### `oracle_rewrite_binds(sql: bytes) -> bytes`
Converts `?1`, `?2`, ... bind placeholders outside `'...'` string literals into Oracle `:1`, `:2`
bind placeholders.
- Returns `len(result) == len(sql)`

| sql | returns |
| --- | --- |
| "id = ?1 AND name = ?2" | "id = :1 AND name = :2" |
| "note = '?1' AND id = ?1" | "note = '?1' AND id = :1" |

### `oracle_build_select(table: bytes, cols: bytes, where_clause: bytes) -> bytes`
Builds a quoted `SELECT <cols> FROM "<table>" [WHERE <where_clause>]` query for Oracle. Returns
`""` on invalid table identifier or empty `cols`.
- Given `len(table) <= 128 and len(cols) <= 4096 and len(where_clause) <= 16384`
- Returns `len(result) >= 0`

| table | cols | where_clause | returns |
| --- | --- | --- | --- |
| "EMP" | "ID, ENAME" | "ID = :1" | "SELECT ID, ENAME FROM \"EMP\" WHERE ID = :1" |
| "EMP" | "ID" | "" | "SELECT ID FROM \"EMP\"" |
| "bad;drop" | "ID" | "" | "" |

### `oracle_open_lib(lib_path: bytes, user: bytes, password: bytes, connect_str: bytes) -> OracleConn`
Loads `libodpic` (probing `libodpic.so`, `libodpic.dylib`, `odpic.dll` when `lib_path` is empty),
creates an ODPI-C context via `dpiContext_createWithParams(5, 0, ...)`, and opens a connection via
10-argument `dpiConn_create`.
- Given `len(lib_path) <= 4096 and len(user) <= 1024 and len(password) <= 1024 and len(connect_str) <= 4096`
- Unchecked: `dynamic C FFI Oracle ODPI-C boundary`

### `oracle_connect(user: bytes, password: bytes, connect_str: bytes) -> OracleConn`
Connects to Oracle Database using auto-discovered `libodpic`.
- Given `len(user) <= 1024 and len(password) <= 1024 and len(connect_str) <= 4096`
- Unchecked: `dynamic C FFI Oracle ODPI-C boundary`

### `oracle_is_open(o: OracleConn) -> bool`
Returns `true` iff `o` holds a valid ODPI-C context and open `dpiConn*`.
- Unchecked: `inspects FFI handle fields on OracleConn`

### `oracle_ping(o: OracleConn) -> int`
Pings the Oracle server via `dpiConn_ping`, returning `DPI_SUCCESS` (`0`) on success.
- Unchecked: `dynamic C FFI Oracle ODPI-C boundary`

### `oracle_prepare(o: OracleConn, sql: bytes) -> int`
Prepares `sql` via `dpiConn_prepareStmt`, returning a non-zero `dpiStmt*` handle or `0` on failure.
- Given `len(sql) <= 65535`
- Unchecked: `dynamic C FFI Oracle ODPI-C boundary`

### `oracle_bind_i64(o: OracleConn, stmt: int, pos_1based: int, v: int) -> int`
Binds 64-bit integer `v` at 1-based position `pos_1based` via `dpiStmt_bindValueByPos`.
- Unchecked: `dynamic C FFI Oracle ODPI-C boundary`

### `oracle_bind_text(o: OracleConn, stmt: int, pos_1based: int, text: bytes) -> int`
Binds UTF-8 `text` at 1-based position `pos_1based` via `dpiStmt_bindValueByPos`.
- Unchecked: `dynamic C FFI Oracle ODPI-C boundary`

### `oracle_execute(o: OracleConn, stmt: int) -> int`
Executes `stmt` via `dpiStmt_execute`, returning the query column count (`>= 0`) on success or `-1`
on failure.
- Unchecked: `dynamic C FFI Oracle ODPI-C boundary`

### `oracle_query_cel(o: OracleConn, table: bytes, cols: bytes, cel_expr: bytes, schema_cols: bytes) -> int`
Compiles a schema-checked CEL `WHERE` predicate via `ext/cel/sql`, rewrites binds to Oracle `:1`,
prepares, binds all typed parameters, and executes `stmt`, returning `dpiStmt*` (`!= 0`) or `0` on error.
- Given `len(table) <= 128 and len(cols) <= 4096`
- Unchecked: `dynamic C FFI Oracle ODPI-C boundary`

### `oracle_fetch(o: OracleConn, stmt: int) -> bool`
Fetches the next row from `stmt` via `dpiStmt_fetch`, returning `true` iff a row was found.
- Unchecked: `dynamic C FFI Oracle ODPI-C boundary`

### `oracle_col_i64(o: OracleConn, stmt: int, pos_1based: int) -> int`
Reads 1-based column `pos_1based` of the current row as `i64` via `dpiStmt_getQueryValue`.
- Unchecked: `dynamic C FFI Oracle ODPI-C boundary`

### `oracle_col_text(o: OracleConn, stmt: int, pos_1based: int) -> bytes`
Reads 1-based column `pos_1based` of the current row as UTF-8 bytes via `dpiStmt_getQueryValue`.
- Unchecked: `dynamic C FFI Oracle ODPI-C boundary`

### `oracle_stmt_release(o: OracleConn, stmt: int) -> unit`
Releases `stmt` via `dpiStmt_release`.
- Unchecked: `dynamic C FFI Oracle ODPI-C boundary`

### `oracle_commit(o: OracleConn) -> int`
Commits the active transaction via `dpiConn_commit`.
- Unchecked: `dynamic C FFI Oracle ODPI-C boundary`

### `oracle_close(o: OracleConn) -> unit`
Closes & releases `dpiConn*`, destroys `dpiContext*`, and unloads `libodpic`.
- Unchecked: `dynamic C FFI Oracle ODPI-C boundary`
