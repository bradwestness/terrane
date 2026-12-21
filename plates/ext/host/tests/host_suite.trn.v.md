# ext/host/tests/host_suite

Native unit tests for `ext/host/lifecycle`: monotonic `INIT -> STARTING -> STARTED -> STOPPING -> STOPPED`
transitions, rejection of invalid transitions, `/healthz` and `/readyz` probe status transitions,
in-flight admission gating, and graceful drain deadline checks.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/http` (allow: `alloc`)
- `ext/host` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 512 KB
- Fuel: <= 750,000
- Overflow: checked

## Tests

### `test_host_lifecycle_and_probes() -> bool`

Exercises the complete lifecycle state machine, invalid transition rejections, `/healthz` &
`/readyz` HTTP status codes across every phase, and graceful drain completion.
