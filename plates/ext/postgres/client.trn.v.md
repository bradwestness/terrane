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
- `ext/sql` (allow: `alloc`)

## Constants
- `SSL_DISABLE = 0`
- `SSL_PREFER = 1`
- `SSL_REQUIRE = 2`

## Limits
- Wasm size: <= 256 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Guidance
- Native PostgreSQL v3.0 driver (TLS 1.3 STARTTLS, SCRAM-SHA-256). Prefer `pg_query_cached` / `pg_query_tlv` over unparameterized `pg_exec`, wrap multi-statement mutations in `pg_with_tx`, batch reads with `pg_pipeline_*`, and use `ext/postgres/pool` + `ext/postgres/migrate` in services.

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

### `pg_conn_empty() -> PgConn`

Creates a closed placeholder `PgConn` value for lazy connection pool slots.

- Unchecked: `constructs inert closed PgConn struct for pool initialization`

### `pg_fd(conn: PgConn) -> int`

Returns the underlying plain-TCP socket descriptor (`>= 0`) for external `epoll`/`kqueue`/`poll`
event loops, or `-1` when closed or wrapped in TLS.

- Returns `result >= -1`
- Unchecked: `inspects live PgConn socket descriptor; covered by E2E non-blocking Postgres suite`

### `pg_cached_stmt_count(conn: PgConn) -> int`

Returns the number of prepared statements currently cached on `conn` (`0..=64`).

- Unchecked: `inspects live PgConn statement cache count (0 is valid on fresh conn); covered by E2E suite`

### `pg_pipeline_pending(conn: PgConn) -> int`

Returns the number of in-flight pipelined queries currently awaiting backend responses on `conn`.

- Unchecked: `inspects live PgConn pipeline counter (0 is valid when idle); covered by E2E suite`

### `pg_prepare(conn: PgConn, stmt_name: bytes, sql: bytes) -> bool`

Prepares named server-side statement `stmt_name` for `sql` once (`Parse` + `Sync`) and drains
through `ReadyForQuery`. Returns `true` on success.

- Unchecked: `performs network Parse+Sync round-trip via net effect; covered by E2E Postgres suite`

### `pg_exec_prepared(conn: PgConn, stmt_name: bytes, params: ext/postgres/wire::PgParams) -> PgResult`

Executes an already-prepared statement `stmt_name` (`Bind` + `Describe` + `Execute` + `Sync`,
skipping `Parse`) and returns the collected `PgResult`.

- Unchecked: `executes prepared statement over network via net effect; covered by E2E Postgres suite`

### `pg_query_cached(conn: PgConn, sql: bytes, params: ext/postgres/wire::PgParams) -> PgResult`

Executes parameterized `sql` using `conn`'s per-connection prepared-statement cache (up to 64
distinct statements): pipelines `Parse` + `Bind` + `Describe` + `Execute` + `Sync` on the first
invocation and caches the named statement, then skips `Parse` on all subsequent calls.

- Unchecked: `executes statement-cached query over network via net effect; covered by E2E Postgres suite`

### `pg_pipeline_begin(conn: PgConn) -> unit`

Resets `conn`'s outbound Extended Query pipeline batch buffer for queueing multiple queries into a
single network round trip.

- Unchecked: `resets mutable pipeline batch buffer on PgConn`

### `pg_pipeline_add(conn: PgConn, sql: bytes, params: ext/postgres/wire::PgParams) -> bool`

Appends one parameterized query to `conn`'s outbound pipeline batch (emitting `Parse` only on
statement-cache miss, followed by `Bind` + `Describe` + `Execute`) without performing network I/O.

- Unchecked: `appends wire frames to mutable pipeline batch buffer; covered by E2E Postgres suite`

### `pg_pipeline_add_prepared(conn: PgConn, stmt_name: bytes, params: ext/postgres/wire::PgParams) -> bool`

Appends `Bind` + `Describe` + `Execute` for an explicitly prepared statement `stmt_name` to
`conn`'s outbound pipeline batch without performing network I/O.

- Unchecked: `appends prepared-statement wire frames to mutable pipeline batch buffer`

### `pg_pipeline_flush(conn: PgConn) -> int`

Appends a single `Sync` message to the queued pipeline batch, writes the entire batch in one
network write, and returns total in-flight pipelined queries (`>= 0`) or `-1` on write error.

- Unchecked: `writes pipelined batch over network via net effect; covered by E2E Postgres suite`

### `pg_pipeline_next(conn: PgConn) -> PgResult`

Reads and returns the next pipelined query's `PgResult` from `conn` (consuming the trailing
`ReadyForQuery` automatically when the final in-flight query completes).

- Unchecked: `reads next pipelined query response via net effect; covered by E2E Postgres suite`

### `pg_set_nonblock(conn: PgConn, enable: bool) -> bool`

Switches `conn`'s plain-TCP socket between non-blocking (`true`) and blocking (`false`) mode via
`std/net/tcp::set_nonblocking`.

- Unchecked: `toggles O_NONBLOCK on live PgConn socket via net effect; covered by E2E Postgres suite`

### `pg_wait_ready(conn: PgConn, want_write: bool, timeout_ms: int) -> int`

Polls `conn`'s socket for readability (and writability when `want_write` is `true`) up to
`timeout_ms` milliseconds via `std/net/tcp::poll_ready`.

- Unchecked: `polls live PgConn socket readiness via net effect; covered by E2E Postgres suite`

### `pg_pipeline_send_nb(conn: PgConn) -> int`

Non-blockingly flushes queued/staged pipeline bytes (appending `Sync` once) via
`std/net/tcp::write_nb`. Returns `0` when completely sent, `1` when more bytes remain (`EAGAIN`,
poll for write readiness), or `-1` on error.

- Unchecked: `performs non-blocking socket write via net effect; covered by E2E Postgres suite`

### `pg_poll_read_nb(conn: PgConn) -> int`

Performs one non-blocking socket read into `conn`'s receive buffer via `std/net/tcp::read_into`.
Returns bytes read (`> 0`), `0` on `EAGAIN` (no data ready yet), or `-1` on EOF/socket error.

- Unchecked: `performs non-blocking socket read via net effect; covered by E2E Postgres suite`

### `pg_try_next_result(conn: PgConn) -> PgResult`

Non-blocking pipelined response decoder: if a complete query result is already buffered in
`conn.rx_buf`, consumes its frames and returns the populated `PgResult`; otherwise leaves
`conn.rx_buf` untouched and returns an empty pending result (`ok == false`, `tx_status == 0`,
`err_msg == ""`) without blocking.

- Unchecked: `decodes buffered non-blocking PgResult state machine; covered by E2E Postgres suite`

### `pg_try_next_rows(conn: PgConn, out_meta: buf) -> bool`

Zero-allocation non-blocking pipelined response decoder: if a complete query result is already
buffered in `conn.rx_buf`, decodes all `DataRow` frames directly into `conn`'s reusable row buffer
(readable via `pg_conn_rows_buf`) without allocating per-message structs or result blobs, writes
`[ok(0/1), tx_status, rows_affected, col_count, row_count, rows_blob_len]` into `out_meta[0..6)`,
and returns `true`. Leaves `conn.rx_buf` untouched and returns `false` if incomplete.

- Given `len(out_meta) >= 6`
- Unchecked: `zero-allocation non-blocking pipelined PostgreSQL response decoder; covered by E2E suite`

### `pg_conn_rows_buf(conn: PgConn) -> bytes`

Returns `conn`'s reusable packed `DataRow` slab (`[u32be row_len][DataRow body]...`) populated by
the most recent `pg_try_next_rows` call (valid slice `0..out_meta[5)`).

- Returns `len(result) == len(conn.res_rows_buf)`

### `pg_query_tlv(conn: PgConn, sql: bytes, params_tlv: bytes) -> PgResult`

Executes parameterized `sql` (`$1`, `$2`, ...) using packed `ext/sql/driver` / `ext/cel/sql`
`params_tlv`, unpacking typed parameters into PostgreSQL Extended Query `Bind` frames.

- When `not conn.ok`, returns `not result.ok`
