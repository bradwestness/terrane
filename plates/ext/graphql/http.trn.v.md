# ext/graphql/http

Pure `Only: alloc` HTTP route & envelope helpers for GraphQL services built on `ext/http/app` +
`std/http/server`. Serves the public SDL contract (`GET <endpoint>/sdl`), env-gated Playground
(`GET <endpoint>`), request JSON payload decoding (`query`/`variables`), and fail-closed
introspection responses (`gql_introspection_response`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/http` (allow: `alloc`)

## Limits
- Wasm size: <= 48 KB
- Memory: <= 2 MB
- Fuel: <= 5,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Pair with `ext/http/app::res_send_envelope(res, env)` for zero-boilerplate `GET /graphql`, `GET /graphql/sdl`, and `POST /graphql` routing while keeping `ext/graphql` strictly `Only: alloc`.

## Behavior

### `gql_extract_request_query(body_json: bytes) -> bytes`
Extracts the unescaped `"query"` field from a GraphQL HTTP POST JSON body, or `""` if missing.

| body_json | returns |
| --- | --- |
| "{\"query\":\"{ orders { id } }\"}" | "{ orders { id } }" |
| "{}" | "" |

### `gql_extract_request_variables(body_json: bytes) -> bytes`
Extracts the raw `"variables"` JSON object slice from a GraphQL HTTP POST JSON body, or `"{}"`.
- Returns `len(result) >= 2`

| body_json | returns |
| --- | --- |
| "{\"query\":\"{ x }\",\"variables\":{\"min\":500}}" | "{\"min\":500}" |
| "{\"query\":\"{ x }\"}" | "{}" |

### `gql_handle_meta_route(method: bytes, path: bytes, endpoint: bytes, title: bytes, sdl: bytes, sample_query: bytes, playground_enabled: bool) -> bytes`
Handles `GET <endpoint>/sdl` (`200 text/plain` when `playground_enabled == true`, or `404` when
disabled) and `GET <endpoint>` (`200 text/html` when `playground_enabled == true`, or `404
application/json` when `false`). Returns `""` when the request does not match either meta route.

| method | path | endpoint | title | sdl | sample_query | playground_enabled | returns |
| --- | --- | --- | --- | --- | --- | --- | --- |
| "POST" | "/graphql" | "/graphql" | "Shop" | "type Query { id: Int }" | "{ id }" | true | "" |
| "GET" | "/other" | "/graphql" | "Shop" | "type Query { id: Int }" | "{ id }" | false | "" |
| "GET" | "/graphql/sdl" | "/graphql" | "Shop" | "x" | "{ id }" | true | b"\xc8\x00\x19\x00text/plain; charset=utf-8\x01\x00\x00\x00x" |

### `gql_introspection_response(sdl: bytes, allow_introspection: bool) -> bytes`
Returns a `200 application/json` `__schema` introspection envelope when `allow_introspection == true`,
or a fail-closed `403 application/json` GraphQL error envelope when `false`.
- Returns `len(result) >= 24`
