# ext/libsql/client

Pure-Terrane, Z3-verified Turso / libSQL Hrana-over-HTTP (`/v2/pipeline`) client built on
`ext/http/client`, `ext/libsql/hrana`, `ext/sql/driver` (`DIALECT_SQLITE`), and `ext/cel/sql`.
Supports `libsql_health`, `libsql_exec`, `libsql_query_params`, and `libsql_query_cel`.

## Permissions
- Only: `alloc, clock, fs, http, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `ext/http` (allow: `alloc, clock, fs, http, net, rng`)
- `ext/sql` (allow: `alloc`)
- `ext/cel` (allow: `alloc`)

## Limits
- Wasm size: <= 352 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Turso / libSQL Hrana-over-HTTPS client. Prefer `libsql_query_params` or schema-checked `libsql_query_cel` over raw SQL string concatenation.

## Behavior

### `libsql_config_default(endpoint: bytes, auth_token: bytes) -> LibSqlConfig`
Creates a `LibSqlConfig` targeting `endpoint` (e.g. `"http://127.0.0.1:8080"`) with
`timeout_ms = 10000`.
- Returns `result.timeout_ms == 10000`

### `libsql_config_with_ca_pem(cfg: LibSqlConfig, ca_pem: bytes) -> LibSqlConfig`
Returns a copy of `cfg` configured with custom root CA PEM `ca_pem`.
- Returns `len(result.ca_pem) == len(ca_pem)`

### `libsql_health(cfg: LibSqlConfig) -> bool`
Issues `GET /health` and returns `true` iff libSQL `sqld` replies HTTP 200.
- When `len(cfg.endpoint) == 0`, returns `not result`
- Unchecked: `performs live HTTP/HTTPS /health RPC over net effect; covered by E2E and container suites`

### `libsql_exec(cfg: LibSqlConfig, sql: bytes) -> LibSqlResult`
Executes `sql` via `POST /v2/pipeline` with no bound parameters.
- When `len(sql) == 0`, returns `not result.ok`

### `libsql_query_params(cfg: LibSqlConfig, sql: bytes, params_tlv: bytes) -> LibSqlResult`
Rewrites canonical `:N` placeholders to SQLite `?N` (via `ext/sql/driver::rewrite_placeholders`)
and executes parameterized `sql` with `params_tlv` via `POST /v2/pipeline`.
- When `len(sql) == 0`, returns `not result.ok`

### `libsql_query_cel(cfg: LibSqlConfig, table: bytes, columns_csv: bytes, schema_cols: bytes, cel_expr: bytes, order_by: bytes, limit: int) -> LibSqlResult`
Compiles `cel_expr` against `schema_cols` via `ext/cel/sql::compile_where(..., DIALECT_SQLITE)` and
executes `SELECT <columns_csv> FROM "<table>" WHERE <where> [ORDER BY <order_by>] [LIMIT <limit>]`
via `libsql_query_params`.
- When `len(table) == 0 or len(cel_expr) == 0`, returns `not result.ok`
