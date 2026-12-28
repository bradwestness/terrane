# ext/query/rest_docs

Env-gated, zero-CDN OpenAPI 3.1 Explorer & Try-It HTML UI (`render_openapi_explorer`, fail-closed
when `playground_enabled == false`) plus runnable `.http` companion file generator
(`format_http_requests_file`) for REST, GraphQL, and OData v4 endpoints.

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
- Keep `playground_enabled` wired to an explicit dev/staging config flag (`false` by default in production).
- Check in generated `.http` companion files alongside top-level `openapi.json`, `schema.graphql`, and OData `$metadata` contracts so developers and editors can exercise endpoints directly.

## Behavior

### `render_openapi_explorer(title: bytes, spec_url: bytes, playground_enabled: bool) -> bytes`
Returns a zero-CDN, self-contained HTML5 OpenAPI 3.1 Explorer page when `playground_enabled` is
`true`, or empty bytes `""` when `false` (fail-closed in production). Escapes HTML special
characters in `title` and `spec_url`.
- Returns `(playground_enabled == false implies len(result) == 0) and (playground_enabled == true implies len(result) >= 64)`

| title | spec_url | playground_enabled | returns |
| --- | --- | --- | --- |
| "Orders API" | "/openapi.json" | false | "" |

### `format_http_requests_file(base_url: bytes, rest_path: bytes, graphql_path: bytes, odata_path: bytes, entity_set: bytes, sample_fields_csv: bytes) -> bytes`
Emits a runnable `.http` companion file (VS Code REST Client / JetBrains HTTP Client / `hurl`)
exercising the REST (`fields`/`filter`/`sort`/`limit`), GraphQL (`POST` + `/sdl`), and OData v4
(`$metadata`, `$select`, `$filter`, `$orderby`, `$top`, `$count`) endpoints.
- Returns `len(result) >= 64`
