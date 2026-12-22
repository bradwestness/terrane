# ext/postgres/client

Native **PostgreSQL v3.0** client over dual-stack TCP and pure-Terrane TLS 1.3 (`SSLRequest`
STARTTLS upgrade via `ext/tls`), supporting `AuthenticationOk`, cleartext password, and
RFC 7677 `SCRAM-SHA-256` SASL auth, Simple Queries, parameterized Extended Queries
(`Parse`/`Bind`/`Describe`/`Execute`/`Sync`), typed result accessors + JSON serialization, and
closure-driven atomic transactions (`pg_with_tx`).

## Permissions
- Only: `alloc, clock, fs, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/crypto` (allow: `alloc, rng`)
- `std/net` (allow: `alloc, fs, net`)
- `ext/tls` (allow: `alloc, clock, fs, net, rng`)

## Constants
- `SSL_DISABLE = 0`
- `SSL_PREFER = 1`
- `SSL_REQUIRE = 2`

## Limits
- Wasm size: <= 256 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Behavior

### `pg_config_default(host: bytes, port: int, user: bytes, password: bytes, database: bytes) -> PgConfig`

Creates a `PgConfig` targeting `(host, port)` with `SSL_PREFER`, OS root CA TLS config, and
`timeout_ms = 5000`.

### `pg_config_with_ssl(cfg: PgConfig, ssl_mode: int, tls_cfg: ext/tls/conn::TlsConfig) -> PgConfig`

Returns a copy of `cfg` using `ssl_mode` (`SSL_DISABLE`, `SSL_PREFER`, or `SSL_REQUIRE`) and
custom `tls_cfg`.

### `pg_connect(cfg: PgConfig) -> PgConn`

Connects over TCP, performs PostgreSQL `SSLRequest` negotiation + TLS 1.3 STARTTLS handshake when
enabled, sends `StartupMessage`, completes `AuthenticationOk` / cleartext / `SCRAM-SHA-256` auth,
and drains startup messages through `ReadyForQuery`.

### `pg_is_open(conn: PgConn) -> bool`

Returns `true` iff `conn` is connected and healthy.

### `pg_tx_status(conn: PgConn) -> int`

Returns the last `ReadyForQuery` transaction indicator byte (`'I'`=73 idle, `'T'`=84 in tx, `'E'`=69 failed tx).

### `pg_close(conn: PgConn) -> unit`

Sends `'X'` `Terminate` and closes the underlying TCP/TLS transport.

### `pg_exec(conn: PgConn, sql: bytes) -> PgResult`

Executes a Simple Query (`'Q'`) and collects rows, column descriptions, and affected row count
through `ReadyForQuery`.

### `pg_query_params(conn: PgConn, sql: bytes, params: ext/postgres/wire::PgParams) -> PgResult`

Executes a parameterized Extended Query (`Parse` + `Bind` + `Describe` + `Execute` + `Sync`
pipelined in one write) with positional `$1..$N` parameters and collects all rows through
`ReadyForQuery`.

### `pg_result_col_name(res: PgResult, col_idx: int) -> bytes`

Returns the 0-based column name from `res`.

### `pg_result_cell(res: PgResult, row_idx: int, col_idx: int) -> bytes`

Returns the text bytes of cell `(row_idx, col_idx)` (or empty bytes if `NULL` or out of bounds).

### `pg_result_is_null(res: PgResult, row_idx: int, col_idx: int) -> bool`

Returns `true` iff cell `(row_idx, col_idx)` is SQL `NULL` (or out of bounds).

### `pg_result_cell_int(res: PgResult, row_idx: int, col_idx: int) -> int`

Parses signed 64-bit integer from cell `(row_idx, col_idx)` (or `0` if `NULL`/empty).

### `pg_result_to_json(res: PgResult) -> bytes`

Serializes all result rows in `res` as a JSON array of objects (`[{"col":"val",...}]`).

### `pg_with_tx(conn: PgConn, body: PgTxFn) -> int`

Executes closure `body(conn)` inside an atomic PostgreSQL transaction (`BEGIN` -> `body(conn)` ->
`COMMIT` when `result >= 0`, or automatic `ROLLBACK` when `result < 0` or `COMMIT` fails).
