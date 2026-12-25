# std/async/tests/parallel_suite

Native multi-core OS-thread integration tests for `std/async/parallel`: `clamp_workers`,
work-stealing `parallel_for`, `parallel_map_i64`, and deterministic `parallel_reduce_i64`.

## Permissions
- Only: `alloc, async`

## Dependencies
- `std/async` (allow: `alloc, async`)

## Limits
- Wasm size: <= 16 KB
- Fuel: <= 100,000
- Overflow: checked

## Tests

### `test_parallel_work_stealing_combinators() -> bool`

Exercises `clamp_workers`, `parallel_for`, `parallel_map_i64`, and `parallel_reduce_i64` across
multiple work-stealing OS threads and asserts exact deterministic results and failure counts.
