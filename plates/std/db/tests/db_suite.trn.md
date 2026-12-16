# std/db/tests/db_suite

Virtual `SimDb` CRUD, `put_if_absent`, `compare_and_swap`, and key-sanitization integration tests for `std/db/store`.

## Permissions
- Only: `alloc, db`

## Dependencies
- `std` (allow: `alloc, db`)

## Limits
- Wasm size: <= 24 KB
- Fuel: <= 200,000

## Tests

### `test_simdb_crud_cas_and_sanitization() -> bool`

Exercises `put`, `has`, `get`, `put_if_absent`, `compare_and_swap`, `delete`, and invalid key rejection on deterministic `SimDb`.
