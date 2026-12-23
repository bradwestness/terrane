# ext/mongo/tests/mongo_suite

Unit tests for `ext/mongo/bson`, `ext/mongo/cel`, and `ext/mongo/wire` covering BSON v1.1
documents/arrays/validation, CEL-to-BSON filter compilation (`$and`, `$or`, `$nor`, `$gte`,
`$in`, `$exists`, escaped `$regex`, and `$`-prefix operator-injection rejection), and `OP_MSG`
+ `OP_COMPRESSED` (Zstd) roundtrips.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `ext/mongo` (allow: `alloc`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 8 MB
- Fuel: <= 40,000,000
- Overflow: checked

## Tests

### `test_bson_and_wire_zstd_roundtrip() -> bool`
Verifies BSON v1.1 document/array building, validation, field readers, `OP_MSG` encoding, and
`OP_COMPRESSED` Zstd encode/decode roundtrips.

### `test_mongo_cel_filter_compiler_and_injection_guard() -> bool`
Verifies `mongo_compile_cel` across logical combinators, numeric/string/bool/null comparisons,
`in` lists, `has()`, metacharacter-escaped `startsWith`/`endsWith`/`contains`, and fail-closed
rejection of `$where`/operator injection.
