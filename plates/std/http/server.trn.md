# std/http/server

Z3-verified HTTP server response envelope builders (`response`, `json_response`, `text_response`,
`ok_json`, `created_json`, `no_content`, `error_json`, `bad_request`, `not_found`, `conflict`),
response decoders (`response_status`, `response_content_type`, `response_body`), and URL path /
query matchers (`path_match`, `path_param`, `query_param`).

Response wire format: `[status: u16_le][ct_len: u16_le][content_type][body_len: u32_le][body]`.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/json` (allow: `alloc`)

## Constants
- `STATUS_OK = 200`
- `STATUS_CREATED = 201`
- `STATUS_NO_CONTENT = 204`
- `STATUS_BAD_REQUEST = 400`
- `STATUS_UNAUTHORIZED = 401`
- `STATUS_FORBIDDEN = 403`
- `STATUS_NOT_FOUND = 404`
- `STATUS_METHOD_NOT_ALLOWED = 405`
- `STATUS_CONFLICT = 409`
- `STATUS_INTERNAL_ERROR = 500`

## Limits
- Wasm size: <= 14 KB
- Fuel: <= 150,000
- Overflow: checked

## Behavior

### `response(status: int, content_type: bytes, body: bytes) -> bytes`

Encodes an HTTP response envelope `[u16_le status][u16_le ct_len][content_type][u32_le body_len][body]`.

- Given `100 <= status <= 599 and len(content_type) <= 256 and len(body) <= 4194304`
- Returns `len(result) == 8 + len(content_type) + len(body)`

### `json_response(status: int, json_body: bytes) -> bytes`

Encodes an `application/json` HTTP response with the given `status` and `json_body`.

- Given `100 <= status <= 599 and len(json_body) <= 4194304`
- Returns `len(result) >= 24`

### `text_response(status: int, text_body: bytes) -> bytes`

Encodes a `text/plain; charset=utf-8` HTTP response with the given `status` and `text_body`.

- Given `100 <= status <= 599 and len(text_body) <= 4194304`
- Returns `len(result) >= 32`

### `ok_json(json_body: bytes) -> bytes`

Encodes a `200 OK` `application/json` response.

- Given `len(json_body) <= 4194304`
- Returns `len(result) >= 24`

### `created_json(json_body: bytes) -> bytes`

Encodes a `201 Created` `application/json` response.

- Given `len(json_body) <= 4194304`
- Returns `len(result) >= 24`

### `no_content() -> bytes`

Encodes a `204 No Content` empty response.

- Returns `len(result) == 8`

### `error_json(status: int, message: bytes) -> bytes`

Encodes an `application/json` error response `{"error":"<RFC 8259 escaped message>"}`.

- Given `400 <= status <= 599 and len(message) <= 512`
- Returns `len(result) >= 24`

### `bad_request(message: bytes) -> bytes`

Encodes a `400 Bad Request` JSON error response.

- Given `len(message) <= 512`
- Returns `len(result) >= 24`

### `not_found(message: bytes) -> bytes`

Encodes a `404 Not Found` JSON error response.

- Given `len(message) <= 512`
- Returns `len(result) >= 24`

### `conflict(message: bytes) -> bytes`

Encodes a `409 Conflict` JSON error response.

- Given `len(message) <= 512`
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

Decodes the body payload slice from a valid response envelope, or empty bytes if malformed.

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
