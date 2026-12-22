# ext/browser/tests/browser_suite

Native unit tests for `ext/browser/bridge`.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/http` (allow: `alloc`)
- `ext/browser` (allow: `alloc`)

## Limits
- Wasm size: <= 48 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked

## Tests

### `test_browser_bridge() -> bool`

Verifies `bridge_js`, `bridge_http_response`, and `bridge_script_tag` emit valid `TerraneWasm`
loader assets with `dom.*` imports, `__indirect_function_table` closure dispatch, and `opts.js`
bidirectional JS interop.
