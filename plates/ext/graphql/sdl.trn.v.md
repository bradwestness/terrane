# ext/graphql/sdl

Top-level GraphQL Schema Definition Language (SDL) validator (`sdl_validate`) and fail-closed
`__schema` introspection JSON emitter (`sdl_to_introspection_json`) (`Only: alloc`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 2 MB
- Fuel: <= 5,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Keep your public GraphQL contract in a top-level `schema.graphql` file, validate it at startup with `sdl_validate`, and pass `allow_introspection = false` in production unless live `__schema` discovery is explicitly enabled.

## Behavior

### `sdl_validate(sdl: bytes) -> bool`
Returns `true` iff `sdl` is a non-empty, structurally balanced GraphQL Schema Definition Language
document containing at least one `type ` or `schema` block, with no unclosed strings or unmatched
delimiters.

| sdl | returns |
| --- | --- |
| "type Query { orders: [Order!]! } type Order { id: Int! customer: String! }" | true |
| "type Query { orders: [Order!" | false |
| "" | false |
| "hello world" | false |

### `sdl_to_introspection_json(sdl: bytes, allow_introspection: bool) -> bytes`
Builds a GraphQL `__schema` introspection JSON document from `sdl` when `allow_introspection` is
`true`, or returns a fail-closed GraphQL errors payload when `false`.
- Returns `len(result) >= 1`

| sdl | allow_introspection | returns |
| --- | --- | --- |
| "type Query { id: Int }" | false | "{\"errors\":[{\"message\":\"GraphQL introspection is disabled\"}]}" |
