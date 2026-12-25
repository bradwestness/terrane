# ext/cassandra/client

Pure-Terrane, Z3-verified Apache Cassandra & ScyllaDB client over dual-stack TCP (`std/net/tcp`)
and pure-Terrane TLS 1.3 (`ext/tls`). Implements CQL Native Protocol v4 `STARTUP`/`READY`/
`AUTHENTICATE`/`AUTH_RESPONSE` (SASL PLAIN), `QUERY`, `PREPARE`/`EXECUTE` with `ext/sql/driver`
TLV bindings, `BATCH`, and schema-checked CEL queries via `ext/cel/sql` (`DIALECT_CASSANDRA`).

## Permissions
- Only: `alloc, clock, fs, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/net` (allow: `alloc, fs, net`)
- `ext/tls` (allow: `alloc, clock, fs, net, rng`)
- `ext/sql` (allow: `alloc`)
- `ext/cel` (allow: `alloc`)

## Limits
- Wasm size: <= 256 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Native CQL v4/v5 binary driver over TCP/TLS 1.3. Prefer `cassandra_prepare` + `cassandra_execute_tlv` or schema-checked `cassandra_query_cel` over raw CQL string building.

## Behavior

### `cassandra_config_default(host: bytes, port: int, keyspace: bytes, username: bytes, password: bytes) -> CassandraConfig`
Creates a cleartext TCP `CassandraConfig` targeting `(host, port)` with `CL_ONE` consistency and
`timeout_ms = 10000`.
- Returns `result.port == port and not result.use_tls and result.consistency == 1`

### `cassandra_config_tls(host: bytes, port: int, keyspace: bytes, username: bytes, password: bytes, tls_cfg: ext/tls/conn::TlsConfig) -> CassandraConfig`
Creates a TLS 1.3 `CassandraConfig` targeting `(host, port)` using `tls_cfg`.
- Returns `result.port == port and result.use_tls`

### `cassandra_config_with_consistency(cfg: CassandraConfig, consistency: int) -> CassandraConfig`
Returns a copy of `cfg` using CQL consistency level `consistency`.
- Returns `result.consistency == consistency`

### `cassandra_connect(cfg: CassandraConfig) -> CassandraConn`
Connects over TCP or TLS 1.3, completes CQL v4 `STARTUP` (and SASL PLAIN `AUTH_RESPONSE` when
prompted by `AUTHENTICATE`), and executes `USE "<keyspace>"` when `cfg.keyspace` is non-empty.
- When `cfg.port < 1 or cfg.port > 65535`, returns `not result.ok`

### `cassandra_is_open(conn: CassandraConn) -> bool`
Returns `true` iff `conn` is open and healthy.
- Returns `result == conn.ok`

### `cassandra_last_error(conn: CassandraConn) -> bytes`
Returns the last transport or CQL error message recorded on `conn`.
- Unchecked: `trivial field accessor on CassandraConn; covered by E2E and container suites`

### `cassandra_close(conn: CassandraConn) -> unit`
Closes the underlying TCP or TLS 1.3 connection and marks `conn` closed.
- Returns `not conn.ok`
- Unchecked: `performs live TCP/TLS socket teardown`

### `cassandra_query(conn: CassandraConn, cql: bytes) -> CassandraResult`
Executes `cql` via CQL v4 `QUERY` and decodes any `ROWS` payload into `CSR1`.
- When `not conn.ok`, returns `not result.ok`

### `cassandra_prepare(conn: CassandraConn, cql: bytes) -> CassandraPrepared`
Prepares `cql` on the server via CQL v4 `PREPARE`, capturing `stmt_id` and expected CQL bind
parameter types (`param_types`).
- When `not conn.ok`, returns `not result.ok`

### `cassandra_execute_tlv(conn: CassandraConn, prep: CassandraPrepared, params_tlv: bytes) -> CassandraResult`
Executes prepared statement `prep` via CQL v4 `EXECUTE` using typed `ext/sql/driver` `params_tlv`.
- When `not conn.ok`, returns `not result.ok`

### `cassandra_query_params(conn: CassandraConn, cql: bytes, params_tlv: bytes) -> CassandraResult`
Prepares and executes parameterized `cql` (`?` placeholders) using `ext/sql/driver` `params_tlv`.
- When `not conn.ok`, returns `not result.ok`

### `cassandra_query_cel(conn: CassandraConn, table: bytes, columns_csv: bytes, schema_cols: bytes, cel_expr: bytes, allow_filtering: bool, limit: int) -> CassandraResult`
Compiles `cel_expr` against `schema_cols` via `ext/cel/sql::compile_where(..., DIALECT_CASSANDRA)`
into flat CQL `WHERE` (`?` placeholders) and executes `SELECT <columns_csv> FROM "<table>" WHERE <where> [LIMIT <limit>] [ALLOW FILTERING]`.
- When `not conn.ok`, returns `not result.ok`

### `cassandra_batch_exec(conn: CassandraConn, batch_type: int, cql_lines: bytes) -> bool`
Executes a CQL v4 `BATCH` (`BATCH_LOGGED`/`BATCH_UNLOGGED`/`BATCH_COUNTER`) of newline-delimited
CQL statements.
- When `not conn.ok`, returns `not result`
- Unchecked: `performs live CQL BATCH RPC over net effect; covered by E2E and container suites`

### `cassandra_col_count(res: CassandraResult) -> int`
Returns the number of columns in `res` (`0..=128`).
- Returns `0 <= result <= 128`
- Unchecked: `delegates to Z3-verified csr1_col_count on CassandraResult.csr1`

### `cassandra_row_count(res: CassandraResult) -> int`
Returns the number of rows in `res` (`0..=4096`).
- Returns `0 <= result <= 4096`
- Unchecked: `delegates to Z3-verified csr1_row_count on CassandraResult.csr1`

### `cassandra_col_name(res: CassandraResult, col_idx: int) -> bytes`
Returns the UTF-8 column name at `col_idx` in `res`.
- Unchecked: `delegates to Z3-verified csr1_col_name on CassandraResult.csr1`

### `cassandra_cell_is_null(res: CassandraResult, row_idx: int, col_idx: int) -> bool`
Returns `true` iff cell `(row_idx, col_idx)` in `res` is `NULL` or out of bounds.
- Unchecked: `delegates to Z3-verified csr1_cell_is_null on CassandraResult.csr1`

### `cassandra_cell_text(res: CassandraResult, row_idx: int, col_idx: int) -> bytes`
Returns the UTF-8 string bytes of cell `(row_idx, col_idx)` in `res`.
- Unchecked: `delegates to Z3-verified csr1_cell_text on CassandraResult.csr1`

### `cassandra_cell_i64(res: CassandraResult, row_idx: int, col_idx: int) -> int`
Returns the signed 64-bit integer value of cell `(row_idx, col_idx)` in `res`.
- Unchecked: `delegates to Z3-verified csr1_cell_i64 on CassandraResult.csr1`

### `cassandra_cell_bool(res: CassandraResult, row_idx: int, col_idx: int) -> bool`
Returns the boolean value of cell `(row_idx, col_idx)` in `res`.
- Unchecked: `delegates to Z3-verified csr1_cell_bool on CassandraResult.csr1`
