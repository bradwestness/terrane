# ext/http/middleware

Pure-allocation (`Only: alloc`) pluggable HTTP middleware transforms for both servers and clients:
negotiated `zstd > gzip > deflate` compression, bomb-capped decompression, security headers,
CORS + preflight, constant-time Bearer token authentication, and access log formatting.

## Constants
- `MW_NONE = 0`
- `MW_SECURITY_HEADERS = 1`
- `MW_COMPRESS_STD = 2`
- `MW_CORS = 4`
- `MW_DEFAULT_SERVER = 3`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/compress` (allow: `alloc`)
- `std/http` (allow: `alloc`)
- `ext/resilience` (allow: `alloc`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Guidance
- Pure `Only: alloc` middleware for `std/http/server` response envelopes (security headers, negotiated `zstd`/`gzip`/`deflate`, CORS, Bearer auth).
- When running on `ext/http/app`, prefer zero-alloc `ext/http/app::res_header` / `res_send_jb_auto_gzip` on hot paths; if bridging envelopes into `apply_server_middleware`, pass `ext/http/app::req_headers_bytes(req)` and emit via `res_send_envelope`.

## Behavior

### `server_mw_new(flags: int) -> ServerMiddleware`

Creates a `ServerMiddleware` pipeline enabled for bitmask `flags` (`MW_SECURITY_HEADERS`,
`MW_COMPRESS_STD`, `MW_CORS`), with default `min_compress_bytes = 256`, `allow_enc_mask = 11`
(`zstd > gzip > deflate`), and `cors_origin = "*"`.

### `server_mw_with_cors(mw: ServerMiddleware, origin: bytes) -> ServerMiddleware`

Returns a copy of `mw` with `MW_CORS` enabled and `Access-Control-Allow-Origin` set to `origin`.

### `server_mw_with_min_compress(mw: ServerMiddleware, min_bytes: int) -> ServerMiddleware`

Returns a copy of `mw` with the minimum response body size threshold clamped to `[0, 1048576]`.

### `req_bearer_token(headers: bytes) -> bytes`

Extracts the trimmed token from an `Authorization: Bearer <token>` request header (case-insensitive
`Bearer ` prefix), or returns empty bytes if absent or not a Bearer scheme.

| headers | returns |
| --- | --- |
| "authorization: Bearer sec_123\n" | "sec_123" |
| "authorization: bearer   tok-abc \n" | "tok-abc" |
| "authorization: Basic dXNlcjpwYXNz\n" | "" |
| "host: localhost\n" | "" |

### `check_bearer_auth(headers: bytes, expected_token: bytes) -> bool`

Performs constant-time comparison of the request's Bearer token against `expected_token`, returning
`false` whenever `expected_token` is empty or does not match byte-for-byte.

| headers | expected_token | returns |
| --- | --- | --- |
| "authorization: Bearer s3cr3t\n" | "s3cr3t" | true |
| "authorization: Bearer wrong\n" | "s3cr3t" | false |
| "authorization: Bearer \n" | "" | false |

### `cors_preflight_response(mw: ServerMiddleware) -> bytes`

Returns a `204 No Content` CORS preflight response with `Access-Control-Allow-Origin`,
`Access-Control-Allow-Methods`, `Access-Control-Allow-Headers`, and `Access-Control-Max-Age`.

- Returns `len(result) >= 8`

### `compress_http_body(raw: bytes, enc_code: int) -> bytes`

Compresses `raw` using `ENC_ZSTD` (`4`), `ENC_GZIP` (`2`), or `ENC_DEFLATE` (`1`, RFC 1950 zlib),
returning empty bytes if encoding is unsupported or compression does not reduce size.

### `decompress_http_body(raw: bytes, content_encoding: bytes, max_bytes: int, max_ratio: int) -> DecodedBody`

Parses `content_encoding` and transparently decodes `identity`, `gzip`, `deflate` (RFC 1950 zlib
with raw RFC 1951 fallback), or `zstd` under a Z3-proved `std/http/encoding::compute_bomb_limit`
ceiling.

### `apply_server_middleware(mw: ServerMiddleware, req_headers: bytes, resp_env: bytes) -> bytes`

Applies all enabled transforms in `mw` to response envelope `resp_env`: negotiated response
compression (`with_body` + `Content-Encoding` + `Vary: Accept-Encoding`, preserving all existing
custom headers), standard security headers, and CORS headers.

- Returns `len(result) >= 8`

### `format_access_log(method: bytes, target: bytes, status: int, duration_ms: int) -> bytes`

Formats a concise access log line `"<METHOD> <target> <status> <duration_ms>ms"`.

| method | target | status | duration_ms | returns |
| --- | --- | --- | --- | --- |
| "GET" | "/health" | 200 | 3 | "GET /health 200 3ms" |
| "POST" | "/api/items" | 201 | 14 | "POST /api/items 201 14ms" |

### `chain_middleware(mw: HttpMiddleware, next: HttpHandler) -> HttpHandler`

Composes a higher-order `HttpMiddleware` around `next`, returning a new `HttpHandler` closure that
invokes `mw(method, target, req_headers, req_body, next)`.

### `wrap_server_mw(mw: ServerMiddleware, next: HttpHandler) -> HttpHandler`

Wraps `next` in a `ServerMiddleware` closure that short-circuits `OPTIONS` CORS preflight requests
when `MW_CORS` is enabled and applies `apply_server_middleware` to all downstream responses.

### `wrap_bearer_auth(expected_token: bytes, next: HttpHandler) -> HttpHandler`

Wraps `next` in constant-time Bearer token authentication, short-circuiting unauthorized requests
with a `401 Unauthorized` JSON response without invoking `next`.

### `extract_rate_limit_key(req_headers: bytes, fallback_ip: bytes, trust_proxy: bool) -> bytes`

Extracts a rate-limiting client key from `X-Forwarded-For` (rightmost proxy-appended hop,
preventing client-forged leftmost IP spoofing) or `X-Real-IP` when
`trust_proxy == true`, otherwise returning `fallback_ip` (or `"anonymous"` if empty).

- Returns `len(result) >= 1`

| req_headers | fallback_ip | trust_proxy | returns |
| --- | --- | --- | --- |
| "x-forwarded-for: 203.0.113.7, 10.0.0.1\n" | "127.0.0.1" | true | "10.0.0.1" |
| "x-forwarded-for: 203.0.113.7\n" | "127.0.0.1" | false | "127.0.0.1" |
| "" | "" | false | "anonymous" |

### `rate_limit_response_429(limit: int, reset_sec: int, retry_after_sec: int) -> bytes`

Builds a `429 Too Many Requests` JSON response envelope carrying `Retry-After`,
`X-RateLimit-Limit`, `X-RateLimit-Remaining: 0`, and `X-RateLimit-Reset` headers.

- Returns `len(result) >= 8`

### `apply_rate_limit_headers(resp_env: bytes, limit: int, remaining: int, reset_sec: int) -> bytes`

Attaches `X-RateLimit-Limit`, `X-RateLimit-Remaining`, and `X-RateLimit-Reset` headers onto
response envelope `resp_env`.

- Returns `len(result) >= 8`

### `check_http_rate_limit(lim: ext/resilience/bulkhead::SlidingWindowLimiter, req_headers: bytes, fallback_ip: bytes, trust_proxy: bool, now_ms: int, next_resp: bytes) -> bytes`

Evaluates `lim` against the extracted client IP key at `now_ms`. When allowed, annotates
`next_resp` with `X-RateLimit-Limit`, `X-RateLimit-Remaining`, and `X-RateLimit-Reset`; when
exceeded, returns `429 Too Many Requests` with `Retry-After` and `X-RateLimit-*` headers.

- Returns `len(result) >= 8`
