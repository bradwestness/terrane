# ext/graphql

First-class, Z3-verified GraphQL API Plate (`Only: alloc`): top-level human-auditable SDL
contract validation (`sdl_validate`), gated `__schema` introspection (`sdl_to_introspection_json`),
bounded-depth & bounded-complexity query parsing (`parse_graphql_query`), direct column-projected
lowering to `ext/query/plan::QueryPlan` (`gql_to_query_plan` — never `SELECT *`), env-gated
zero-CDN GraphQL Playground (`render_graphql_playground`), and `std/http/server` envelope route
helpers (`ext/graphql/http`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/cel` (allow: `alloc`)
- `std/http` (allow: `alloc`)
- `ext/query` (allow: `alloc`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked
