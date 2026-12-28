# cli/gen/tests/api_suite

Unit tests for `cli/gen/api` verifying declarative `## GraphQL` & `## OData` spec-section parsing,
`gen_graphql_bundle`, `gen_odata_bundle`, BLAKE3 drift-lock checking (`gen_check_api_lock`), and
OpenAPI 3.1 -> `.http` companion generation (`gen_http_companion_from_openapi`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `cli/gen` (allow: `alloc`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Overflow: checked

## Tests

### `test_gen_graphql_odata_and_drift_lock() -> bool`
Verifies `gen_graphql_bundle`, `gen_odata_bundle`, `gen_check_api_lock` (pass on match, fail on
drift), and `gen_http_companion_from_openapi`.
