# ext/cassandra

Pure-Terrane, Z3-verified Apache Cassandra & ScyllaDB CQL Native Protocol v4 binary TCP/TLS 1.3
client (`ext/cassandra/cql`, `ext/cassandra/client`). Supports `STARTUP`/`READY`, `AUTHENTICATE`/
`AUTH_RESPONSE` (SASL PLAIN `PasswordAuthenticator`), `QUERY`, `PREPARE`/`EXECUTE` (auto-matching
server-advertised `int`/`bigint`/`text`/`boolean` parameter types from `ext/sql/driver` TLV),
`BATCH` (`LOGGED`/`UNLOGGED`/`COUNTER`), `RESULT` (`VOID`/`ROWS`/`PREPARED`/`SET_KEYSPACE`/
`SCHEMA_CHANGE`) into flat `CSR1` resultsets, and schema-checked CEL queries via `ext/cel/sql`
(`DIALECT_CASSANDRA`).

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
