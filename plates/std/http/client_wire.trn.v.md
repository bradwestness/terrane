# std/http/client_wire

Pure Z3-verified HTTP/1.1 client wire codec (`parse_url`, `format_http_request`,
`parse_response_head`, `resolve_redirect_url`, `is_redirect_status`, `is_retryable_status`,
`build_tls_spec`) supporting strict `http://`/`https://` URL parsing, RFC 9112 request
formatting, response-head parsing with smuggling defenses, redirect resolution, and
capability-confined `http.tls_fetch` specification encoding.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Topology
```mermaid
flowchart LR
    client_wire["std/http/client_wire"] -->|pure| std_core["std/core"]
    client_wire -->|alloc| std_alloc["std/alloc"]
```

## Limits
- Wasm size: <= 16 KB
- Memory: <= 512 KB
- Fuel: <= 250,000
- Overflow: checked

## Behavior

### `parse_url(url: bytes) -> ParsedUrl`

Parses an `http://` or `https://` URL (up to 2048 bytes, including RFC 3986 bracketed IPv6
literals such as `http://[::1]:8080/path`) into `ParsedUrl { ok, is_https, port, host, target }`
(storing bare IPv6 host without brackets in `host`). Rejects unsupported schemes (`file://`,
`ftp://`, etc.), embedded credentials (`@`), control/whitespace characters, invalid hostnames,
and out-of-range ports (`not 1..=65535`). Strips `#fragment` and normalizes empty targets to `"/"`.

### `format_http_request(method: bytes, host: bytes, port: int, target: bytes, extra_headers: bytes, body: bytes, keep_alive: bool) -> bytes`

Formats a complete RFC 9112 HTTP/1.1 request with `Host`, `Connection` (`keep-alive` or `close`), validated
`extra_headers` (`Name: Value\n` lines, filtering CRLF/control injection and forbidden framing overrides),
`Content-Length` when appropriate, and `body`.

- Returns `len(result) >= 18`

### `parse_response_head(head: bytes) -> ParsedResponseHead`

Parses an HTTP/1.1 or HTTP/1.0 response status line and headers into
`ParsedResponseHead { ok, status, keep_alive, is_chunked, has_content_length, content_length, headers }`.
Normalizes headers to lowercase `name: value\n` (compatible with `std/http/server::header_value`),
rejects conflicting `Transfer-Encoding` + `Content-Length` or mismatched duplicate `Content-Length` headers,
and caps `Content-Length` at 4 MiB (`4194304`).

### `resolve_redirect_url(base_url: bytes, location: bytes) -> bytes`

Resolves an HTTP `Location` header value against `base_url` for absolute (`http://`/`https://`) or
origin-relative (`/...`) targets, stripping `#fragment`. Returns empty bytes `""` on invalid or disallowed schemes.

- Returns `len(result) >= 0`

| base_url | location | returns |
| --- | --- | --- |
| "http://127.0.0.1:8080/a/b" | "/final?x=1#top" | "http://127.0.0.1:8080/final?x=1" |
| "https://example.com/start" | "https://other.example/next" | "https://other.example/next" |
| "http://127.0.0.1:8080/a" | "file:///etc/passwd" | "" |
| "http://127.0.0.1:8080/a" | "//evil.example/x" | "" |

### `is_redirect_status(status: int) -> bool`

Returns `true` iff `status` is a redirect status code (`301`, `302`, `303`, `307`, or `308`).

| status | returns |
| --- | --- |
| 200 | false |
| 301 | true |
| 302 | true |
| 303 | true |
| 304 | false |
| 307 | true |
| 308 | true |
| 503 | false |

### `is_retryable_status(status: int) -> bool`

Returns `true` iff `status` is a transient retryable HTTP status (`429`, `502`, `503`, or `504`).

| status | returns |
| --- | --- |
| 200 | false |
| 404 | false |
| 429 | true |
| 500 | false |
| 502 | true |
| 503 | true |
| 504 | true |

### `build_tls_spec(method: bytes, url: bytes, extra_headers: bytes) -> bytes`

Encodes a NUL-delimited specification `<METHOD>\0<URL>\0[<H1>\0...]` for the capability-confined
`(host http.tls_fetch spec_nul body)` host primitive. Enforces strictly `https://` URLs, uppercase
ASCII HTTP methods (`1..=16` bytes), and at most 16 validated `Name: Value` headers without CR/LF/NUL.
Returns empty bytes `""` if `method` or `url` is invalid.

- Returns `len(result) >= 0`

| method | url | extra_headers | returns |
| --- | --- | --- | --- |
| "GET" | "http://example.com/" | "" | "" |
| "GET" | "file:///etc/passwd" | "" | "" |
| "bad" | "https://example.com/" | "" | "" |
