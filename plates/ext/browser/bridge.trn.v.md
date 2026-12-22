# ext/browser/bridge

Browser-side WebAssembly loader, `dom` capability host runtime, closure dispatcher
(`__indirect_function_table`), and explicit bidirectional JS interop bridge (`bridge_js`,
`bridge_http_response`, `bridge_script_tag`) supporting both zero-import `Only: alloc` modules
(auto-resetting arena per call) and stateful `Only: alloc, dom` browser apps.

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

Returns the compact, self-contained browser JavaScript runtime (`window.TerraneWasm`) supporting
`TerraneWasm.load(url, opts)` with the complete `dom.*` Wasm import namespace, `__indirect_function_table`
closure invocation, capability-scoped `opts.js` interop (`dom.js_call`, `dom.js_call_i64`,
`dom.js_call_cb`), `.callText`, `.callBytes`, `.callI64`, `.callClosureText`, `.callClosureI64`,
and automatic `mount()` bootstrap.

- Returns `len(result) >= 64`

### `bridge_http_response() -> bytes`

Returns a `200 OK` `std/http/server` response envelope serving `bridge_js()` with
`Content-Type: application/javascript; charset=utf-8` and immutable `Cache-Control`.

- Returns `len(result) >= 8`

### `bridge_script_tag() -> bytes`

Returns an inline `<script>...</script>` HTML fragment embedding `bridge_js()` for zero-request
inclusion inside Pave `views/*.html` pages.

- Returns `len(result) >= 80`
