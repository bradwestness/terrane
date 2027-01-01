# ext/http/tests/http_v1_2_suite

Native test suite for `ext/http/middleware` rate-limiting (`429 Too Many Requests`, `Retry-After`,
`X-RateLimit-*`, `X-Forwarded-For`) and `ext/http/client` QoL (`url_with_query`, `MultipartForm`,
and `CookieJar`).

## Permissions
- Only: `alloc`

## Dependencies
- `std` (allow: `alloc`)
- `ext/resilience` (allow: `alloc`)
- `ext/http` (allow: `alloc`)

## Tests

### `test_http_rate_limit_middleware_429_and_headers() -> bool`
Verifies `check_http_rate_limit` annotates allowed responses with `X-RateLimit-*` headers and rejects over-limit clients with `429`, `Retry-After`, and `X-RateLimit-Remaining: 0`.

### `test_http_client_query_multipart_and_cookie_jar() -> bool`
Verifies `url_with_query` / `url_with_query_int`, `MultipartForm` field + file encoding, and `CookieJar` `Set-Cookie` parsing, overwrite, and `Cookie:` header formatting.

### `test_wave1c_mw_and_multipart_hardening() -> bool`
Verifies Wave 1C hardening: `extract_rate_limit_key` uses the rightmost proxy-appended XFF hop, `server_mw_with_cors` rejects CRLF-injected origins, and `MultipartForm` rotates its boundary when a field value embeds the boundary string.
