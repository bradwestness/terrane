# ext/postgres

Native **PostgreSQL v3.0 wire protocol** client over dual-stack TCP and pure-Terrane TLS 1.3
(`SSLRequest` STARTTLS upgrade via `ext/tls`), featuring RFC 7677 `SCRAM-SHA-256` authentication,
parameterized Extended Query (`Parse`/`Bind`/`Describe`/`Execute`/`Sync`), closure-driven
transactions (`pg_with_tx`), SHA-256 checksum-verified schema migrations, and bounded connection
pooling (`PgPool`) with zero external dependencies.

## Permissions
- Only: `alloc, clock, fs, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/crypto` (allow: `alloc, rng`)
- `std/net` (allow: `alloc, fs, net`)
- `ext/tls` (allow: `alloc, clock, fs, net, rng`)
- `ext/sql` (allow: `alloc`)

## Limits
- Wasm size: <= 256 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked
