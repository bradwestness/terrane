# std/json/tests/json_suite

Comprehensive native Terrane test suite exercising `std/json/builder` and `std/json/parser`
together: structured JSON building, full roundtrip validation & extraction, all 32 ASCII
control bytes, exact 64/65-level nesting cap, RFC 8259 syntax rejections, and lone-surrogate
handling.

## Permissions
- Only: `alloc`

## Dependencies
- `std/json` (allow: `alloc`)

## Limits
- Wasm size: <= 48 KB
- Fuel: <= 1,500,000
- Overflow: checked

## Tests

### `order_fuzz(order_id: int, status: bytes, paid: bool) -> bytes`

Serializes a sample order JSON object `{"id":<order_id>,"status":"<status>","paid":<paid>,"tags":["v1",200]}` via `JsonBuilder`.

- Given `len(status) <= 128`
- Returns `len(result) >= 1`

| order_id | status | paid | returns |
| --- | --- | --- | --- |
| 42 | "captured" | true | "{\"id\":42,\"status\":\"captured\",\"paid\":true,\"tags\":[\"v1\",200]}" |
| 0 | "a\"b" | false | "{\"id\":0,\"status\":\"a\\\"b\",\"paid\":false,\"tags\":[\"v1\",200]}" |

#### Fuzz (25 runs, `id`: int(-1000..=1000), `s`: ascii(0..=24))
- `len(order_fuzz(id, s, true)) >= len(s) + 35`

### `test_builder_parser_roundtrip() -> bool`

Builds a complex nested JSON payload using every `JsonBuilder` export and validates and extracts every field with `std/json/parser`.

### `test_control_bytes_roundtrip() -> bool`

Escapes all 32 ASCII control bytes (`0x00..=0x1F`) via `JsonBuilder` and verifies lossless unescaping via `std/json/parser::get_string_or`.

### `test_nesting_depth_64_cap() -> bool`

Verifies that 64-level nested arrays and objects pass `validate` while 65-level nested arrays and objects are rejected.

### `test_rfc8259_rejections_and_surrogates() -> bool`

Verifies strict RFC 8259 rejections (raw control bytes, `-01`, `.5`, `1e`, `1e-`, malformed `\u` escapes, missing/trailing commas) and lone-surrogate rejection in `unescape_string`.

### `test_builder_depth_framing() -> bool`

Builds nested JSON objects and arrays while Z3 statically proves exact nesting depth framing (`depth == 0 -> 1 -> 2 -> 1 -> 0`) via `old(b.depth)` postconditions.
