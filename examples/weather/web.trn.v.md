# weather/web

XSS-safe **Pave** (`ext/pave/{page,hyper,dev}` + compile-time verified `views/*.{html,xml}` templates + `## Assets` + Pico CSS + inline Lucide SVG icons) Weather & 7-Day Forecast UI,
HTTP router, security headers, and negotiated `zstd`/`gzip`/`deflate` response compression.

## Permissions
- Only: `alloc, clock, rng, fs, http, net`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/http` (allow: `alloc, clock, fs, http, net`)
- `ext/http` (allow: `alloc, clock, rng, fs, http, net`)
- `ext/pave` (allow: `alloc`)

## Limits
- Wasm size: <= 416 KB
- Memory: <= 4 MB
- Fuel: <= 5,000,000
- Overflow: checked

## Behavior

### `wmo_label(code: int) -> bytes`

Maps an Open-Meteo WMO weather interpretation code (`0..=99`) to a concise human label.

| code | returns |
| --- | --- |
| 0 | "Clear sky" |
| 2 | "Partly cloudy" |
| 3 | "Overcast" |
| 61 | "Light rain" |
| 71 | "Light snow" |
| 95 | "Thunderstorm" |

### `handle_http_request(geo_base: bytes, api_base: bytes, db_path: bytes, cache_ttl_s: int, boot_id: bytes, method: bytes, target: bytes, headers: bytes, body: bytes) -> bytes`

Routes HTTP/1.1 requests (`/`, `/static/*` fingerprinted compile-time assets with `ETag`,
`304 Not Modified`, and `Cache-Control: immutable`, `/feed.xml` RSS 2.0 feed compiled from
strict XML templates `views/feed.xml` + `views/feed_item.xml`, `/search`, `/forecast`,
`/favorites`, `/favorites/remove`, `/api/forecast`, `/health`, and `/__dev/boot` when `boot_id`
is non-empty for `terrane dev` browser live-reload), renders Pave partials when `Pave-Request: true`
is present, attaches security headers, and negotiates `zstd > gzip > deflate` response compression
via `std/http/server::with_body` + `Vary: Accept-Encoding`.

- Unchecked: `example application I/O or stateful demo handler`
