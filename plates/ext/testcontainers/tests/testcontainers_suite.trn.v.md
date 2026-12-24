# ext/testcontainers/tests/testcontainers_suite

Offline unit test suite verifying `ext/testcontainers` argv encoding, port output parsing,
container ID trimming, substring matching, fail-closed bounds checks, and all six database/broker
container presets (`postgres`, `redis`, `mysql`, `mssql`, `mongo`, `kafka`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `ext/testcontainers` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 2 MB
- Fuel: <= 5,000,000
- Overflow: checked

## Tests

### `test_spec_and_argv() -> bool`
Verifies `tc_spec_*`, `tc_build_run_argv`, `tc_build_exec_argv`, fail-closed validation on invalid
ports / empty images, `tc_parse_port_output`, `tc_trim_container_id`, and `tc_contains_bytes`.

### `test_presets_valid_argv() -> bool`
Verifies all six database and messaging presets produce valid, bounded NUL-delimited `run`
`argv` buffers referencing fully-qualified OCI images.
