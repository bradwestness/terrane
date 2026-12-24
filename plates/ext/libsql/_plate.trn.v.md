# ext/libsql

Pure-Terrane, Z3-verified Turso / libSQL Hrana-over-HTTP (`/v2/pipeline`) client (`ext/libsql/hrana`,
`ext/libsql/client`) with typed `ext/sql/driver` (`DIALECT_SQLITE`) parameter encoding, schema-checked
CEL `WHERE` compilation via `ext/cel/sql`, Bearer token auth, and TLS 1.3 via `ext/http/client`.

## Permissions
- Only: `alloc, clock, fs, http, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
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
