# ext/odata/tests/odata_suite

Unit tests for `ext/odata/{core,metadata,playground,http}` verifying OData v4 `$filter` -> `CEL1`
translation, `$select`/`$filter`/`$orderby`/`$top`/`$skip`/`$count` lowering into column-projected
dialect-safe SQL (zero `SELECT *`), CSDL XML `$metadata` generation & validation, Service
Document JSON, and fail-closed Playground routing.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/http` (allow: `alloc`)
- `ext/sql` (allow: `alloc`)
- `ext/query` (allow: `alloc`)
- `ext/odata` (allow: `alloc`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Overflow: checked

## Tests

### `test_odata_filter_lowering_and_sql_projection() -> bool`
Verifies OData v4 `$filter` translation (`eq`/`ge`/`and`/`startswith`/`contains`/`''` escaping),
`parse_odata_query` -> `plan_to_sql` column projection (zero `SELECT *`), and fail-closed rejection
of malformed `$filter` and undeclared `$select` columns.

### `test_odata_metadata_envelopes_and_playground() -> bool`
Verifies CSDL XML `$metadata` emission + validation, OData v4 Service Document + Collection JSON
with `@odata.count`, and fail-closed Playground HTTP routing.

### `test_odata_entity_keys_writes_and_rls() -> bool`
Verifies OData v4 entity-key path parsing (`/odata/Orders('PO-1')`, `/odata/Notes(42)`),
`odata_key_filter_cel`, RLS pushdown, and parameterized `PATCH`/`DELETE` SQL compilation.
