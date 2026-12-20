# todo/web

Z3-verified XSS-safe HTML5 + HTMX + Pico CSS web UI and JSON REST API router for `todo`,
built on `todo/domain`, `std/html/builder`, `std/http/server`, `std/json`, and `std/text/str`.

## Permissions
- Only: `alloc, fs, clock`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/html` (allow: `alloc`)
- `std/http` (allow: `alloc`)
- `std/db` (allow: `alloc, fs`)
- `std/time` (allow: `clock`)

## Limits
- Wasm size: <= 56 KB
- Memory: <= 512 KB
- Fuel: <= 1,000,000
- Overflow: checked

## Behavior

### `parse_form_title(body: bytes) -> bytes`

Extracts and URL-decodes the `title` field from an `application/x-www-form-urlencoded` request
body (or returns `""` if absent).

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

### `handle_http_request(db_path: bytes, method: bytes, target: bytes, body: bytes) -> bytes`

Routes an HTTP request (`method`, `target`, `body`) against durable store `db_path` across both
the HTMX + Pico CSS web UI (`/`, `/ui/todos`, `/ui/todos/:id/toggle`, `/ui/todos/:id`) and the
JSON REST API (`/health`, `/api/stats`, `/api/todos`, `/api/todos/:id/toggle`, `/api/todos/:id`),
returning a `std/http/server` response envelope.

- Returns `len(result) >= 8`
