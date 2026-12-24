# ext/clickhouse

Pure-Terrane, Z3-verified ClickHouse HTTP(S) client (`ext/clickhouse/format`,
`ext/clickhouse/client`) supporting `RowBinary` and `JSONEachRow` formats, RFC 8878 Zstd
request/response HTTP compression (`std/compress/zstd`), `X-ClickHouse-User`/`X-ClickHouse-Key`
authentication, TLS 1.3 (`ext/tls`), typed `{pN:Type}` parameterized queries via `ext/sql/driver`,
and schema-checked CEL predicates via `ext/cel/sql` (`DIALECT_CLICKHOUSE`).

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
