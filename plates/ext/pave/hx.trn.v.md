# ext/pave/hx

Pave hypermedia (HTMX) request inspection (`is_hx_request`, `is_hx_boosted`, `hx_target_header`,
`hx_trigger_id`) and response header helpers (`hx_redirect`, `hx_with_trigger`, `hx_with_reswap`,
`hx_with_retarget`, `hx_with_push_url`) layered purely on `std/http/server`'s generic header APIs.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/html` (allow: `alloc`)
- `std/http` (allow: `alloc`)

## Limits
- Wasm size: <= 16 KB
- Fuel: <= 250,000
- Overflow: checked

## Behavior

### `is_hx_request(headers: bytes) -> bool`

Returns `true` iff the incoming normalized request headers include `HX-Request: true`.

| headers | returns |
| --- | --- |
| "host: localhost\nhx-request: true\n" | true |
| "host: localhost\n" | false |

### `is_hx_boosted(headers: bytes) -> bool`

Returns `true` iff the incoming normalized request headers include `HX-Boosted: true`.

| headers | returns |
| --- | --- |
| "hx-boosted: true\n" | true |
| "hx-request: true\n" | false |

### `hx_target_header(headers: bytes) -> bytes`

Returns the value of the `HX-Target` request header, or empty bytes if absent.

| headers | returns |
| --- | --- |
| "hx-target: orders-list\n" | "orders-list" |
| "host: localhost\n" | "" |

### `hx_trigger_id(headers: bytes) -> bytes`

Returns the value of the `HX-Trigger` request header, or empty bytes if absent.

| headers | returns |
| --- | --- |
| "hx-trigger: create-btn\n" | "create-btn" |
| "" | "" |

### `hx_redirect(url: bytes) -> bytes`

Encodes a `200 OK` empty response carrying `HX-Redirect: <url>` when `std/html/builder::html_safe_href(url)` holds (neutralizing unsafe schemes to `/`).

- Returns `len(result) >= 8`

### `hx_with_trigger(resp: bytes, event: bytes) -> bytes`

Attaches an `HX-Trigger` response header to `resp` via `std/http/server::with_header`.

- Returns `len(result) >= len(resp)`

### `hx_with_reswap(resp: bytes, strategy: bytes) -> bytes`

Attaches an `HX-Reswap` response header to `resp` via `std/http/server::with_header`.

- Returns `len(result) >= len(resp)`

### `hx_with_retarget(resp: bytes, selector: bytes) -> bytes`

Attaches an `HX-Retarget` response header to `resp` via `std/http/server::with_header`.

- Returns `len(result) >= len(resp)`

### `hx_with_push_url(resp: bytes, url: bytes) -> bytes`

Attaches an `HX-Push-Url` response header to `resp` when `url` is safe (falling back to `resp` unchanged if unsafe).

- Returns `len(result) >= len(resp)`
