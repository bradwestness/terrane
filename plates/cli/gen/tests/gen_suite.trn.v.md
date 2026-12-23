# cli/gen/tests/gen_suite

Unit tests for the `terrane gen` hub-and-spoke boundary codegen substrate (`cli/gen/ir`,
`cli/gen/emit`, `cli/gen/sql_spoke`, and `cli/gen/openapi_spoke`), verifying SQL and OpenAPI
lowering to canonical `BDY1` Boundary IR, deterministic Plate bundle emission, and BLAKE3 drift
lockfile verification.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `cli/gen` (allow: `alloc`)

## Limits
- Wasm size: <= 96 KB
- Memory: <= 2 MB
- Fuel: <= 10,000,000
- Overflow: checked

## Tests

### `test_sql_spoke_and_hub_emit() -> bool`
Verifies `sql_spoke` lowering across dialects, read-only SQL rejection, deterministic `BDY1`
emission into an 8-file Plate bundle, and `verify_drift_lock`.

### `test_openapi_spoke_and_hub_emit() -> bool`
Verifies `openapi_spoke` JSON parsing, URL scheme validation, `components.schemas` + `paths`
lowering to `BDY1`, and deterministic client Plate bundle emission.
