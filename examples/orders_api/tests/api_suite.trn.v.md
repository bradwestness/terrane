# orders_api/tests/api_suite

Native Terrane end-to-end test suite exercising the `orders_api` CRUD & payment lifecycle
on deterministic `SimDb`.

## Permissions
- Only: `alloc, db`

## Dependencies
- `orders_api` (allow: `alloc, db`)
- `std/json` (allow: `alloc`)
- `std/http` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Fuel: <= 1,000,000
- Overflow: checked

## Tests

### `test_orders_full_lifecycle() -> bool`

Exercises `health`, `create_order` (`201` + duplicate `409` + invalid `400`), `get_order` (`200` + `404`), `pay_order` (`200` + double-pay `409`), and `delete_order` (`204` + `404`).
