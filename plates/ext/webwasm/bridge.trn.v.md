# ext/webwasm/bridge

Browser-side WebAssembly loader and packed-ABI marshaling bridge (`bridge_js`,
`bridge_http_response`, `bridge_script_tag`) for calling zero-import Terrane `Only: alloc` `.wasm`
modules cleanly from browser pages with automatic `__terrane_heap_ptr` arena reclamation.

## Permissions
- Only: `alloc`

## Dependencies
- `std/alloc` (allow: `alloc`)
- `std/http` (allow: `alloc`)

## Limits
- Wasm size: <= 12 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked

## Behavior

### `bridge_js() -> bytes`

Returns the compact, self-contained browser JavaScript runtime (`window.TerraneWasm`) supporting
`TerraneWasm.load(url)` with `.callText(fn, ...args)`, `.callBytes(fn, ...args)`, and
`.callI64(fn, ...args)` and automatic `__terrane_heap_ptr` arena reset per call.

- Returns `len(result) >= 64`

### `bridge_http_response() -> bytes`

Returns a `200 OK` `std/http/server` response envelope serving `bridge_js()` with
`Content-Type: application/javascript; charset=utf-8` and immutable `Cache-Control`.

- Returns `len(result) >= 8`

### `bridge_script_tag() -> bytes`

Returns an inline `<script>...</script>` HTML fragment embedding `bridge_js()` for zero-request
inclusion inside Pave `views/*.html` pages.

- Returns `len(result) >= 80`
