# cli/gen/tests/gen_suite

Unit tests for the `terrane gen` hub-and-spoke boundary codegen substrate (`cli/gen/ir`,
`cli/gen/emit`, `cli/gen/sql`, and `cli/gen/openapi`), verifying SQL and OpenAPI
lowering to canonical `BDY1` Boundary IR, deterministic Plate bundle emission, and BLAKE3 drift
lockfile verification.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `cli/gen` (allow: `alloc`)

## Limits
- Wasm size: <= 160 KB
- Memory: <= 2 MB
- Fuel: <= 10,000,000
- Overflow: checked

## Tests

### `test_sql_and_emit() -> bool`
Verifies `sql` lowering across dialects, read-only SQL rejection, deterministic `BDY1`
emission into an 8-file Plate bundle, and `verify_drift_lock`.

### `test_openapi_and_emit() -> bool`
Verifies `openapi` JSON parsing, URL scheme validation, `components.schemas` + `paths`
lowering to `BDY1`, and deterministic client Plate bundle emission.

### `test_proto_graphql_and_schema_generators() -> bool`
Verifies `proto` (including `buf.validate` CEL lowering & duplicate field rejection),
`graphql` (SDL + operations + unclosed block rejection), and `schema` (JSON Schema,
Avro, and XSD/WSDL + XXE rejection) lowering through the shared `BDY1` hub emitter.
