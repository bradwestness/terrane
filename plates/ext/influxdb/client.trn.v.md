# ext/influxdb/client

Pure-Terrane, Z3-verified InfluxDB v2/v3 HTTP(S) client built on `ext/http/client`,
`std/crypto/sigv4::sigv4_uri_encode`, and `ext/influxdb/line`. Supports `Authorization: Token`,
custom CA PEM TLS 1.3, `influx_health`, `influx_write_lp`, and `influx_query_flux`.

## Permissions
- Only: `alloc, clock, fs, http, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/crypto` (allow: `alloc`)
- `ext/http` (allow: `alloc, clock, fs, http, net, rng`)

## Limits
- Wasm size: <= 352 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Build properly escaped Line Protocol points via `ext/influxdb/line::influx_point_{i64,str,bool}` before calling `influx_write_lp`, and query via `influx_query_flux`.

## Behavior

### `influx_config_default(endpoint: bytes, org: bytes, bucket: bytes, token: bytes) -> InfluxConfig`
Creates an `InfluxConfig` targeting `endpoint` (e.g. `"http://127.0.0.1:8086"`) with
`timeout_ms = 10000`.
- Returns `result.timeout_ms == 10000`

### `influx_config_with_ca_pem(cfg: InfluxConfig, ca_pem: bytes) -> InfluxConfig`
Returns a copy of `cfg` configured with custom root CA PEM `ca_pem`.
- Returns `len(result.ca_pem) == len(ca_pem)`

### `influx_health(cfg: InfluxConfig) -> bool`
Issues `GET /health` and returns `true` iff InfluxDB replies HTTP 200.
- When `len(cfg.endpoint) == 0`, returns `not result`
- Unchecked: `performs live HTTP/HTTPS /health RPC over net effect; covered by E2E and container suites`

### `influx_write_lp(cfg: InfluxConfig, lp_body: bytes) -> InfluxResult`
Writes Line Protocol points `lp_body` to `POST /api/v2/write?org=<org>&bucket=<bucket>&precision=ns`
with `Authorization: Token <token>`.
- When `len(lp_body) == 0 or len(cfg.org) == 0 or len(cfg.bucket) == 0`, returns `not result.ok`

### `influx_query_flux(cfg: InfluxConfig, flux_query: bytes) -> InfluxResult`
Executes a Flux query against `POST /api/v2/query?org=<org>` with `Content-Type: application/vnd.flux`
and `Accept: application/csv`, returning CSV rows in `result.body`.
- When `len(flux_query) == 0 or len(cfg.org) == 0`, returns `not result.ok`
