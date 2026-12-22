# ext/postgres/tests/pg_suite

Native unit tests for `ext/postgres/wire` and `ext/postgres/scram`, verifying PostgreSQL v3.0
wire framing (`SSLRequest`, `StartupMessage`, `Parse`/`Bind`/`Execute`/`Sync`, `RowDescription`,
`DataRow` NULL & text, `ErrorResponse`, `CommandComplete`) and the official RFC 7677 Section 3
`SCRAM-SHA-256` test vector.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `ext/postgres` (allow: `alloc`)

## Limits
- Wasm size: <= 96 KB
- Memory: <= 1 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Tests

### `test_pg_wire_and_scram_rfc7677() -> bool`

Verifies PostgreSQL v3 message encoding/decoding AND the official RFC 7677 Section 3
`SCRAM-SHA-256` proof & server signature vectors.
