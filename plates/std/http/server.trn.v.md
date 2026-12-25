# std/http/server

Z3-verified HTTP server response envelope builders (`response`, `json_response`, `html_response`,
`text_response`, `ok_json`, `ok_html`, `created_json`, `no_content`, `see_other`, `with_header`,
`with_body`, `error_json`, `bad_request`, `not_found`, `conflict`), response decoders (`response_status`,
`response_content_type`, `response_body`, `response_header`), request header lookup (`header_value`),
URL path/query matchers (`path_match`, `path_param`, `query_param`, `query_param_decoded`), and
`application/x-www-form-urlencoded` decoding (`form_param`).

Response wire format: `[status: u16_le][ct_len: u16_le][content_type][body_len: u32_le][body]`
optionally followed by `[hdr_count: u16_le]([name_len: u16_le][name][val_len: u16_le][value])*`.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/json` (allow: `alloc`)

## Constants
- `STATUS_OK = 200`
- `STATUS_CREATED = 201`
- `STATUS_NO_CONTENT = 204`
- `STATUS_SEE_OTHER = 303`
- `STATUS_BAD_REQUEST = 400`
- `STATUS_UNAUTHORIZED = 401`
- `STATUS_FORBIDDEN = 403`
- `STATUS_NOT_FOUND = 404`
- `STATUS_METHOD_NOT_ALLOWED = 405`
- `STATUS_CONFLICT = 409`
- `STATUS_INTERNAL_ERROR = 500`

## Limits
- Wasm size: <= 16 KB
- Fuel: <= 200,000
- Overflow: checked

## Guidance
- Pure `Only: alloc` HTTP response envelope & header/query helpers (`ok_json`, `ok_html`, `response_with_headers`, `with_headers`). When attaching multiple headers, call `with_headers` or `response_with_headers` once instead of chaining `with_header` (which copies the body each time); on `ext/http/app` handlers, prefer zero-alloc `ext/http/app::res_header` / `res_set_cookie`.

## Behavior

### `response(status: int, content_type: bytes, body: bytes) -> bytes`

Encodes an HTTP response envelope `[u16_le status][u16_le ct_len][content_type][u32_le body_len][body]` (clamping out-of-range status to `500`, `content_type` to `256 B`, and `body` to `4 MiB`).

- Returns `len(result) >= 8`

### `json_response(status: int, json_body: bytes) -> bytes`

Encodes an `application/json` HTTP response with the given `status` and `json_body` (returning `500` if `json_body` exceeds `4 MiB`).

- Returns `len(result) >= 24`

### `html_response(status: int, html_body: bytes) -> bytes`

Encodes a `text/html; charset=utf-8` HTTP response with the given `status` and `html_body` (clamping body to `4 MiB`).

- Returns `len(result) >= 32`

### `text_response(status: int, text_body: bytes) -> bytes`

Encodes a `text/plain; charset=utf-8` HTTP response with the given `status` and `text_body` (clamping body to `4 MiB`).

- Returns `len(result) >= 32`

### `ok_json(json_body: bytes) -> bytes`

Encodes a `200 OK` `application/json` response.

- Returns `len(result) >= 24`

### `ok_html(html_body: bytes) -> bytes`

Encodes a `200 OK` `text/html; charset=utf-8` response.

- Returns `len(result) >= 32`

### `created_json(json_body: bytes) -> bytes`

Encodes a `201 Created` `application/json` response.

- Returns `len(result) >= 24`

### `no_content() -> bytes`

Encodes a `204 No Content` empty response.

- Returns `len(result) == 8`

### `see_other(location: bytes) -> bytes`

Encodes a `303 See Other` empty response with a sanitized `Location` header (ignoring invalid/CRLF locations).

- Returns `len(result) >= 8`

### `with_header(resp: bytes, name: bytes, value: bytes) -> bytes`

Appends a custom HTTP response header `(name, value)` to the optional headers trailer of `resp`, validating RFC 9110 header token syntax, rejecting hop-by-hop/framing overrides (`Content-Length`, `Transfer-Encoding`, `Connection`), and rejecting CRLF/NUL injection in `value`. Returns `resp` unchanged if `resp`, `name`, or `value` is invalid.

- Returns `len(result) >= len(resp)`

### `with_headers(resp: bytes, hdr_lines: bytes) -> bytes`

Batch-appends newline-delimited `"Name: Value\n"` custom HTTP headers from `hdr_lines` to `resp`'s
optional headers trailer in a single allocation and copy (eliminating repeated full-body copies
when middleware attaches multiple headers). Applies the same RFC 9110 name/value validation and
32-header cap as `with_header`, skipping any invalid line and returning `resp` unchanged if zero
valid headers apply.

- Returns `len(result) >= len(resp)`

### `response_with_headers(status: int, content_type: bytes, hdr_lines: bytes, body: bytes) -> bytes`

Encodes an HTTP response envelope with newline-delimited `"Name: Value\n"` custom headers in a
single allocation and single body copy (zero intermediate envelope copies).

- Returns `len(result) >= 8`

### `with_body(resp: bytes, new_body: bytes) -> bytes`

Replaces the body payload of a valid response envelope `resp` with `new_body` (clamped to `4 MiB`), preserving `status`, `Content-Type`, and all trailing custom headers verbatim (ideal for response compression middleware). Returns `resp` unchanged if `resp` is malformed.

- Returns `len(result) >= 0`

### `error_json(status: int, message: bytes) -> bytes`

Encodes an `application/json` error response `{"error":"<RFC 8259 escaped message>"}` (truncating `message` to `512 B` and clamping non-4xx/5xx status to `500`).

- Returns `len(result) >= 24`

### `bad_request(message: bytes) -> bytes`

Encodes a `400 Bad Request` JSON error response.

- Returns `len(result) >= 24`

### `not_found(message: bytes) -> bytes`

Encodes a `404 Not Found` JSON error response.

- Returns `len(result) >= 24`

### `conflict(message: bytes) -> bytes`

Encodes a `409 Conflict` JSON error response.

- Returns `len(result) >= 24`

### `response_status(resp: bytes) -> int`

Decodes the HTTP status code (`100..=599`) from a valid response envelope, or `-1` if malformed.

- Returns `result == -1 or (100 <= result and result <= 599)`

| resp | returns |
| --- | --- |
| "" | -1 |
| "short" | -1 |

### `response_content_type(resp: bytes) -> bytes`

Decodes the `Content-Type` header slice from a valid response envelope, or empty bytes if malformed.

### `response_body(resp: bytes) -> bytes`

Decodes the body payload slice from a valid response envelope (excluding any trailing custom headers), or empty bytes if malformed.

### `response_header(resp: bytes, name: bytes) -> bytes`

Looks up a custom response header by case-insensitive `name` in the optional headers trailer of `resp`, returning its value or empty bytes if absent or malformed.

### `header_value(headers: bytes, name: bytes) -> bytes`

Looks up a request header by case-insensitive `name` in normalized `name: value\n` request headers, returning its trimmed value or empty bytes if absent.

| headers | name | returns |
| --- | --- | --- |
| "host: localhost\naccept: text/html\n" | "Accept" | "text/html" |
| "x-request-id:  abc-123 \n" | "X-Request-ID" | "abc-123" |
| "host: localhost\n" | "Authorization" | "" |

### `path_match(pattern: bytes, path: bytes) -> bool`

Returns `true` iff URL `path` (ignoring any `?query` suffix) matches route `pattern` (supporting `:param` segment wildcards and trailing `*`).

| pattern | path | returns |
| --- | --- | --- |
| "/health" | "/health" | true |
| "/health" | "/health?v=1" | true |
| "/orders/:id" | "/orders/1001" | true |
| "/orders/:id/pay" | "/orders/1001/pay" | true |
| "/orders/:id" | "/orders/1001/pay" | false |
| "/orders/:id" | "/orders/" | false |
| "/files/*" | "/files/a/b/c" | true |
| "/orders" | "/users" | false |

### `path_param(pattern: bytes, path: bytes, name: bytes) -> bytes`

Extracts the value of `:name` when `path` matches `pattern`, or returns empty bytes if unmatched or absent.

| pattern | path | name | returns |
| --- | --- | --- | --- |
| "/orders/:id" | "/orders/1001" | "id" | "1001" |
| "/orders/:id/items/:item" | "/orders/42/items/sku-9?x=1" | "item" | "sku-9" |
| "/orders/:id" | "/orders/42" | "missing" | "" |
| "/orders/:id" | "/users/42" | "id" | "" |

### `query_param(target: bytes, key: bytes) -> bytes`

Extracts the value of query parameter `key` from a URL target (e.g. `"/orders?status=paid&limit=10"`), or returns empty bytes if absent.

| target | key | returns |
| --- | --- | --- |
| "/orders?status=paid&limit=10" | "status" | "paid" |
| "/orders?status=paid&limit=10" | "limit" | "10" |
| "/orders?status=paid" | "missing" | "" |
| "/orders" | "status" | "" |

### `query_param_decoded(target: bytes, key: bytes) -> bytes`

Extracts and URL-decodes (`+` -> space, `%XX` -> byte) query parameter `key` from a URL target, or returns empty bytes if absent.

| target | key | returns |
| --- | --- | --- |
| "/search?q=New+York&unit=f" | "q" | "New York" |
| "/forecast?name=San%20Francisco%2C%20CA" | "name" | "San Francisco, CA" |
| "/search?q=ok" | "missing" | "" |
| "/search" | "q" | "" |

### `form_param(body: bytes, key: bytes) -> bytes`

Extracts and decodes (`+` -> space, `%XX` hex percent-decoding) parameter `key` from an `application/x-www-form-urlencoded` body, or returns empty bytes if absent.

| body | key | returns |
| --- | --- | --- |
| "title=Buy+milk&note=hi%20there%21" | "title" | "Buy milk" |
| "title=Buy+milk&note=hi%20there%21" | "note" | "hi there!" |
| "a=1&b=%2Forders%2F42" | "b" | "/orders/42" |
| "a=1&b=2" | "missing" | "" |
| "" | "a" | "" |
