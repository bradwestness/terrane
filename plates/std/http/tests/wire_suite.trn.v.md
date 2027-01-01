# std/http/tests/wire_suite

Native Terrane unit tests for `std/http/wire` covering HTTP/1.1 and HTTP/1.0 keep-alive semantics,
`Content-Length` and `Transfer-Encoding: chunked` parsing, request-smuggling rejection, RFC 9112
chunked body decoding (including chunk extensions and pipelined tail bytes), and HTTP/1.1 response
serialization (`format_http_response` and `format_chunked_response`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/http` (allow: `alloc`)

## Limits
- Wasm size: <= 40 KB
- Memory: <= 512 KB
- Fuel: <= 1,000,000
- Overflow: checked

## Tests

### `test_parse_request_head_and_smuggling() -> bool`

Exercises HTTP/1.1 keep-alive defaults, HTTP/1.0 close/keep-alive, header normalization, `Content-Length` / `413`, `Transfer-Encoding: chunked`, and conflicting `Transfer-Encoding` + `Content-Length` rejection.

### `test_chunked_decode_and_response_format() -> bool`

Exercises multi-chunk RFC 9112 decoding (with extensions, trailers, incomplete/malformed detection, and pipelined leftover bytes) plus `format_http_response` and `format_chunked_response`.

### `test_http_date_and_dated_response() -> bool`

Verifies RFC 7231 IMF-fixdate formatting (`format_http_date` across epoch, leap day 2024-02-29, and 2026-12-20) plus `format_http_response_dated` and `push_fast_response` (`Server` + `Date` headers).

### `test_parse_request_span_and_slice_response() -> bool`

Exercises zero-allocation `parse_request_span_at` across pipelined HTTP/1.1 requests, query-string splitting, `Connection: close`, HTTP/1.0, `Content-Length :` smuggling, missing/duplicate `Host`, chunked POSTs & request-line-shaped chunk extensions, incomplete buffers, and zero-copy `push_fast_response_slice`.

### `test_fuzz_fast_vs_strict_parser() -> bool`

Deterministically fuzzes `parse_request_span_at` (fast parser) against `parse_request_head` + `decode_chunked_body` (strict parser) across valid, chunked, pipelined, truncated, and adversarial mutated HTTP/1.1 & HTTP/1.0 inputs, asserting exact status, keep-alive, chunked, method/target, and consumed-byte parity.

### `test_response_templates() -> bool`

Verifies pre-rendered static response templates (`build_static_response`, `build_response_prefix`, `update_template_date`, and `write_templated_response`) produce byte-identical HTTP/1.1 responses to `push_fast_response` before and after in-place Date updates.

### `test_wave1c_http11_hardening() -> bool`

Verifies Wave 1C HTTP/1.1 security hardening: strict CRLF request parsing (rejecting bare LF smuggling), bare CR rejection before `;` chunk extensions, CRLF response-splitting prevention in response formatters & `std/http/server::response`, and header lookup beyond 64 headers (`find_header_slice` up to 128 headers).
