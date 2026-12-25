# ext/mysql/client

Pure-Terrane, Z3-verified MySQL / MariaDB / TiDB client over dual-stack TCP (`std/net/tcp`)
and pure-Terrane TLS 1.3 STARTTLS (`ext/tls`). Supports `caching_sha2_password` (fast auth and
TLS-only full auth), `mysql_native_password`, `AuthSwitchRequest`, `COM_PING`, `COM_QUERY` text
queries, binary prepared statements (`COM_STMT_PREPARE` / `COM_STMT_EXECUTE` / `COM_STMT_CLOSE`)
directly consuming `ext/sql/driver` & `ext/cel/sql` (`DIALECT_MYSQL`) TLV parameters, and
closure-ergonomic atomic transactions (`mysql_with_tx`).

## Permissions
- Only: `alloc, clock, fs, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/net` (allow: `alloc, fs, net`)
- `ext/tls` (allow: `alloc, clock, fs, net, rng`)
- `ext/sql` (allow: `alloc`)

## Limits
- Wasm size: <= 256 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Overflow: checked
- Max fn branches: <= 35
- Max file lines: <= 500

## Guidance
- Native MySQL 8 / MariaDB client (TLS 1.3 + `caching_sha2_password`). Prefer `mysql_query_params` / `mysql_exec_params` (binary prepared statements with `ext/sql/driver` TLV params) and `mysql_with_tx` over raw string interpolation.

## Behavior

### `mysql_config_default(host: bytes, port: int, database: bytes, username: bytes, password: bytes) -> MysqlConfig`
Creates a cleartext TCP `MysqlConfig` targeting `(host, port)` with `timeout_ms = 5000`.
- Returns `result.port == port and not result.use_tls`

### `mysql_config_tls(host: bytes, port: int, database: bytes, username: bytes, password: bytes, tls_cfg: ext/tls/conn::TlsConfig) -> MysqlConfig`
Creates a STARTTLS (`SSLRequest` -> TLS 1.3) `MysqlConfig` targeting `(host, port)` using `tls_cfg`.
- Returns `result.port == port and result.use_tls`

### `mysql_connect(cfg: MysqlConfig) -> MysqlConn`
Connects over TCP, parses `Initial Handshake v10`, upgrades via `SSLRequest` + TLS 1.3 when
`cfg.use_tls == true`, and completes `caching_sha2_password` / `mysql_native_password` /
`AuthSwitchRequest` authentication. Fails closed on invalid ports, missing server SSL when TLS
is requested, cleartext full-auth requests on non-TLS connections, or `ERR_Packet` rejections.
- When `cfg.port < 1 or cfg.port > 65535`, returns `not result.ok`

### `mysql_is_open(conn: MysqlConn) -> bool`
Returns `true` iff `conn` is open and healthy.
- Returns `result == conn.ok`

### `mysql_server_version(conn: MysqlConn) -> bytes`
Returns the server version string advertised in `Initial Handshake v10`.
- Unchecked: `trivial field accessor on MysqlConn; covered by E2E Suite #91`

### `mysql_last_error(conn: MysqlConn) -> bytes`
Returns the last transport or MySQL error message recorded on `conn`.
- Unchecked: `trivial field accessor on MysqlConn; covered by E2E Suite #91`

### `mysql_ping(conn: MysqlConn) -> bool`
Sends `COM_PING` (`0x0E`) and returns `true` iff the server responds with `OK_Packet`.
- When `not conn.ok`, returns `not result`
- Unchecked: `performs live COM_PING RPC over net effect; covered by E2E Suite #91`

### `mysql_close(conn: MysqlConn) -> unit`
Sends `COM_QUIT` (`0x01`), closes the TCP or TLS 1.3 connection, and marks `conn` closed.
- Unchecked: `performs live TCP/TLS socket teardown; covered by E2E Suite #91`

### `mysql_query(conn: MysqlConn, sql: bytes) -> MysqlResult`
Executes `sql` via `COM_QUERY` (`0x03`) text protocol and returns `OK`/row results as `MSR1`.
- When `not conn.ok`, returns `not result.ok`

### `mysql_exec(conn: MysqlConn, sql: bytes) -> int`
Executes `sql` via `COM_QUERY` and returns `affected_rows` (`>= 0`) or `-1` on error.
- When `not conn.ok`, returns `result == -1`
- Unchecked: `performs live COM_QUERY RPC over net effect; covered by E2E Suite #91`

### `mysql_query_params(conn: MysqlConn, sql: bytes, params_tlv: bytes) -> MysqlResult`
Prepares `sql` (`?` placeholders) via `COM_STMT_PREPARE`, executes it via binary
`COM_STMT_EXECUTE` using `ext/sql/driver` `params_tlv`, decodes binary resultset rows into
`MSR1`, and closes the statement via `COM_STMT_CLOSE`.
- When `not conn.ok`, returns `not result.ok`

### `mysql_exec_params(conn: MysqlConn, sql: bytes, params_tlv: bytes) -> int`
Executes a binary prepared statement and returns `affected_rows` or `-1` on error.
- When `not conn.ok`, returns `result == -1`
- Unchecked: `performs live COM_STMT_EXECUTE RPC over net effect; covered by E2E Suite #91`

### `mysql_begin(conn: MysqlConn) -> bool`
Starts an explicit transaction (`START TRANSACTION`).
- When `not conn.ok`, returns `not result`
- Unchecked: `performs live START TRANSACTION RPC over net effect; covered by E2E Suite #91`

### `mysql_commit(conn: MysqlConn) -> bool`
Commits the active transaction (`COMMIT`).
- When `not conn.ok`, returns `not result`
- Unchecked: `performs live COMMIT RPC over net effect; covered by E2E Suite #91`

### `mysql_rollback(conn: MysqlConn) -> bool`
Rolls back the active transaction (`ROLLBACK`).
- When `not conn.ok`, returns `not result`
- Unchecked: `performs live ROLLBACK RPC over net effect; covered by E2E Suite #91`

### `mysql_with_tx(conn: MysqlConn, body: MysqlTxFn) -> int`
Runs closure `body(conn)` inside an atomic MySQL transaction (`START TRANSACTION` ->
`body(conn)` -> `COMMIT` when `result >= 0`, or automatic `ROLLBACK` when `result < 0` or
commit fails).
- When `not conn.ok`, returns `result == -1`
- Unchecked: `runs closure transaction over live net connection; covered by E2E Suite #91`

### `mysql_col_count(res: MysqlResult) -> int`
Returns the number of columns in `res` (`0..=128`).
- Returns `0 <= result <= 128`
- Unchecked: `delegates to Z3-verified msr1_col_count on MysqlResult.msr1`

### `mysql_row_count(res: MysqlResult) -> int`
Returns the number of rows in `res` (`0..=4096`).
- Returns `0 <= result <= 4096`
- Unchecked: `delegates to Z3-verified msr1_row_count on MysqlResult.msr1`

### `mysql_col_name(res: MysqlResult, col_idx: int) -> bytes`
Returns the UTF-8 name of column `col_idx` in `res`.
- Unchecked: `delegates to Z3-verified msr1_col_name on MysqlResult.msr1`

### `mysql_cell_is_null(res: MysqlResult, row_idx: int, col_idx: int) -> bool`
Returns `true` iff cell `(row_idx, col_idx)` is SQL `NULL` or out of bounds.
- Unchecked: `delegates to Z3-verified msr1_cell_is_null on MysqlResult.msr1`

### `mysql_cell_text(res: MysqlResult, row_idx: int, col_idx: int) -> bytes`
Returns the UTF-8 text of cell `(row_idx, col_idx)`, or `""` if `NULL` or out of bounds.
- Unchecked: `delegates to Z3-verified msr1_cell_text on MysqlResult.msr1`

### `mysql_cell_i64(res: MysqlResult, row_idx: int, col_idx: int) -> int`
Returns the signed 64-bit integer value of cell `(row_idx, col_idx)`, or `0` if `NULL`/invalid.
- Unchecked: `delegates to Z3-verified msr1_cell_i64 on MysqlResult.msr1`
