# std/http/tests/server_suite

Native Terrane test suite exercising `std/http/server` response encoding/decoding roundtrips,
JSON error escaping, and path/query matching.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/http` (allow: `alloc`)

## Limits
- Wasm size: <= 24 KB
- Fuel: <= 200,000
- Overflow: checked

## Tests

### `test_response_envelope_roundtrip() -> bool`

Encodes `ok_json`, `created_json`, `no_content`, `text_response`, `bad_request`, `not_found`, and `conflict`, then verifies `response_status`, `response_content_type`, and `response_body`.

### `test_html_headers_and_form_roundtrip() -> bool`

Exercises `ok_html`, `see_other`, `with_header` (multiple custom headers plus CRLF/framing injection rejection), `response_header`, `header_value`, and `form_param`.
