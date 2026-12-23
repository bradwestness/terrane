# ext/mongo/cel

Pure-Terrane, Z3-verified **CEL-to-MongoDB BSON Filter Compiler** (`Only: alloc`). Compiles
validated `std/cel/ast` (`CEL1`) predicates directly into MongoDB BSON query filter documents
(`$and`, `$or`, `$nor`, `$ne`, `$lt`, `$lte`, `$gt`, `$gte`, `$in`, `$exists`, and
metacharacter-escaped `$regex` for `startsWith`/`endsWith`/`contains`), rejecting `$`-prefixed
field segments fail-closed to eliminate MongoDB operator and `$where` injection.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/cel` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 4 MB
- Fuel: <= 15,000,000
- Overflow: checked
- Max fn branches: <= 35
- Max file lines: <= 500

## Behavior

### `mongo_compile_cel(cel_expr: bytes) -> bytes`
Parses `cel_expr` via `std/cel/ast::parse_cel` and compiles it to `"\x00" + bson_filter_doc`
on success or `"\x01<reason>"` on syntax, operator-injection, or unsupported-construct error.
- Returns `len(result) >= 1`

| cel_expr | returns |
| --- | --- |
| "" | "\x01unexpected end of CEL expression" |
| "true" | "\x00\x05\x00\x00\x00\x00" |
| "age == 30" | "\x00\x12\x00\x00\x00\x12age\x00\x1e\x00\x00\x00\x00\x00\x00\x00\x00" |

### `mongo_cel_is_ok(compiled: bytes) -> bool`
Returns `true` iff `compiled` succeeded (`compiled[0] == 0`).

| compiled | returns |
| --- | --- |
| "\x00\x05\x00\x00\x00\x00" | true |
| "\x01bad" | false |

### `mongo_cel_bson(compiled: bytes) -> bytes`
Extracts the compiled BSON filter document from a successful `mongo_compile_cel` result, or
`""` on error.

| compiled | returns |
| --- | --- |
| "\x00\x05\x00\x00\x00\x00" | "\x05\x00\x00\x00\x00" |
| "\x01bad" | "" |

### `mongo_cel_error(compiled: bytes) -> bytes`
Extracts the error reason from a failed `mongo_compile_cel` result, or `""` on success.

| compiled | returns |
| --- | --- |
| "\x01bad op" | "bad op" |
| "\x00\x05\x00\x00\x00\x00" | "" |
