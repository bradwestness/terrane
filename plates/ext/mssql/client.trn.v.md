# ext/mssql/client

Pure-Terrane, Z3-verified Microsoft SQL Server & Azure SQL client over dual-stack TCP
(`std/net/tcp`) and pure-Terrane TLS 1.3 (`ext/tls`). Supports **MS-TDS 8.0 Strict Encryption**
(TLS 1.3 before `PRELOGIN`/`LOGIN7`), **MS-TDS 7.4**, SQL Auth (`LOGIN7`) & Microsoft Entra ID
OAuth (`FEDAUTH`), `SQL_BATCH` queries, parameterized `sp_executesql` RPCs consuming
`ext/sql/driver` & `ext/cel/sql` TLV parameters, transaction descriptor (`ENVCHANGE`) tracking,
and closure-ergonomic atomic transactions (`mssql_with_tx`).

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
- Native SQL Server & Azure SQL TDS 8.0 driver. For Azure SQL use `mssql_config_tls8` + `mssql_config_with_fedauth` with `ext/auth/entra`; prefer parameterized `mssql_query_params` / `mssql_exec_params` (`sp_executesql`) and `mssql_with_tx`.

## Behavior

### `mssql_config_default(host: bytes, port: int, database: bytes, username: bytes, password: bytes) -> MssqlConfig`
Creates a cleartext TDS 7.4 `MssqlConfig` targeting `(host, port)` with `timeout_ms = 5000`.
- Returns `result.port == port and not result.use_tls`

### `mssql_config_tls8(host: bytes, port: int, database: bytes, username: bytes, password: bytes, tls_cfg: ext/tls/conn::TlsConfig) -> MssqlConfig`
Creates an **MS-TDS 8.0 Strict Encryption** `MssqlConfig` performing TLS 1.3 handshake before
any TDS `PRELOGIN` or `LOGIN7` traffic.
- Returns `result.port == port and result.use_tls`

### `mssql_config_with_fedauth(cfg: MssqlConfig, bearer_token: bytes) -> MssqlConfig`
Returns a copy of `cfg` configured for Microsoft Entra ID / Azure AD OAuth (`FEDAUTH`
SecurityToken Feature Extension `0x02`).
- Returns `len(result.fedauth_token) == len(bearer_token)`

### `mssql_connect(cfg: MssqlConfig) -> MssqlConn`
Connects over TLS 1.3 (TDS 8.0) or TCP (TDS 7.4), executes `PRELOGIN` and `LOGIN7` (SQL Auth
or Entra ID `FEDAUTH`), and verifies `LOGINACK` without `ERROR` tokens. Fails closed on invalid
ports, handshake failures, or SQL login rejections.
- When `cfg.port < 1 or cfg.port > 65535`, returns `not result.ok`

### `mssql_is_open(conn: MssqlConn) -> bool`
Returns `true` iff `conn` is open and healthy.
- Returns `result == conn.ok`

### `mssql_last_error(conn: MssqlConn) -> bytes`
Returns the last transport or SQL Server error message recorded on `conn`.
- Unchecked: `trivial field accessor on MssqlConn; covered by E2E Suite #90`

### `mssql_server_name(conn: MssqlConn) -> bytes`
Returns the server name reported in `LOGINACK`.
- Unchecked: `trivial field accessor on MssqlConn; covered by E2E Suite #90`

### `mssql_close(conn: MssqlConn) -> unit`
Closes `conn` (sending TLS `close_notify` when encrypted) and marks it closed.
- Unchecked: `performs live TCP/TLS socket teardown; covered by E2E Suite #90`

### `mssql_query(conn: MssqlConn, sql: bytes) -> MssqlResult`
Executes `sql` as an MS-TDS `SQL_BATCH` (`0x01`) with `ALL_HEADERS` transaction descriptor,
updating `conn.txn_desc` on `ENVCHANGE` begin/commit/rollback tokens.
- When `not conn.ok`, returns `not result.ok`

### `mssql_exec(conn: MssqlConn, sql: bytes) -> int`
Executes `sql` as an MS-TDS `SQL_BATCH` and returns `rows_affected` (`>= 0`) or `-1` on error.
- When `not conn.ok`, returns `result == -1`
- Unchecked: `performs live SQL Server batch RPC over net effect; covered by E2E Suite #90`

### `mssql_query_params(conn: MssqlConn, sql: bytes, params_tlv: bytes) -> MssqlResult`
Executes parameterized `sql` (`@p1`, `@p2`, ...) via MS-TDS `sp_executesql` RPC (`0x03`,
`ProcID = 0x000A`) using `ext/sql/driver` `params_tlv`.
- When `not conn.ok`, returns `not result.ok`

### `mssql_exec_params(conn: MssqlConn, sql: bytes, params_tlv: bytes) -> int`
Executes parameterized `sql` via `sp_executesql` RPC and returns `rows_affected` or `-1` on error.
- When `not conn.ok`, returns `result == -1`
- Unchecked: `performs live sp_executesql RPC over net effect; covered by E2E Suite #90`

### `mssql_begin(conn: MssqlConn) -> bool`
Begins an explicit SQL Server transaction (`BEGIN TRANSACTION`) and captures the new 8-byte
transaction descriptor from `ENVCHANGE`.
- When `not conn.ok`, returns `not result`
- Unchecked: `performs live BEGIN TRANSACTION RPC over net effect; covered by E2E Suite #90`

### `mssql_commit(conn: MssqlConn) -> bool`
Commits the active transaction (`COMMIT TRANSACTION`).
- When `not conn.ok`, returns `not result`
- Unchecked: `performs live COMMIT TRANSACTION RPC over net effect; covered by E2E Suite #90`

### `mssql_rollback(conn: MssqlConn) -> bool`
Rolls back the active transaction (`ROLLBACK TRANSACTION`).
- When `not conn.ok`, returns `not result`
- Unchecked: `performs live ROLLBACK TRANSACTION RPC over net effect; covered by E2E Suite #90`

### `mssql_with_tx(conn: MssqlConn, body: MssqlTxFn) -> int`
Runs closure `body(conn)` inside an atomic SQL Server transaction (`BEGIN TRANSACTION` ->
`body(conn)` -> `COMMIT TRANSACTION` when `result >= 0`, or automatic `ROLLBACK TRANSACTION`
when `result < 0` or commit fails).
- When `not conn.ok`, returns `result == -1`
- Unchecked: `runs closure transaction over live net connection; covered by E2E Suite #90`

### `mssql_col_count(res: MssqlResult) -> int`
Returns the number of columns in `res` (`0..=128`).
- Returns `0 <= result <= 128`
- Unchecked: `delegates to Z3-verified tsr1_col_count on MssqlResult.tsr1`

### `mssql_row_count(res: MssqlResult) -> int`
Returns the number of rows in `res` (`0..=4096`).
- Returns `0 <= result <= 4096`
- Unchecked: `delegates to Z3-verified tsr1_row_count on MssqlResult.tsr1`

### `mssql_col_name(res: MssqlResult, col_idx: int) -> bytes`
Returns the UTF-8 name of column `col_idx` in `res`.
- Unchecked: `delegates to Z3-verified tsr1_col_name on MssqlResult.tsr1`

### `mssql_cell_is_null(res: MssqlResult, row_idx: int, col_idx: int) -> bool`
Returns `true` iff cell `(row_idx, col_idx)` is SQL `NULL` or out of bounds.
- Unchecked: `delegates to Z3-verified tsr1_cell_is_null on MssqlResult.tsr1`

### `mssql_cell_text(res: MssqlResult, row_idx: int, col_idx: int) -> bytes`
Returns the UTF-8 text of cell `(row_idx, col_idx)`, or `""` if `NULL` or out of bounds.
- Unchecked: `delegates to Z3-verified tsr1_cell_text on MssqlResult.tsr1`

### `mssql_cell_i64(res: MssqlResult, row_idx: int, col_idx: int) -> int`
Returns the signed 64-bit integer value of cell `(row_idx, col_idx)`, or `0` if `NULL`/invalid.
- Unchecked: `delegates to Z3-verified tsr1_cell_i64 on MssqlResult.tsr1`
