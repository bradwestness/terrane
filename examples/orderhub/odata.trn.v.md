# orderhub/odata

First-class OData v4 read/write & RLS endpoint for `examples/orderhub` built on
`ext/odata/{core,metadata,http}` and `ext/query/{plan,auth,mutate}`. Serves the OData v4 Service
Document (`GET /odata`), CSDL XML contract (`GET /odata/$metadata` matching `metadata.csdl.xml`),
env-gated zero-CDN OData Query Builder (`GET /odata/playground`, disabled fail-closed unless
`ORDERHUB_PLAYGROUND=1`), column-projected + tenant-RLS-scoped `GET /odata/Orders?$...`, and
CEL-authorized `POST /odata/Orders`, `PATCH /odata/Orders('<order_id>')`, and
`DELETE /odata/Orders('<order_id>')` mutations.

## Permissions
- Only: `alloc, clock, fs, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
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

### `orderhub_handle_odata(has_pg: bool, pcfg: ext/postgres/client::PgConfig, method: bytes, path: bytes, raw_query: bytes, body: bytes, role: bytes, buyer_tenant: bytes, playground_enabled: bool) -> bytes`
Handles `/odata`, `/odata/$metadata`, `/odata/playground`, `GET`/`POST /odata/Orders`, and
`PATCH`/`DELETE /odata/Orders('<order_id>')` with tenant RLS pushdown and operation-level CEL
authorization, returning a `std/http/server` response envelope or `""` if not an OData route.
- Unchecked: `executes parameterized PostgreSQL or offline in-memory OData v4 QueryPlan/MutationPlan`
