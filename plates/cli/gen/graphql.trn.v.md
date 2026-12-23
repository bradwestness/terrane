# cli/gen/graphql

GraphQL SDL + executable operations flavor spoke for `terrane gen client --graphql`. Parses
GraphQL `type` / `input` definitions (mapping non-null `!` scalars to Z3-checked invariants) and
`query` / `mutation` operations with typed `$var: Type` variables, lowering directly into
canonical `BDY1` Boundary IR (`cli/gen/ir`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 48 KB
- Memory: <= 2 MB
- Fuel: <= 10,000,000
- Overflow: checked

## Behavior

### `parse_graphql_to_ir(gql_src: bytes, plate_name: bytes) -> bytes`
Parses a GraphQL SDL / operations document into `[0x00][BDY1_ir...]` or `[0x01][err_msg]`.
Rejects invalid plate names, unclosed selection/type blocks, and empty documents with no types
or operations.
- Returns `len(result) >= 1`

| gql_src | plate_name | returns |
| --- | --- | --- |
| "" | "blog_gql" | "\x01GraphQL schema declares no types or operations" |
| "type Broken { id: ID!" | "blog_gql" | "\x01unclosed GraphQL block" |
