# cli/gen/openapi_spoke

OpenAPI 3.x / REST flavor spoke for `terrane gen client --openapi`. Parses OpenAPI 3.0/3.1 JSON
via `std/json/parser`, validates pinned server URLs (`https://`/`http://`), extracts
`components.schemas` records with bounds and `paths` operations/parameters, and lowers directly
into canonical `BDY1` Boundary IR (`cli/gen/ir`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/cel` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 2 MB
- Fuel: <= 10,000,000
- Overflow: checked

## Behavior

### `parse_openapi_to_ir(openapi_json: bytes, plate_name: bytes) -> bytes`
Parses an OpenAPI 3.x JSON specification into `[0x00][BDY1_ir...]` or `[0x01][err_msg]`.
Rejects invalid JSON, non-OpenAPI-3.x documents, and unsafe server URL schemes.
- Returns `len(result) >= 1`

| openapi_json | plate_name | returns |
| --- | --- | --- |
| "{}" | "pet_api" | "\x01missing or unsupported OpenAPI 3.x 'openapi' version" |
| "{\"openapi\":\"3.1.0\",\"servers\":[{\"url\":\"javascript:alert(1)\"}]}" | "pet_api" | "\x01unsafe OpenAPI server URL scheme (expected https:// or http://)" |
| "{\"openapi\":\"3.1.0\",\"components\":{\"schemas\":{\"Pet\":{\"type\":\"object\",\"properties\":{\"id\":{\"type\":\"integer\"}},\"x-kubernetes-validations\":[{\"rule\":\"self.id >=\"}]}}}}" | "pet_api" | "\x01invalid CEL rule in x-kubernetes-validations" |
