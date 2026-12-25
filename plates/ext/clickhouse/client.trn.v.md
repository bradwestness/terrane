# ext/clickhouse/client

Pure-Terrane, Z3-verified ClickHouse HTTP(S) client over dual-stack TCP (`std/net/tcp`) and
pure-Terrane TLS 1.3 (`ext/tls`). Supports `X-ClickHouse-User`/`X-ClickHouse-Key` auth,
Zstd request/response compression (`Content-Encoding: zstd` / `Accept-Encoding: zstd`),
`Transfer-Encoding: chunked` decoding, `ch_ping`, `ch_exec`, typed `{pN:Type}` parameterized
queries (`ch_query_params`), CEL-powered `ch_query_cel`, and bulk `JSONEachRow` / `RowBinary`
inserts.

## Permissions
- Only: `alloc, clock, fs, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/compress` (allow: `alloc`)
- `std/http` (allow: `alloc`)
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
- ClickHouse HTTP/TLS client with Zstd (`ch_config_with_zstd`). Batch inserts via `ch_insert_json_each_row` or `ch_insert_rowbinary`, and query with `ch_query_params` or `ch_query_cel`.

## Behavior

### `ch_config_default(host: bytes, port: int, database: bytes, username: bytes, password: bytes) -> ClickHouseConfig`
Creates a cleartext HTTP `ClickHouseConfig` targeting `(host, port)` with `use_zstd = false` and
`timeout_ms = 10000`.
- Returns `result.port == port and not result.use_tls and not result.use_zstd`

### `ch_config_tls(host: bytes, port: int, database: bytes, username: bytes, password: bytes, tls_cfg: ext/tls/conn::TlsConfig) -> ClickHouseConfig`
Creates an HTTPS (TLS 1.3) `ClickHouseConfig` targeting `(host, port)` using `tls_cfg`.
- Returns `result.port == port and result.use_tls`

### `ch_config_with_zstd(cfg: ClickHouseConfig, enable: bool) -> ClickHouseConfig`
Returns a copy of `cfg` with Zstd HTTP request/response compression enabled or disabled.
- Returns `result.use_zstd == enable`

### `ch_ping(cfg: ClickHouseConfig) -> bool`
Issues `GET /ping` and returns `true` iff ClickHouse replies HTTP 200 with `"Ok."`.
- When `cfg.port < 1 or cfg.port > 65535`, returns `not result`
- Unchecked: `performs live HTTP/HTTPS /ping RPC over net effect; covered by E2E and container suites`

### `ch_exec(cfg: ClickHouseConfig, sql: bytes) -> ClickHouseResult`
Executes `sql` via HTTP(S) `POST /?database=<db>` (with optional Zstd compression when
`cfg.use_zstd == true`), failing closed on invalid port, transport failure, or non-2xx status.
- When `cfg.port < 1 or cfg.port > 65535`, returns `not result.ok`

### `ch_query_params(cfg: ClickHouseConfig, sql: bytes, params_tlv: bytes, format_name: bytes) -> ClickHouseResult`
Executes parameterized `sql` (`{p1:Int64}`, `{p2:String}`, ...) with `ext/sql/driver`
`params_tlv` passed as ClickHouse HTTP `param_pN` query parameters and output format
`format_name` (`"JSONEachRow"`, `"RowBinary"`, etc.; omitted if empty).
- When `cfg.port < 1 or cfg.port > 65535`, returns `not result.ok`

### `ch_query_cel(cfg: ClickHouseConfig, table: bytes, columns_csv: bytes, schema_cols: bytes, cel_expr: bytes, order_by: bytes, limit: int) -> ClickHouseResult`
Compiles `cel_expr` against `schema_cols` via `ext/cel/sql::compile_where(..., DIALECT_CLICKHOUSE)`
into typed `{pN:Type}` ClickHouse SQL and executes
`SELECT <columns_csv> FROM \`<table>\` WHERE <where> [ORDER BY <order_by>] [LIMIT <limit>] FORMAT JSONEachRow`.
- When `cfg.port < 1 or cfg.port > 65535`, returns `not result.ok`

### `ch_insert_json_each_row(cfg: ClickHouseConfig, table: bytes, ndjson_body: bytes) -> ClickHouseResult`
Bulk-inserts `ndjson_body` into `<table>` via `INSERT INTO \`<table>\` FORMAT JSONEachRow`
(Zstd-compressed when `cfg.use_zstd == true`), failing closed on invalid table identifiers.
- When `cfg.port < 1 or cfg.port > 65535`, returns `not result.ok`

### `ch_insert_rowbinary(cfg: ClickHouseConfig, table: bytes, rowbinary_body: bytes) -> ClickHouseResult`
Bulk-inserts binary rows `rowbinary_body` into `<table>` via `INSERT INTO \`<table>\` FORMAT RowBinary`
(Zstd-compressed when `cfg.use_zstd == true`), failing closed on invalid table identifiers.
- When `cfg.port < 1 or cfg.port > 65535`, returns `not result.ok`
