# ext/clickhouse/tests/clickhouse_suite

Unit tests covering ClickHouse URL encoding, typed `param_pN` query targets, `RowBinary`
roundtrips, `JSONEachRow` row indexing, chunked transfer decoding, Zstd roundtrip decompression,
and `DIALECT_CLICKHOUSE` CEL-to-SQL compilation.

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

## Tests

### `test_rowbinary_jsoneachrow_chunked_and_zstd() -> bool`
Verifies `RowBinary` encode/decode roundtrip (`i64`, `u32`, `bool`, `str`), `JSONEachRow` line
counting/extraction, HTTP chunked decoding, and Zstd compress/decompress roundtrip.

### `test_clickhouse_cel_and_param_target() -> bool`
Verifies `ext/cel/sql::compile_where(..., DIALECT_CLICKHOUSE)` emits typed `{p1:Int64}` /
`{p2:String}` placeholders without `ESCAPE`, and `ch_build_query_target` encodes `param_pN`
safely.
