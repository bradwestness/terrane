# ext/resilience/tests/resilience_suite

Native Terrane unit tests for `ext/resilience/{backoff,breaker}` covering exponential backoff caps,
`Retry-After` parsing, full 3-state circuit-breaker transitions (`CLOSED -> OPEN -> HALF_OPEN`
single-probe admission -> re-open -> recovery), and token-bucket burst/refill/cap invariants.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `ext/resilience` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked

## Tests

### `test_circuit_breaker_lifecycle() -> bool`

Verifies threshold tripping, cooldown rejection, `HALF_OPEN` single-probe admission, probe-failure
re-opening, and probe-success closing.

### `test_token_bucket_refill_and_cap() -> bool`

Verifies initial burst consumption, exhaustion rejection, sub-second millitoken refill, capacity
clamping, and non-monotonic timestamp resilience.
