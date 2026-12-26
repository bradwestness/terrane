# ext/weir/tests/weir_cache_suite

Multi-pod Weir Valve Cache unit tests (`ext/weir/cache`): verifies hot pod-local L1 decision
lookup hits, cross-pod key and tag cache busting when a peer pod consumes a change-feed event,
self-origin loop suppression, and L2 outage Fail-Safe fallback.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/json` (allow: `alloc`)
- `ext/cache` (allow: `alloc`)
- `ext/weir` (allow: `alloc`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Overflow: checked

## Tests

### `test_weir_multipod_valve_cache_bust_and_failsafe() -> bool`
Simulates two k8s Weir pods (`pod-1` and `pod-2`) caching account risk profiles on a decision
valve: verifies L1 hits, cross-pod tag bust when `pod-1` handles a sanctions change event,
self-echo suppression on `pod-1`, and Fail-Safe stale fallback on `pod-2` when L2 errors.
