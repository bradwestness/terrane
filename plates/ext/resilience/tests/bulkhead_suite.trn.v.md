# ext/resilience/tests/bulkhead_suite

Native test suite for `ext/resilience/bulkhead` (`Bulkhead` concurrency permits and weighted
`SlidingWindowLimiter`).

## Permissions
- Only: `alloc`

## Dependencies
- `std` (allow: `alloc`)
- `ext/resilience` (allow: `alloc`)

## Tests

### `test_bulkhead_permits_and_sliding_window() -> bool`
Verifies `Bulkhead` acquire/reject/release saturation and `SlidingWindowLimiter` weighted window interpolation, rejection with `retry_after_ms`, and window rollover recovery.
