# std/http/tests/client_wire_suite

Native Terrane unit tests for `std/http/client_wire` (URL parsing, HTTP/1.1 request
formatting, response-head parsing, smuggling defenses, redirect resolution, and TLS spec encoding).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/http` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 512 KB
- Fuel: <= 300,000
- Overflow: checked

## Tests

### `test_url_and_request_format() -> bool`

Verifies `parse_url` (schemes, default/explicit ports, query/fragment handling, rejections),
`format_http_request` (keep-alive/close, custom headers, CRLF/forbidden header filtering),
and `build_tls_spec`.

### `test_response_head_and_redirects() -> bool`

Verifies `parse_response_head` (HTTP/1.1 & HTTP/1.0 keep-alive, Content-Length, chunked,
204 no-body, smuggling conflict rejection) and `resolve_redirect_url`.
