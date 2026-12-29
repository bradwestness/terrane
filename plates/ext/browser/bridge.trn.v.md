# ext/browser/bridge

Minimal browser-side WebAssembly loader and generic `js.*` handle micro-kernel (`bridge_js`,
`boot_module_js`, `bridge_http_response`, `bridge_script_tag`) supporting both zero-import
`Only: alloc` modules (auto-resetting arena per call) and stateful `Only: alloc, dom` browser apps
compiled directly from pure Terrane (`ext/browser/js`, `ext/browser/dom`, `ext/browser/device`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/alloc` (allow: `alloc`)
- `std/crypto` (allow: `alloc`)
- `std/http` (allow: `alloc`)

## Limits
- Wasm size: <= 16 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked

## Behavior

### `bridge_js() -> bytes`

Returns the minimal, self-contained browser JavaScript handle micro-kernel (`window.TerraneWasm`)
supporting `TerraneWasm.load(url, opts)` via `WebAssembly.instantiateStreaming` (with automatic
`ArrayBuffer` fallback), the 17-op generic `js.*` Wasm import namespace (including direct raw
`Uint8Array` transfer and free-list handle reclamation), `__indirect_function_table` closure
invocation, prototype-free `opts.js` capability interop, `.callText`, `.callBytes`, `.callI64`,
`.callVoid`, `.callClosureText`, `.callClosureI64`, and automatic `mount()` bootstrap.

- Returns `len(result) >= 64 and len(result) <= 4096`

### `boot_module_js() -> bytes`

Returns the immutable, strict-CSP ES module (`terrane.boot.mjs`) combining `bridge_js()` with
declarative `script[data-wasm]` auto-booting (`data-bridge` safe dotted path lookup + optional
`data-opts` JSON) for Pave `@wasm(...)` directives with zero inline `<script>` ceremony.

- Returns `len(result) >= 128 and len(result) <= 4608`

### `bridge_http_response() -> bytes`

Returns a `200 OK` `std/http/server` response envelope serving `bridge_js()` with
`Content-Type: application/javascript; charset=utf-8` and immutable `Cache-Control`.

- Returns `len(result) >= 8`

### `bridge_script_tag() -> bytes`

Returns an inline `<script>...</script>` HTML fragment embedding `bridge_js()` for zero-request
inclusion inside Pave `views/*.html` pages.

- Returns `len(result) >= 80`

### `theme_init_script(storage_key: bytes) -> bytes`

Returns the canonical zero-FOUC inline `<script>...</script>` tag (byte-identical to Tarmac's
`@theme(...)` inline script) that applies a saved `"light"` or `"dark"` value from
`localStorage.getItem(key)` to `document.documentElement.setAttribute("data-theme", t)` before
first paint. Validates `storage_key` against `[A-Za-z0-9_.-]{1,64}` and safely falls back to
`"theme"` when empty or invalid.

- Returns `len(result) >= 120`

| storage_key | returns |
| --- | --- |
| "" | "<script>(function(){try{var t=localStorage.getItem(\"theme\");if(t===\"light\"||t===\"dark\")document.documentElement.setAttribute(\"data-theme\",t)}catch(e){}})()</script>" |
| "theme" | "<script>(function(){try{var t=localStorage.getItem(\"theme\");if(t===\"light\"||t===\"dark\")document.documentElement.setAttribute(\"data-theme\",t)}catch(e){}})()</script>" |
| "bad\"key" | "<script>(function(){try{var t=localStorage.getItem(\"theme\");if(t===\"light\"||t===\"dark\")document.documentElement.setAttribute(\"data-theme\",t)}catch(e){}})()</script>" |

### `theme_init_csp_hash(storage_key: bytes) -> bytes`

Returns the exact CSP `script-src` SHA-256 hash token (`'sha256-<base64>'`) for the inline script
emitted by `@theme(storage_key, ...)` and `theme_init_script(storage_key)`, allowing strict
Content-Security-Policy headers without `'unsafe-inline'`.

- Returns `len(result) == 53`

| storage_key | returns |
| --- | --- |
| "" | "'sha256-rOv7kVUpO9kde+Sbj4GdI42G7PirmXyRUbKkDjMhj+w='" |
| "theme" | "'sha256-rOv7kVUpO9kde+Sbj4GdI42G7PirmXyRUbKkDjMhj+w='" |
