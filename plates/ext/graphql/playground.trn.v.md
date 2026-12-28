# ext/graphql/playground

Env-gated, zero-CDN interactive GraphQL Playground & SDL Docs viewer (`Only: alloc`). Returns
empty bytes when `playground_enabled == false` (fail-closed in production).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 1 MB
- Fuel: <= 1,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Always wire `playground_enabled` to an explicit dev/staging toggle (default `false` in production) so interactive API consoles are disabled fail-closed in production deployments.

## Behavior

### `render_graphql_playground(title: bytes, endpoint: bytes, sdl_url: bytes, sample_query: bytes, playground_enabled: bool) -> bytes`
Renders a self-contained, zero-CDN HTML5 GraphQL Playground & SDL Docs viewer when
`playground_enabled == true`, or `""` when `false`. HTML-escapes `title` and `sdl_url`.
- Returns `(playground_enabled == false implies len(result) == 0) and (playground_enabled == true implies len(result) >= 64)`

| title | endpoint | sdl_url | sample_query | playground_enabled | returns |
| --- | --- | --- | --- | --- | --- |
| "Orders GraphQL" | "/graphql" | "/graphql/sdl" | "{ orders { id } }" | false | "" |
