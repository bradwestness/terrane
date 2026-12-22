# ext/http/tests/http_ext_suite

Native Terrane unit tests for `ext/http/middleware` covering negotiated `zstd`/`gzip`/`deflate`
response compression with `with_body` custom-header preservation, security headers, CORS &
preflight, constant-time Bearer auth, bomb-capped decompression, and `dev_boot_response`.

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

### `test_middleware_compression_security_cors_and_auth() -> bool`

Verifies end-to-end `apply_server_middleware` across `zstd`, `gzip`, and `deflate` with custom
`X-Cache` header preservation, roundtrip `decompress_http_body`, security & CORS headers,
preflight `204`, and constant-time Bearer token validation.

### `test_composable_closure_middleware_pipeline() -> bool`

Verifies higher-order closure composition with `wrap_server_mw`, `wrap_bearer_auth`, and
`chain_middleware`: CORS `OPTIONS` preflight short-circuiting, `401` Bearer auth rejection, and
nested custom middleware + downstream handler execution.
