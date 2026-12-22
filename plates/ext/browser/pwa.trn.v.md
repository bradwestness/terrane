# ext/browser/pwa

Progressive Web App (PWA) manifest & Service Worker emitters, `<head>` metadata tags, and the
opt-in `window.TerraneDevice` browser capability bridge (`device_bridge_js`,
`device_bridge_script_tag`) exposing Service Worker registration, PWA install prompt, Web
Notifications, Clipboard, Files API (File System Access with `<input type="file">`/download
fallback), Camera & Microphone (`getUserMedia`), browser WebSockets, and 1:1 WebRTC
(`RTCPeerConnection`) to Z3-verified Terrane (`Only: alloc, dom`) browser modules.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/http` (allow: `alloc`)
- `std/html` (allow: `alloc`)

## Limits
- Wasm size: <= 24 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked

## Behavior

### `pwa_manifest_json(name: bytes, short_name: bytes, start_url: bytes, theme_color: bytes, bg_color: bytes, icon_url: bytes) -> bytes`

Builds a JSON-escaped W3C Web App Manifest (`display: "standalone"`) for installable PWAs.

- Returns `len(result) >= 32`

### `pwa_manifest_response(name: bytes, short_name: bytes, start_url: bytes, theme_color: bytes, bg_color: bytes, icon_url: bytes) -> bytes`

Returns a `200 OK` HTTP response envelope serving `pwa_manifest_json(...)` with
`Content-Type: application/manifest+json; charset=utf-8`.

- Returns `len(result) >= 8`

### `pwa_service_worker_js(cache_name: bytes, precache_csv: bytes) -> bytes`

Generates a self-contained Service Worker script implementing install precaching from
comma-separated URLs in `precache_csv`, stale-cache cleanup on activate, network-first GET
fallback for offline navigation, and `notificationclick` window focus/open handling.

- Returns `len(result) >= 64`

### `pwa_service_worker_response(cache_name: bytes, precache_csv: bytes) -> bytes`

Returns a `200 OK` HTTP response envelope serving `pwa_service_worker_js(...)` with
`Content-Type: application/javascript; charset=utf-8`, `Cache-Control: no-cache`, and
`Service-Worker-Allowed: /`.

- Returns `len(result) >= 8`

### `pwa_head_tags(manifest_url: bytes, theme_color: bytes, icon_url: bytes) -> bytes`

Builds HTML-escaped PWA `<head>` tags (`<link rel="manifest">`, `<meta name="theme-color">`,
mobile web-app capability tags, and `<link rel="icon">`).

- Returns `len(result) >= 32`

### `device_bridge_js() -> bytes`

Returns the compact, self-contained browser JavaScript runtime (`window.TerraneDevice`) exposing
`TerraneDevice.createBridge(opts)` for `TerraneWasm.load(url, { js: TerraneDevice.createBridge() })`.

- Returns `len(result) >= 64`

### `device_bridge_script_tag() -> bytes`

Returns an inline `<script>...</script>` HTML fragment embedding `device_bridge_js()` for
zero-request inclusion inside Pave `views/*.html` pages.

- Returns `len(result) >= 80`
