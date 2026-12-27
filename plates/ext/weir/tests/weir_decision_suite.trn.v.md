# ext/weir/tests/weir_decision_suite

Unit tests for `ext/weir/valve_decision`: decision valve routing, rules-first hybrid short-circuit,
confidence/margin abstention fallback, audit headers, and Prometheus metrics rendering.

## Permissions
- Only: `alloc, async, clock, fs, io, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `ext/decision` (allow: `alloc`)
- `ext/weir` (allow: `alloc, async, clock, fs, io, net, rng`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Overflow: checked

## Tests

### `test_decision_and_hybrid_valve() -> bool`
Verifies rules-first hybrid short-circuit, probabilistic routing with audit headers, abstention fallback, and Prometheus metrics output.
