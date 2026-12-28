# notes/graphql

First-class GraphQL query & mutation endpoint handler for `examples/notes` built on
`ext/graphql/{core,sdl,http}`, `ext/query/{plan,auth,mutate}`, and `ext/sqlite/db::query_json_tlv`.
Serves the top-level `schema.graphql` SDL contract at `GET /graphql/sdl`, an env-gated zero-CDN
GraphQL Playground at `GET /graphql` (disabled fail-closed unless `NOTES_PLAYGROUND=1`),
column-projected parameterized SQLite queries, and CEL-authorized mutations (`createNote`,
`deleteNote`) with `RETURNING` column projection at `POST /graphql`.

## Permissions
- Only: `alloc, io, fs`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/http` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `ext/sql` (allow: `alloc`)
- `ext/query` (allow: `alloc`)
- `ext/graphql` (allow: `alloc`)
- `ext/sqlite` (allow: `alloc, io, fs`)

## Limits
- Wasm size: <= 512 KB
- Memory: <= 8 MB
- Fuel: <= 50,000,000
- Overflow: checked

## Behavior

### `notes_graphql_sdl() -> bytes`
Returns the canonical top-level GraphQL SDL contract matching `examples/notes/schema.graphql`.
- Returns `len(result) >= 64`

### `handle_graphql(db: ext/sqlite/db::SqliteDb, method: bytes, path: bytes, body: bytes, role: bytes, playground_enabled: bool) -> bytes`
Handles `GET /graphql/sdl`, env-gated `GET /graphql` Playground, and `POST /graphql` queries and
CEL-authorized mutations against SQLite `db`, returning a `std/http/server` response envelope or
`""` if `path` is not a GraphQL route.
- Unchecked: `executes parameterized SQLite query_json_tlv over live notes database`
