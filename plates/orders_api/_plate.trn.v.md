# orders_api

Capability-confined Orders JSON HTTP API Plate (`Only: alloc, db`). Statically verified
with Z3 (`- Overflow: checked`) and served via `terrane serve orders_api`.

## Permissions
- Only: `alloc, db`

## Bindings
- `payments/gateway` = `payments/stub_gateway`

## Limits
- Wasm size: <= 48 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked
