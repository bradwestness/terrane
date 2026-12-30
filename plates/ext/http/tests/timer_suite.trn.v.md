# ext/http/tests/timer_suite

Unit tests for `ext/http/timer` verifying lazy allocation, min-heap deadline ordering across
interleaved pushes/pops, capacity bounds, and `timer_heap_next_wait_ms` clamping.

## Permissions
- Only: `alloc`

## Dependencies
- `ext/http` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 1 MB
- Fuel: <= 500,000
- Overflow: checked

## Tests

### `test_timer_heap_ordering_and_waits() -> bool`

Verifies lazy `timer_heap_empty`, out-of-order deadline insertion popping in strictly ascending
order with intact `(slot, tok, payload_a, payload_b)` fields, `timer_heap_has_expired`, and
`timer_heap_next_wait_ms` clamping.
