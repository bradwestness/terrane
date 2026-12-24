# ext/qdrant/cel

Pure, Z3-verified CEL-to-Qdrant Payload Filter compiler (`Only: alloc`) built on `std/cel/ast` and
`std/json/builder`. Compiles `&&`, `||`, `!`, `==`, `!=`, `<`, `<=`, `>`, `>=`, `in [...]`, and
`contains(...)` into valid top-level Qdrant `Filter` JSON (`{"must":[...]}`, `{"should":[...]}`,
`{"must_not":[...]}`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/cel` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 2 MB
- Fuel: <= 5,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Behavior

### `qdrant_cel_to_filter(cel_expr: bytes) -> bytes`
Compiles `cel_expr` into `"\x00" + qdrant_filter_json` on success, or `"\x01<reason>"` on error.
- Returns `len(result) >= 1`

| cel_expr | returns |
| --- | --- |
| "city == 'London'" | "\x00{\"must\":[{\"key\":\"city\",\"match\":{\"value\":\"London\"}}]}" |
| "city == 'London' && score >= 10" | "\x00{\"must\":[{\"key\":\"city\",\"match\":{\"value\":\"London\"}},{\"key\":\"score\",\"range\":{\"gte\":10}}]}" |
| "tag in ['ai', 'db']" | "\x00{\"must\":[{\"key\":\"tag\",\"match\":{\"any\":[\"ai\",\"db\"]}}]}" |
| "1 +" | "\x01CEL parse error" |

### `qdrant_build_search_body(vector_json: bytes, cel_filter: bytes, limit: int, with_payload: bool) -> bytes`
Builds a Qdrant `/collections/<name>/points/search` JSON request body combining `vector_json`,
optional CEL `filter` (compiled via `qdrant_cel_to_filter` when `cel_filter` is non-empty),
`limit`, and `with_payload`. Returns `"\x00" + body_json` or `"\x01<reason>"`.
- Returns `len(result) >= 1`

| vector_json | cel_filter | limit | with_payload | returns |
| --- | --- | --- | --- | --- |
| "[0.1,0.2]" | "" | 5 | true | "\x00{\"vector\":[0.1,0.2],\"limit\":5,\"with_payload\":true}" |
| "[0.1,0.2]" | "k == 1" | 3 | false | "\x00{\"vector\":[0.1,0.2],\"limit\":3,\"with_payload\":false,\"filter\":{\"must\":[{\"key\":\"k\",\"match\":{\"value\":1}}]}}" |
| "not-json" | "" | 5 | true | "\x01invalid vector JSON" |
