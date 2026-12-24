# ext/influxdb

Pure-Terrane, Z3-verified InfluxDB v2/v3 HTTP(S) client (`ext/influxdb/line`, `ext/influxdb/client`)
with strict Line Protocol escaping/serialization, `/api/v2/write`, Flux `/api/v2/query`,
Token auth, and TLS 1.3 via `ext/http/client`.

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
