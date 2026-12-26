# std/http/wire

Pure Z3-verified HTTP/1.1 wire protocol codec (`find_header_end`, `parse_request_head`,
`req_ok`, `req_status`, `req_keep_alive`, `req_is_chunked`, `req_content_length`, `req_method`,
`req_target`, `req_headers`, `decode_chunked_body`, `status_reason`, `format_http_response`,
`format_chunked_response`) supporting RFC 9112 keep-alive, chunked transfer encoding, header
validation, and `std/http/server` response envelopes.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Topology
```mermaid
flowchart LR
    wire["std/http/wire"] -->|pure| std_core["std/core"]
    wire -->|alloc| std_alloc["std/alloc"]
```

## Limits
- Wasm size: <= 28 KB
- Memory: <= 512 KB
- Fuel: <= 200,000
- Overflow: checked

## Guidance
- Zero-allocation HTTP/1.1 wire parser & RFC 3986 URL builder (`find_header_slice`, `find_content_length_i64`, `find_query_slice`, `parse_query_i64_slice`, `header_has_token_ci_slice`, `url_encode_into`, `url_push_query_param`). Prefer `url_encode_into` / `url_push_query_param` into a single `StrBuf` instead of concatenating encoded strings.

## Behavior

### `find_header_end(buf: bytes) -> int`

Returns the byte offset immediately after the HTTP header terminator (`\r\n\r\n` or `\n\n`), or `-1` if incomplete.

- Returns `result == -1 or (2 <= result and result <= len(buf))`

| buf | returns |
| --- | --- |
| "GET / HTTP/1.1\r\nHost: a\r\n\r\nbody" | 27 |
| "GET / HTTP/1.1\n\n" | 16 |
| "GET / HTTP/1.1\r\nHost: a\r\n" | -1 |
| "" | -1 |

### `parse_request_head(head: bytes) -> bytes`

Parses an HTTP/1.1 or HTTP/1.0 request head into a compact TLV: on success `[0x00][u8 keep_alive][u8 is_chunked][u32 content_len][u32 meth_len][method][u32 target_len][target][u32 hdrs_len][normalized_headers]`, or on error `[0x01][u16 status][u32 err_len][err_msg]`. Normalizes RFC 9112 §3.2.2 absolute-form targets (`http(s)://authority[/path][?query]`) to origin-form (`/path[?query]`) and accepts targets up to `8192` octets (RFC 9112 §3). Enforces RFC 9110/9112 smuggling defenses: rejects invalid/whitespace-padded header field names (e.g. `Content-Length :`), missing or duplicate `Host` headers on HTTP/1.1 (`400`), malformed request lines or CTLs in header values, invalid HTTP versions (`505`), unrecognized `Expect` header values (`417`), conflicting `Transfer-Encoding` + `Content-Length` or duplicate/unsupported `Transfer-Encoding` (`400`), invalid `Content-Length` (`400`), oversized targets (`> 8192` B -> `414`), oversized headers (`> 16384` B -> `431`), and oversized bodies (`> 4194304` B -> `413`).

- Returns `len(result) >= 1`

### `req_ok(parsed: bytes) -> bool`

Returns `true` iff `parsed` is a successful `parse_request_head` TLV (`parsed[0] == 0`).

### `req_status(parsed: bytes) -> int`

Returns `200` on success or the HTTP error status (`400`, `413`, `431`, `505`, etc.) from a failed `parse_request_head` TLV.

- Returns `100 <= result <= 599`

### `req_keep_alive(parsed: bytes) -> bool`

Returns `true` iff the parsed request should keep the TCP connection alive (HTTP/1.1 default unless `Connection: close`; HTTP/1.0 only if `Connection: keep-alive`).

### `req_is_chunked(parsed: bytes) -> bool`

Returns `true` iff the parsed request specifies `Transfer-Encoding: chunked`.

### `req_content_length(parsed: bytes) -> int`

Returns the parsed `Content-Length` in bytes (`0..=4194304`, or `0` on error/absent).

- Returns `0 <= result <= 4194304`

### `req_method(parsed: bytes) -> bytes`

Extracts the HTTP request method slice (e.g. `"GET"`, `"POST"`) from `parsed`.

- Returns `len(result) >= 0`

### `req_target(parsed: bytes) -> bytes`

Extracts the request target slice (e.g. `"/todos?filter=open"`) from `parsed`.

- Returns `len(result) >= 0`

### `req_headers(parsed: bytes) -> bytes`

Extracts normalized lowercase `name: value\n` headers from `parsed` (compatible with `std/http/server::header_value`).

- Returns `len(result) >= 0`

### `decode_chunked_body(raw: bytes, out_consumed: buf) -> bytes`

Decodes an RFC 9112 `Transfer-Encoding: chunked` payload from `raw`, writing the total consumed byte count into `out_consumed[0]` (`>= 5` on complete chunked stream, `-1` if incomplete, `-2` if malformed or `> 4 MiB`).

- Given `len(out_consumed) >= 1`
- Returns `len(result) >= 0`

### `status_reason(status: int) -> bytes`

Returns the standard HTTP/1.1 reason phrase for `status` (e.g. `200` -> `"OK"`, `404` -> `"Not Found"`).

- Returns `len(result) >= 1`

| status | returns |
| --- | --- |
| 200 | "OK" |
| 201 | "Created" |
| 204 | "No Content" |
| 303 | "See Other" |
| 400 | "Bad Request" |
| 404 | "Not Found" |
| 413 | "Payload Too Large" |
| 431 | "Request Header Fields Too Large" |
| 500 | "Internal Server Error" |

### `format_http_response(env: bytes, keep_alive: bool) -> bytes`

Serializes a `std/http/server` binary response envelope (`ok_json`, `ok_html`, `see_other`, `no_content`, `with_header`, etc.) into complete HTTP/1.1 wire bytes (`HTTP/1.1 ... \r\n...\r\n\r\n<body>`), emitting `Connection: keep-alive` or `Connection: close` and preserving all validated custom headers.

- Returns `len(result) >= 16`

### `format_chunked_response(status: int, content_type: bytes, body: bytes, keep_alive: bool) -> bytes`

Serializes an HTTP/1.1 response using `Transfer-Encoding: chunked` framing (`<hex>\r\n<chunk>\r\n0\r\n\r\n`).

- Returns `len(result) >= 16`

### `format_http_date(epoch_sec: int) -> bytes`

Formats a UTC Unix timestamp `epoch_sec` (clamped to `0..=253402300799`, years `1970..9999`) as a
29-byte RFC 7231 IMF-fixdate string (e.g. `"Thu, 01 Jan 1970 00:00:00 GMT"`).

- Returns `len(result) == 29`

| epoch_sec | returns |
| --- | --- |
| 0 | "Thu, 01 Jan 1970 00:00:00 GMT" |
| 1797806894 | "Sun, 20 Dec 2026 22:48:14 GMT" |

### `push_http_response_dated(out: std/alloc/str_buf::StrBuf, env: bytes, keep_alive: bool, server_name: bytes, date_hdr: bytes) -> unit`

Appends a serialized `std/http/server` response envelope directly to `out` (avoiding intermediate
allocations during pipelined batch flushes), emitting `Server: <server_name>` and
`Date: <date_hdr>` when non-empty.

### `format_http_response_dated(env: bytes, keep_alive: bool, server_name: bytes, date_hdr: bytes) -> bytes`

Serializes a `std/http/server` response envelope with optional `Server` and `Date` headers into
complete HTTP/1.1 wire bytes.

- Returns `len(result) >= 16`

### `push_fast_response(out: std/alloc/str_buf::StrBuf, status: int, content_type: bytes, body: bytes, keep_alive: bool, server_name: bytes, date_hdr: bytes) -> unit`

Zero-envelope fast-path serializer that appends a complete HTTP/1.1 response (`status`,
`Content-Type`, `Content-Length`, `Connection`, optional `Server`/`Date`, and `body`) directly into
`out` for high-throughput keep-alive and pipelined serving.

### `push_fast_response_slice(out: std/alloc/str_buf::StrBuf, status: int, content_type: bytes, body_buf: bytes, body_off: int, body_len: int, keep_alive: bool, server_name: bytes, date_hdr: bytes) -> unit`

Zero-copy variant of `push_fast_response` that reads the response body directly from
`body_buf[body_off..body_off + body_len)` without allocating an intermediate `bytes` slice.

- Given `0 <= body_off and 0 <= body_len and body_off <= len(body_buf) and body_len <= len(body_buf) - body_off`

### `scan_chunked_body_range(raw: bytes, start: int, end_pos: int) -> int`

Zero-allocation RFC 9112 chunked body validator and framer over `raw[start..end_pos)`.
Validates hex chunk sizes (without leading whitespace), chunk extensions (rejecting CTLs/bare CR),
exact payload `CRLF` terminators, terminal `0[;ext]\r\n`, and optional trailer header syntax up to
the closing `\r\n`. Returns total consumed bytes (`> 0`) on a complete chunked body, `0` when more
bytes are needed, `-400` on malformed chunk framing/trailers, or `-413` if decoded payload exceeds
`4,194,304` B or chunk count exceeds `4,096`.

- Given `0 <= start and start <= end_pos and end_pos <= len(raw)`
- Returns `result == -413 or result == -400 or (0 <= result and result <= end_pos - start)`

| raw | start | end_pos | returns |
| --- | --- | --- | --- |
| "5\r\nhello\r\n0\r\n\r\n" | 0 | 15 | 15 |
| "1;GET /json HTTP/1.1\r\nX\r\n0\r\n\r\n" | 0 | 30 | 30 |
| "5\r\nhel" | 0 | 6 | 0 |
| "ZZ\r\nhi\r\n0\r\n\r\n" | 0 | 13 | -400 |

### `parse_request_span_at(raw: bytes, start: int, end_pos: int, out_span: buf) -> int`

Zero-allocation RFC 9112 HTTP/1.1 request parser scanning `raw[start..end_pos)` in place with
strict parity against `parse_request_head` + `decode_chunked_body`. Normalizes RFC 9112 §3.2.2
absolute-form targets (`http(s)://authority[/path][?query]`) to origin-form slices and accepts
targets up to `8192` octets (RFC 9112 §3). Rejects whitespace before header `:`, CTLs,
missing/duplicate `Host` on HTTP/1.1, conflicting `Transfer-Encoding` + `Content-Length`,
unrecognized `Expect` tokens (`-417`), and malformed chunked framing/trailers; consumes complete
`Content-Length` or `Transfer-Encoding: chunked` bodies in full. Returns total consumed bytes
(`> 0`) on a complete request, `0` when more bytes are needed, `-100` when `Expect: 100-continue`
is present with `0` body bytes received yet for an expected body (so the server can emit
`HTTP/1.1 100 Continue\r\n\r\n` immediately without waiting), or `-status` (`-400`, `-413`, `-414`,
`-417`, `-431`, `-505`) on malformed input. On success, populates `out_span[0..8)` with
`[consumed, flags, method_off, method_len, path_off, path_len, query_off, query_len]` where `flags`
bit 0 is `keep_alive`, bit 1 is `is_chunked`, bit 2 is `has_accept_encoding`, and bits `16..31`
store `head_len` (bytes from `start` to end of headers).

- Given `0 <= start and start <= end_pos and end_pos <= len(raw) and len(out_span) >= 8`
- Returns `result >= -599 and result <= end_pos - start`

### `build_response_prefix(status: int, content_type: bytes, keep_alive: bool, server_name: bytes, date_hdr: bytes, out_date_off: buf) -> bytes`

Pre-renders a reusable HTTP/1.1 response header prefix ending with `"Content-Length: "` so hot
servers can emit dynamic-length responses with a single flat `copy_bytes` instead of re-formatting
static headers on every request. When `len(date_hdr) == 29`, records the 29-byte `Date` value
offset in `out_date_off[0]` (else `-1`) for O(1) in-place per-second refresh via
`update_template_date`.

- Given `len(out_date_off) >= 1`
- Returns `len(result) >= 16`

| status | content_type | keep_alive | server_name | date_hdr | out_date_off | returns |
| --- | --- | --- | --- | --- | --- | --- |
| 200 | "text/plain" | true | "T" | "Thu, 01 Jan 1970 00:00:00 GMT" | [0] | "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nServer: T\r\nDate: Thu, 01 Jan 1970 00:00:00 GMT\r\nConnection: keep-alive\r\nContent-Length: " |

### `build_static_response(status: int, content_type: bytes, body: bytes, keep_alive: bool, server_name: bytes, date_hdr: bytes, out_date_off: buf) -> bytes`

Pre-renders a complete HTTP/1.1 wire response (headers + `Content-Length` + `body`) for static
endpoints so each request copies one contiguous byte slab. Records the 29-byte `Date` value offset
in `out_date_off[0]` (else `-1`) for O(1) in-place per-second refresh.

- Given `len(out_date_off) >= 1`
- Returns `len(result) >= 16`

| status | content_type | body | keep_alive | server_name | date_hdr | out_date_off | returns |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 200 | "text/plain" | "Hi" | true | "T" | "Thu, 01 Jan 1970 00:00:00 GMT" | [0] | "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nServer: T\r\nDate: Thu, 01 Jan 1970 00:00:00 GMT\r\nConnection: keep-alive\r\nContent-Length: 2\r\n\r\nHi" |

### `update_template_date(tpl: bytes, date_off: int, date_hdr: bytes) -> unit`

Overwrites the 29-byte RFC 7231 `Date` field inside a pre-rendered template `tpl` at `date_off`
with zero allocations.

- Unchecked: `mutates 29-byte Date slice inside pre-rendered template buffer in place`

### `write_templated_response(dst: bytes, dst_pos: int, prefix: bytes, body_buf: bytes, body_off: int, body_len: int) -> int`

Appends `prefix` + decimal `body_len` + `"\r\n\r\n"` + `body_buf[body_off..body_off + body_len)`
directly into flat destination buffer `dst` starting at `dst_pos` with zero heap/arena allocations.
Returns the updated write cursor (`>= dst_pos`), or `-1` if `dst` lacks capacity.

- Given `0 <= dst_pos and dst_pos <= len(dst) and 0 <= body_off and 0 <= body_len and body_off <= len(body_buf) and body_len <= len(body_buf) - body_off`
- Returns `result == -1 or (dst_pos <= result and result <= len(dst))`

| dst | dst_pos | prefix | body_buf | body_off | body_len | returns |
| --- | --- | --- | --- | --- | --- | --- |
| "0123" | 0 | "P:" | "hello" | 0 | 5 | -1 |

### `find_header_slice(raw: bytes, head_s: int, head_e: int, name: bytes, out_span: buf) -> bool`

Zero-allocation case-insensitive HTTP/1.1 header scanner over `raw[head_s..head_e)` (skipping the
request line). On match, trims surrounding OWS (` ` / `\t`), writes `[val_off, val_len]` into
`out_span[0..2)`, and returns `true`; otherwise writes `[0, 0]` and returns `false`.

- Given `0 <= head_s and head_s <= head_e and head_e <= len(raw) and len(out_span) >= 2`

| raw | head_s | head_e | name | out_span | returns |
| --- | --- | --- | --- | --- | --- |
| "GET / HTTP/1.1\r\nHost: a\r\nAccept-Encoding: gzip, br\r\n\r\n" | 0 | 54 | "accept-encoding" | [0, 0] | true |
| "GET / HTTP/1.1\r\nHost: a\r\n\r\n" | 0 | 27 | "accept-encoding" | [0, 0] | false |

### `find_content_length_i64(raw: bytes, head_s: int, head_e: int) -> int`

Zero-allocation `Content-Length` parser scanning `raw[head_s..head_e)`, returning the parsed
non-negative integer or `-1` if absent or malformed.

- Given `0 <= head_s and head_s <= head_e and head_e <= len(raw)`

| raw | head_s | head_e | returns |
| --- | --- | --- | --- |
| "POST /x HTTP/1.1\r\nHost: a\r\nContent-Length: 42\r\n\r\n" | 0 | 49 | 42 |
| "GET /x HTTP/1.1\r\nHost: a\r\n\r\n" | 0 | 28 | -1 |

### `find_query_slice(raw: bytes, q_off: int, q_len: int, key: bytes, out_span: buf) -> bool`

Zero-allocation URL query parameter lookup scanning `raw[q_off..q_off + q_len)` for exact key
`key`. On match, writes `[val_off, val_len]` into `out_span[0..2)` and returns `true`; otherwise
writes `[0, 0]` and returns `false`.

- Given `0 <= q_off and 0 <= q_len and q_off <= len(raw) and q_len <= len(raw) - q_off and len(out_span) >= 2`

| raw | q_off | q_len | key | out_span | returns |
| --- | --- | --- | --- | --- | --- |
| "seed=abcdefgh&n=2" | 0 | 17 | "seed" | [0, 0] | true |
| "seed=abcdefgh&n=2" | 0 | 17 | "missing" | [0, 0] | false |

### `parse_query_i64_slice(raw: bytes, q_off: int, q_len: int, key: bytes, def: int) -> int`

Zero-allocation signed 64-bit integer query parameter parser scanning `raw[q_off..q_off + q_len)`
for `key`, returning `def` if missing or not a valid decimal integer.

- Given `0 <= q_off and 0 <= q_len and q_off <= len(raw) and q_len <= len(raw) - q_off`

| raw | q_off | q_len | key | def | returns |
| --- | --- | --- | --- | --- | --- |
| "a=13&b=-42" | 0 | 10 | "a" | 0 | 13 |
| "a=13&b=-42" | 0 | 10 | "b" | 0 | -42 |
| "a=13&b=-42" | 0 | 10 | "c" | 7 | 7 |

### `header_has_token_ci_slice(raw: bytes, off: int, length: int, token: bytes) -> bool`

Zero-allocation case-insensitive RFC 9110 comma-separated token matcher over
`raw[off..off + length)` (ignoring OWS and `;q=...` parameters, and rejecting explicit `q=0`).
Ideal for checking `Accept-Encoding` (`"gzip"`, `"br"`) or `Connection` tokens without allocating.

- Given `0 <= off and 0 <= length and off <= len(raw) and length <= len(raw) - off`

| raw | off | length | token | returns |
| --- | --- | --- | --- | --- |
| "gzip, deflate, br" | 0 | 17 | "br" | true |
| "GZip;q=0.8, br" | 0 | 14 | "gzip" | true |
| "gzip;q=0, br" | 0 | 12 | "gzip" | false |
| "deflate" | 0 | 7 | "gzip" | false |

### `is_standard_http_method(raw: bytes, off: int, length: int) -> bool`

Zero-allocation case-sensitive check (RFC 9110 §9.1) returning `true` iff `raw[off..off + length)`
is one of the standard uppercase HTTP methods (`GET`, `HEAD`, `POST`, `PUT`, `DELETE`, `CONNECT`,
`OPTIONS`, `TRACE`, `PATCH`). Unrecognized or lowercase methods should be answered with `501 Not
Implemented`.

- Given `0 <= off and 0 <= length and off <= len(raw) and length <= len(raw) - off`

| raw | off | length | returns |
| --- | --- | --- | --- |
| "GET" | 0 | 3 | true |
| "POST" | 0 | 4 | true |
| "get" | 0 | 3 | false |
| "BREW" | 0 | 4 | false |

### `url_encode_into(dst: std/alloc/str_buf::StrBuf, s: bytes) -> unit`

Appends RFC 3986 percent-encoded bytes of `s` directly into `dst` (preserving unreserved
`A-Z a-z 0-9 - _ . ~` and encoding all other bytes as uppercase `%XX`) with zero intermediate
allocations.

- Given `0 <= dst.count and dst.count <= len(dst.data)`
- Returns `0 <= dst.count and dst.count <= len(dst.data)`
- Unchecked: `appends RFC 3986 percent-encoded bytes into StrBuf`

### `url_push_query_param(dst: std/alloc/str_buf::StrBuf, key: bytes, val: bytes, first: bool) -> unit`

Appends `'?'` (when `first` is `true`) or `'&'` (otherwise) followed by RFC 3986 percent-encoded
`key=val` directly into `dst`.

- Given `0 <= dst.count and dst.count <= len(dst.data)`
- Returns `0 <= dst.count and dst.count <= len(dst.data)`
- Unchecked: `appends percent-encoded query parameter pair into StrBuf`
