# ext/http/tests/app_suite

Native Terrane unit tests for `ext/http/app` zero-copy `Request` slice accessors, query parameter
parsers, header token negotiation, and chunked/Content-Length body decoding.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/http` (allow: `alloc`)
- `ext/http` (allow: `alloc`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Tests

### `test_request_zero_copy_routing_and_query() -> bool`

Verifies `req_method_is`, `req_path_is`, `req_is`, `req_path_starts_with`, `req_method_bytes`,
`req_path_bytes`, `req_path_suffix`, `req_is_keep_alive`, `req_has_query`, `req_query_i64`, and
`req_query_span` directly over raw HTTP/1.1 wire bytes parsed with `std/http/wire::parse_request_span_at`.

### `test_request_headers_encoding_and_chunked_body() -> bool`

Verifies `req_header_span`, `req_header_bytes`, `req_accepts_encoding`, `req_is_chunked`,
`req_body_off`, `req_body_len`, and `req_body_decoded` for both `Content-Length` and
`Transfer-Encoding: chunked` requests.

### `test_pending_queue_wrap_and_clear() -> bool`

Verifies `ext/http/server::PendingQueue` FIFO push/pop ordering, ring wrap-around, full/empty
boundary rejection, and `pending_queue_clear` reset semantics.
