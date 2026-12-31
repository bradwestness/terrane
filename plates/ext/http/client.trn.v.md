# ext/http/client

Opinionated, middleware-configured HTTP/HTTPS JSON & REST client built on `std/http/fetch`,
`ext/http/middleware`, and `ext/resilience/{backoff,breaker}`. Supports base URLs, default
`User-Agent`, Bearer auth, opt-in outbound request compression, transparent `gzip`/`deflate`/`zstd`
response decompression under Z3-proved bomb ceilings, `Retry-After`-aware full-jitter backoff,
and optional Circuit Breaker fail-fast protection.

## Permissions
- Only: `alloc, clock, rng, fs, net`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/time` (allow: `clock`)
- `std/net` (allow: `alloc, fs, net`)
- `std/http` (allow: `alloc, clock, fs, net`)
- `ext/resilience` (allow: `alloc, clock, rng`)
- `ext/tls` (allow: `alloc, clock, fs, net, rng`)

## Limits
- Wasm size: <= 320 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Guidance
- Pure `net` outbound HTTP/1.1 + HTTP/2 (ALPN `"h2"`) + TLS 1.3 client; do NOT grant the legacy `http` host capability when importing `ext/http/client`.
- Chain `client_new` -> `client_with_timeouts` -> `client_with_bearer` / `client_with_retry` / `client_with_http2` / `client_with_ca_pem` / `client_with_mtls`, and wrap unreliable upstreams with `client_send_with_breaker`.

## Behavior

### `client_new(base_url: bytes) -> HttpClient`

Creates an `HttpClient` anchored at `base_url` with production defaults (`max_attempts = 3`,
`base_backoff_ms = 150`, `max_backoff_ms = 5000`, `connect_timeout_ms = 5000`,
`io_timeout_ms = 15000`, `auto_decompress = true`, `max_decompress_bytes = 4194304`,
`user_agent = "terrane-http/0.1"`).

### `client_with_timeouts(c: HttpClient, connect_ms: int, io_ms: int) -> HttpClient`

Returns a copy of `c` with per-operation TCP connect (`connect_ms`) and socket read/write
(`io_ms`) deadlines clamped to `[0, 600000]` ms (`0` disables the deadline).

### `client_with_bearer(c: HttpClient, token: bytes) -> HttpClient`

Returns a copy of `c` attaching `Authorization: Bearer <token>` to outbound requests.

### `client_with_user_agent(c: HttpClient, ua: bytes) -> HttpClient`

Returns a copy of `c` with custom `User-Agent` header value `ua`.

### `client_with_retry(c: HttpClient, max_attempts: int, base_ms: int, max_ms: int, retry_500: bool) -> HttpClient`

Returns a copy of `c` with clamped retry configuration (`max_attempts` in `1..=8`, `base_ms` in
`1..=60000`, `max_ms` in `base_ms..=300000`).

### `client_with_request_compression(c: HttpClient, enc_code: int) -> HttpClient`

Returns a copy of `c` enabling outbound request-body compression (`ENC_IDENTITY`, `ENC_DEFLATE`,
`ENC_GZIP`, or `ENC_ZSTD`).

### `client_with_max_decompress(c: HttpClient, max_bytes: int) -> HttpClient`

Returns a copy of `c` with response decompression cap clamped to `[4096, 67108864]`.

### `client_with_ca_pem(c: HttpClient, ca_pem: bytes) -> HttpClient`

Returns a copy of `c` verifying native TLS 1.3 HTTPS server certificates against custom PEM root
CA bundle `ca_pem` instead of the host OS trust store.

### `client_with_mtls(c: HttpClient, cert_pem: bytes, key_pem: bytes) -> HttpClient`

Returns a copy of `c` presenting PEM client certificate chain `cert_pem` and PKCS#8 Ed25519
private key `key_pem` for mutual TLS (mTLS) HTTPS servers.

### `client_with_http2(c: HttpClient, enable_h2: bool) -> HttpClient`

Returns a copy of `c` enabling (default `true`) or disabling automatic HTTP/2 ALPN `"h2,http/1.1"`
negotiation on `https://` requests (falling back seamlessly to HTTP/1.1 on the same TLS 1.3
connection when the peer negotiates `"http/1.1"`).

### `client_resolve_url(base_url: bytes, path_or_url: bytes) -> bytes`

Returns `path_or_url` unchanged if it already starts with `http://` or `https://`; otherwise joins
`base_url` and `path_or_url` with a single `/` separator.

| base_url | path_or_url | returns |
| --- | --- | --- |
| "https://api.example.com" | "/v1/items" | "https://api.example.com/v1/items" |
| "https://api.example.com/" | "/v1/items" | "https://api.example.com/v1/items" |
| "https://api.example.com" | "v1/items" | "https://api.example.com/v1/items" |
| "https://api.example.com" | "https://other.test/x" | "https://other.test/x" |

### `client_send(c: HttpClient, method: bytes, path_or_url: bytes, req_headers: bytes, body: bytes) -> ClientResult`

Executes an HTTP/HTTPS request through the configured client middleware pipeline: URL resolution,
default/auth/compression headers, optional request-body compression, validated redirect following,
`Retry-After`-aware full-jitter retry loop, and bomb-capped response decompression.

### `client_send_with_breaker(c: HttpClient, cb: ext/resilience/breaker::CircuitBreaker, method: bytes, path_or_url: bytes, req_headers: bytes, body: bytes) -> ClientResult`

Guards `client_send` with a `CircuitBreaker`, failing fast with `status == 503` when the circuit is
open and recording success/failure transitions automatically.

### `client_get(c: HttpClient, path_or_url: bytes) -> ClientResult`

Convenience `GET` helper calling `client_send(c, "GET", path_or_url, "", "")`.

### `client_get_json(c: HttpClient, path_or_url: bytes) -> ClientResult`

Executes `GET` with `Accept: application/json`, decompresses the response, and validates RFC 8259
JSON syntax via `std/json/parser::validate`.

### `client_post_json(c: HttpClient, path_or_url: bytes, json_body: bytes) -> ClientResult`

Executes `POST` with `Content-Type: application/json` and `Accept: application/json`.

### `url_with_query(base_url: bytes, key: bytes, value: bytes) -> bytes`

Appends a URL-encoded `key=value` query parameter to `base_url` using `?` or `&`.

- Returns `len(result) >= len(base_url)`

| base_url | key | value | returns |
| --- | --- | --- | --- |
| "https://api.test/items" | "q" | "a b" | "https://api.test/items?q=a%20b" |
| "https://api.test/items?page=1" | "tag" | "go" | "https://api.test/items?page=1&tag=go" |

### `url_with_query_int(base_url: bytes, key: bytes, value: int) -> bytes`

Appends a decimal integer query parameter `key=<value>` to `base_url`.

- Returns `len(result) >= len(base_url)`

| base_url | key | value | returns |
| --- | --- | --- | --- |
| "/search" | "limit" | 25 | "/search?limit=25" |

### `multipart_new(boundary: bytes) -> MultipartForm`

Starts an RFC 7578 `multipart/form-data` payload builder using `boundary` (defaulting to
`"----TerraneBoundary7MA4YWxk"` when empty).

- Returns `len(result.boundary) >= 1`

### `multipart_add_field(mf: MultipartForm, name: bytes, value: bytes) -> MultipartForm`

Appends a text form field part to `mf` (stripping quotes/CR/LF from `name`).

- Returns `len(result.boundary) >= 1`

### `multipart_add_file(mf: MultipartForm, name: bytes, filename: bytes, content_type: bytes, data: bytes) -> MultipartForm`

Appends a binary file upload part to `mf` with `Content-Disposition` filename and `Content-Type`
(defaulting to `"application/octet-stream"`).

- Returns `len(result.boundary) >= 1`

### `multipart_content_type(mf: MultipartForm) -> bytes`

Returns `"multipart/form-data; boundary=<boundary>"` for the outbound HTTP `Content-Type` header.

- Returns `len(result) >= 31`

### `multipart_finish(mf: MultipartForm) -> bytes`

Returns the finalized multipart request body terminated by `--<boundary>--\r\n`.

- Returns `len(result) >= 6`

### `client_post_multipart(c: HttpClient, path_or_url: bytes, mf: MultipartForm) -> ClientResult`

Executes `POST` with `mf`'s `multipart/form-data; boundary=...` header and finalized body.

- Unchecked: `performs live HTTP multipart POST via client_send`

### `cookie_jar_new() -> CookieJar`

Creates an empty bounded HTTP `CookieJar` (up to `64` name=value cookies).

- Returns `result.count == 0`

### `cookie_jar_set(jar: CookieJar, name: bytes, value: bytes) -> CookieJar`

Inserts or updates cookie `name=value` in `jar` (rejecting empty names and stripping CR/LF/`;`).

- Returns `result.count >= 0 and result.count <= 64`

### `cookie_jar_get(jar: CookieJar, name: bytes) -> bytes`

Returns the stored value for cookie `name` in `jar`, or `""` if absent.

- Returns `len(result) >= 0`
- Unchecked: `searches CookieJar entries; verified in http_v1_2_suite`

### `cookie_jar_store_from_headers(jar: CookieJar, resp_headers: bytes) -> CookieJar`

Parses every `Set-Cookie: name=value; ...` header line in `resp_headers` (case-insensitive) and
stores the updated cookie pairs in `jar`.

- Returns `result.count >= 0 and result.count <= 64`

### `cookie_jar_header(jar: CookieJar) -> bytes`

Formats all cookies in `jar` as `"name1=val1; name2=val2"` for the HTTP `Cookie` request header.

- Returns `len(result) >= 0`
- Unchecked: `formats CookieJar entries; verified in http_v1_2_suite`

### `client_send_with_cookies(c: HttpClient, jar: CookieJar, method: bytes, path_or_url: bytes, req_headers: bytes, body: bytes) -> ClientResult`

Attaches `Cookie: <cookie_jar_header(jar)>` to outbound `req_headers` and executes `client_send`.

- Unchecked: `performs live HTTP request with Cookie header via client_send`
