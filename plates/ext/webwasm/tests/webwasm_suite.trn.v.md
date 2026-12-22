# ext/webwasm/tests/webwasm_suite

Native unit tests for `ext/webwasm/bridge`.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/http` (allow: `alloc`)
- `ext/webwasm` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked

## Tests

### `test_webwasm_bridge() -> bool`

Verifies `bridge_js`, `bridge_http_response`, and `bridge_script_tag` emit valid `TerraneWasm`
loader assets with proper MIME and caching headers.
