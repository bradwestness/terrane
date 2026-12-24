# ext/cassandra/tests

Unit tests for `ext/cassandra/cql` and `ext/cel/sql` (`DIALECT_CASSANDRA`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `ext/sql` (allow: `alloc`)
- `ext/cel` (allow: `alloc`)
- `ext/cassandra` (allow: `alloc`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Overflow: checked
