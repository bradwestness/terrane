# std/async/tests/concurrency_suite

Integration tests composing `watch`, `oneshot`, `once`, `ring_buf`, `semaphore`, and
`mutex`/`rwlock` across one linked Plate module.

## Permissions
- Only: `alloc, async`

## Dependencies
- `std/async` (allow: `alloc, async`)

## Limits
- Wasm size: <= 32 KB
- Fuel: <= 100,000

## Tests

### `test_sync_primitives_composition() -> bool`

Exercises `WatchChannel`, `Oneshot`, `OnceCellI64`, `SpscRingI64`, `Semaphore`, `AsyncMutexI64`, and `AsyncRwLockI64` end to end.
