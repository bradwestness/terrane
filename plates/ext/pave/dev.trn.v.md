# ext/pave/dev

Pave development live-reload helpers (`/__dev/boot` endpoint detection, `Cache-Control: no-store`
boot-id response, and inline polling snippet) for `terrane dev` hot-reload workflows.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/http` (allow: `alloc`)

## Limits
- Wasm size: <= 24 KB
- Fuel: <= 500,000
- Overflow: checked

## Behavior

### `is_dev_boot_request(method: bytes, path: bytes, boot_id: bytes) -> bool`

Returns `true` iff `boot_id` is non-empty and the request is `GET /__dev/boot`.

| method | path | boot_id | returns |
| --- | --- | --- | --- |
| "GET" | "/__dev/boot" | "1700000" | true |
| "GET" | "/__dev/boot" | "" | false |
| "POST" | "/__dev/boot" | "1700000" | false |
| "GET" | "/health" | "1700000" | false |

### `dev_boot_response(boot_id: bytes) -> bytes`

Returns a `200 OK` `text/plain` response carrying `boot_id` and `Cache-Control: no-store` for
`terrane dev` browser live-reload polling.

- Returns `len(result) >= 32`

### `dev_reload_script() -> bytes`

Returns the compact inline JavaScript live-reload snippet polling `/__dev/boot` every 500 ms.

### `dev_error_page_html(status: int, method: bytes, target: bytes, req_id: bytes, detail: bytes, routes_text: bytes, is_dev: bool) -> bytes`

Renders an XSS-escaped HTML error page. When `is_dev` is `false` (production), emits a clean
minimal status page containing only the status code and optional `req_id` (never exposing
`routes_text` or internal `detail`). When `is_dev` is `true` (local development), renders a full
diagnostics view with method, target, `req_id`, escaped `detail`, and the registered `routes_text`
route table.

- Given `len(method) <= 32 and len(target) <= 2048 and len(req_id) <= 128 and len(detail) <= 4096 and len(routes_text) <= 16384`
- Returns `len(result) >= 32`
