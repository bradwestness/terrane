# std/proc/tests/proc_suite

Unit tests for `std/proc/cmd` pure argument builders and exit-status helpers.

## Permissions
- Only: `alloc`

## Dependencies
- `std` (allow: `alloc`)

## Limits
- Wasm size: <= 24 KB
- Fuel: <= 200,000

## Tests

### `test_argv_builders_and_exit_helpers() -> bool`

Verifies `argv_push`, `argv_join2`, `argv_join3`, and `is_exit_ok`.
