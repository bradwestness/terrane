# std/fs/tests/fs_suite

Virtual `SimFs` CRUD, traversal-confinement, copy, and listing integration tests for `std/fs/file`.

## Permissions
- Only: `alloc, fs`

## Dependencies
- `std` (allow: `alloc, fs`)

## Limits
- Wasm size: <= 24 KB
- Fuel: <= 200,000

## Tests

### `test_simfs_crud_and_confinement() -> bool`

Writes, reads, lists, copies, and deletes files inside deterministic `SimFs`, and asserts path-traversal attempts fail safely.
