# ext/browser/bridge

Minimal browser-side WebAssembly loader and generic `js.*` handle micro-kernel (`bridge_js`,
`boot_module_js`, `bridge_http_response`, `bridge_script_tag`) supporting both zero-import
`Only: alloc` modules (auto-resetting arena per call) and stateful `Only: alloc, dom` browser apps
compiled directly from pure Terrane (`ext/browser/js`, `ext/browser/dom`, `ext/browser/device`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/alloc` (allow: `alloc`)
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
