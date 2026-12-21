# todo/web

Z3-verified **Pave** web UI (`ext/pave/page` + compile-time verified `views/*.html` templates +
`## Assets` static bundle) and JSON REST API router for `todo`, built on `todo/domain`,
`std/http/server`, `std/json`, and `std/text/str`.

## Permissions
- Only: `alloc, fs, clock`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/http` (allow: `alloc`)
- `std/db` (allow: `alloc, fs`)
- `std/time` (allow: `clock`)
- `ext/pave` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 512 KB
- Fuel: <= 1,000,000
- Overflow: checked

## Behavior

### `parse_form_title(body: bytes) -> bytes`

Extracts and URL-decodes the `title` field from an `application/x-www-form-urlencoded` request
body (or returns `""` if absent) via `ext/pave/page::form_or`.

- Returns `len(result) >= 0`

| body | returns |
| --- | --- |
| "title=Buy+milk" | "Buy milk" |
| "a=1&title=Ship+v0.9%21&b=2" | "Ship v0.9!" |
| "other=value" | "" |
| "" | "" |

### `extract_query_filter(target: bytes) -> bytes`

Extracts `"open"` or `"done"` from a request target query string (`?filter=open`, `?filter=done`),
defaulting to `"all"`.

- Returns `len(result) >= 3`

| target | returns |
| --- | --- |
| "/" | "all" |
| "/ui/todos?filter=open" | "open" |
| "/api/todos?filter=done" | "done" |
| "/api/todos?filter=other" | "all" |

### `handle_http_request(db_path: bytes, method: bytes, target: bytes, headers: bytes, body: bytes) -> bytes`

Routes an HTTP request (`method`, `target`, `headers`, `body`) against durable store `db_path`
across static fingerprinted assets (`/static/*`), the Pave HTMX + Pico CSS web UI (`/`,
`/ui/todos`, `/ui/todos/:id/toggle`, `/ui/todos/:id`), and the JSON REST API (`/health`,
`/api/stats`, `/api/todos`, `/api/todos/:id/toggle`, `/api/todos/:id`), returning a
`std/http/server` response envelope.

- Returns `len(result) >= 8`
