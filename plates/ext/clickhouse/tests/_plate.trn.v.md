# ext/clickhouse/tests

Unit tests for `ext/clickhouse/format` and `ext/cel/sql` (`DIALECT_CLICKHOUSE`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/compress` (allow: `alloc`)
- `ext/sql` (allow: `alloc`)
- `ext/cel` (allow: `alloc`)
- `ext/clickhouse` (allow: `alloc`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Overflow: checked
