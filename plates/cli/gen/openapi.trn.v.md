# cli/gen/openapi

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

### `sanitize_ident(raw: bytes) -> bytes`
Sanitizes an external schema identifier into a valid Terrane snake/camel identifier.
- Returns `len(result) >= 1`

| raw | returns |
| --- | --- |
| "user-name" | "user_name" |
| "123a" | "_123a" |

### `validate_schema_cel_rules(j: bytes, ss: int, se: int) -> bool`
Validates all `x-kubernetes-validations` and `x-cel-validations` CEL rules on JSON Schema slice `j[ss..se)`.
- Given `0 <= ss and ss <= se and se <= len(j)`

| j | ss | se | returns |
| --- | --- | --- | --- |
| "{\"x-cel-validations\":[{\"rule\":\"self.id >= 1\"}]}" | 0 | 47 | true |
| "{\"x-cel-validations\":[{\"rule\":\"self.id >=\"}]}" | 0 | 45 | false |

### `parse_schema_record(j: bytes, ir_in: bytes, raw_name: bytes, ss: int, se: int) -> bytes`
Lowers one JSON Schema object `j[ss..se)` (including `properties`, `required`, numeric/string bounds, and CEL validations) into a `BDY1` `TAG_RECORD`.
- Given `0 <= ss and ss <= se and se <= len(j)`
- Unchecked: `internal JSON Schema record helper shared with schema`

### `next_obj_entry(b: bytes, pos: int, end: int, sp: buf) -> int`
Advances one JSON object member in `b[pos..end)`, writing `[key_s, key_e, val_s, val_e]` to `sp[0..4]`.
- Given `0 <= pos and pos <= end and end <= len(b) and len(sp) >= 4`
- Returns `-1 <= result <= end`
- Unchecked: `internal JSON object cursor shared with schema`
