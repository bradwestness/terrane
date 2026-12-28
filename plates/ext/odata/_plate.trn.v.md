# ext/odata

First-class, Z3-verified OData v4 API Plate (`Only: alloc`): OData v4 `$filter` -> canonical `CEL1`
translator (`odata_filter_to_cel`), `$select`/`$filter`/`$orderby`/`$top`/`$skip`/`$count`/`$expand`
lowering directly into `ext/query/plan::QueryPlan` (`parse_odata_query` — never `SELECT *`),
OData v4 Service Document & CSDL XML `$metadata` emitter (`ext/odata/metadata`), env-gated
zero-CDN OData Query Builder & `$metadata` Explorer (`ext/odata/playground`), and `std/http/server`
envelope route helpers (`ext/odata/http`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/cel` (allow: `alloc`)
- `std/text` (allow: `alloc`)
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
