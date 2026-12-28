# orderhub/odata

First-class OData v4 analytics & ERP query endpoint for `examples/orderhub` built on
`ext/odata/{core,metadata,http}` and `ext/query/plan`. Serves the OData v4 Service Document
(`GET /odata`), CSDL XML contract (`GET /odata/$metadata` matching `metadata.csdl.xml`),
env-gated zero-CDN OData Query Builder (`GET /odata/playground`, disabled fail-closed unless
`ORDERHUB_PLAYGROUND=1`), and column-projected `GET /odata/Orders?$select=&$filter=&$orderby=&$top=&$skip=&$count=true`
queries compiled to parameterized PostgreSQL SQL (or evaluated in-memory with identical column
projection and `CEL1` filtering when running offline without Postgres).

## Permissions
- Only: `alloc, clock, fs, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/http` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `ext/sql` (allow: `alloc`)
- `ext/query` (allow: `alloc`)
- `ext/odata` (allow: `alloc`)
- `ext/postgres` (allow: `alloc, clock, fs, net, rng`)

## Limits
- Wasm size: <= 384 KB
- Memory: <= 8 MB
- Fuel: <= 30,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Behavior

### `orderhub_odata_csdl_xml() -> bytes`
Returns the canonical OData v4 CSDL XML `$metadata` contract for `Northstar.Order` (`Orders`).
- Returns `len(result) >= 64`

### `orderhub_handle_odata(has_pg: bool, pcfg: ext/postgres/client::PgConfig, method: bytes, path: bytes, raw_query: bytes, playground_enabled: bool) -> bytes`
Handles `/odata`, `/odata/$metadata`, `/odata/playground`, and `/odata/Orders?$...`, returning a
`std/http/server` response envelope or `""` if `path` is not an OData route.
- Unchecked: `executes parameterized PostgreSQL or offline in-memory OData v4 QueryPlan`
