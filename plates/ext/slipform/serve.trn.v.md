# ext/slipform/serve

Pure-Terrane local static site preview server (`Only: alloc, async, clock, fs, io, net, rng`) over
`ext/http/app` with traversal-safe clean URL resolution (`/posts/foo` -> `/posts/foo/index.html`),
static MIME detection (`.html`, `.css`, `.js`, `.wasm`, `.svg`, `.webp`, `.png`, `.jpg`, `.xml`,
`.rss`, `.atom`, `.json`, `.txt`, `.ico`), custom `404.html` fallback, and optional zero-Node
live-reload polling (`/__slipform/stamp`).

## Permissions
- Only: `alloc, async, clock, fs, io, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/crypto` (allow: `alloc`)
- `std/fs` (allow: `alloc, fs`)
- `std/io` (allow: `alloc, io`)
- `std/http` (allow: `alloc, net`)
- `std/text` (allow: `alloc`)
- `ext/http` (allow: `alloc, async, clock, fs, io, net, rng`)

## Limits
- Wasm size: <= 192 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Call `slipform_serve("dist", "127.0.0.1", 8080, true)` from your Slipform site builder binary's `--serve` flag for instant zero-Node local preview with clean URLs and live reload.

## Behavior

### `slipform_mime_type(path: bytes) -> bytes`

Returns the HTTP `Content-Type` header value for static file path `path` based on its lowercase
extension (`.html`, `.css`, `.js`, `.mjs`, `.wasm`, `.svg`, `.webp`, `.png`, `.jpg`, `.jpeg`,
`.gif`, `.ico`, `.xml`, `.rss`, `.atom`, `.json`, `.txt`, `.woff2`), defaulting to
`"application/octet-stream"`.

- Returns `len(result) >= 1`

| path | returns |
| --- | --- |
| "index.html" | "text/html; charset=utf-8" |
| "app.wasm" | "application/wasm" |
| "hero.webp" | "image/webp" |
| "feed.xml" | "application/xml; charset=utf-8" |
| "styles.css" | "text/css; charset=utf-8" |

### `slipform_resolve_path(dist_dir: bytes, url_path: bytes) -> bytes`

Resolves an HTTP request path `url_path` safely inside `dist_dir`: rejects traversal (`..`, `\`,
NUL bytes), strips query strings, resolves `/` and trailing-slash directories to `index.html`, and
resolves clean URLs (`/posts/foo`) to `<dist_dir>/posts/foo/index.html` or
`<dist_dir>/posts/foo.html` if present on disk. Returns the resolved filesystem path, or `""` if
unsafe or not found.

- Returns `len(result) >= 0`
- Unchecked: `probes dist_dir filesystem entries via fs effect`

### `slipform_serve_listener(dist_dir: bytes, host: bytes, lfd0: int, port: int, live_reload: bool) -> int`

Serves static files from `dist_dir` on already-bound `SO_REUSEPORT` listener `(lfd0, port)` with
clean URLs, custom `404.html`, and optional live-reload (`/__slipform/stamp` + auto-injected reload
script on HTML responses). Does not close `lfd0`.

- Unchecked: `runs long-lived HTTP/1.1 preview server over ext/http/app`

### `slipform_serve(dist_dir: bytes, host: bytes, port: int, live_reload: bool) -> int`

One-call local static site preview server binding `host:port` with `SO_REUSEPORT` and serving
`dist_dir` via `slipform_serve_listener`. Returns `0` on clean shutdown or `1` on bind failure.

- Unchecked: `binds HTTP listener and runs Slipform preview server`
