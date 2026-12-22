# ext/browser/tests/browser_suite

Native unit tests for `ext/browser/bridge` and `ext/browser/pwa`.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/http` (allow: `alloc`)
- `ext/browser` (allow: `alloc`)

## Limits
- Wasm size: <= 96 KB
- Memory: <= 512 KB
- Fuel: <= 1,000,000
- Overflow: checked

## Tests

### `test_browser_bridge() -> bool`

Verifies `bridge_js`, `bridge_http_response`, and `bridge_script_tag` emit valid `TerraneWasm`
loader assets with `dom.*` imports, `__indirect_function_table` closure dispatch, and `opts.js`
bidirectional JS interop.

### `test_browser_pwa_and_device_bridge() -> bool`

Verifies `pwa_manifest_response`, `pwa_service_worker_response`, `pwa_head_tags`,
`device_bridge_js`, and `device_bridge_script_tag` emit valid PWA manifests, Service Workers,
HTML tags, and `TerraneDevice` capability bridge assets.
