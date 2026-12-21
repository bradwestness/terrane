# ext/pave/dev

Pave development live-reload helpers (`/__dev/boot` endpoint detection, `Cache-Control: no-store`
boot-id response, and inline polling snippet) for `terrane dev` hot-reload workflows.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/http` (allow: `alloc`)

## Limits
- Wasm size: <= 12 KB
- Fuel: <= 100,000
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
