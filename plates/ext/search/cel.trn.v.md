# ext/search/cel

Pure, Z3-verified CEL-to-Elasticsearch/OpenSearch Query DSL compiler (`Only: alloc`) built on
`std/cel/ast` and `std/json/builder`. Lowers `&&`, `||`, `!`, `==`, `!=`, `<`, `<=`, `>`, `>=`,
`in [...]`, `startsWith(...)`, `contains(...)`, and `has(a.b)` into structured Query DSL JSON,
failing closed on unsupported or malformed CEL expressions.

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

### `es_cel_to_query(cel_expr: bytes) -> bytes`
Compiles `cel_expr` into `"\x00" + es_query_json` on success, or `"\x01<reason>"` on parse or
compilation failure.
- Returns `len(result) >= 1`

| cel_expr | returns |
| --- | --- |
| "status == 'open' && priority >= 3" | "\x00{\"bool\":{\"must\":[{\"term\":{\"status\":\"open\"}},{\"range\":{\"priority\":{\"gte\":3}}}]}}" |
| "tag in ['rust', 'wasm']" | "\x00{\"terms\":{\"tag\":[\"rust\",\"wasm\"]}}" |
| "name.startsWith('srv-')" | "\x00{\"prefix\":{\"name\":\"srv-\"}}" |
| "has(meta.owner)" | "\x00{\"exists\":{\"field\":\"meta.owner\"}}" |
| "1 +" | "\x01CEL parse error" |

### `es_build_search_body(cel_expr: bytes, size: int) -> bytes`
Builds a complete Elasticsearch/OpenSearch `_search` request body `{"size":N,"query":...}` (using
`{"match_all":{}}` when `cel_expr` is empty, or `es_cel_to_query(cel_expr)` otherwise). Returns
`"\x00" + body_json` or `"\x01<reason>"`.
- Returns `len(result) >= 1`

| cel_expr | size | returns |
| --- | --- | --- |
| "" | 10 | "\x00{\"size\":10,\"query\":{\"match_all\":{}}}" |
| "active == true" | 5 | "\x00{\"size\":5,\"query\":{\"term\":{\"active\":true}}}" |
| "bad +" | 10 | "\x01CEL parse error" |
