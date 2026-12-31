# ext/weir/tests/weir_v1_2_suite

Offline unit test suite verifying Weir 1.2.0 QoL batteries:
- `ext/weir/testing` zero-socket `WeirTestHarness` (inject, dedup + virtual clock, trip/recover sink, DLQ replay, conservation)
- `ext/weir/batch` conservation-preserving `WeirBatcher` (count & time triggers, JSON drain)
- `ext/weir/delay` `WeirDelayQueue` (earliest-due ordering) and `KeyRateLimiter` (per-key fairness & refill)
- `ext/host/cron::cron_next_after_tz` DST-safe IANA scheduling (`America/Chicago` spring-forward & fall-back + bare-offset rejection)

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `ext/host` (allow: `alloc`)
- `ext/weir/graph` (allow: `alloc`)
- `ext/weir/sim` (allow: `alloc`)
- `ext/weir/runtime` (allow: `alloc`)
- `ext/weir/ui` (allow: `alloc`)
- `ext/weir/envelope` (allow: `alloc`)
- `ext/weir/testing` (allow: `alloc`)
- `ext/weir/batch` (allow: `alloc`)
- `ext/weir/delay` (allow: `alloc`)

## Limits
- Wasm size: <= 144 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Overflow: checked

## Tests

### `test_weir_testing_harness() -> bool`
Verifies zero-socket `WeirTestHarness` routing, virtual-clock dedup expiration, sink tripping into
DLQ, sink recovery + DLQ replay, and mass conservation.

### `test_weir_batch_and_delay_limiter() -> bool`
Verifies `WeirBatcher` count/interval flush & conservation, `WeirDelayQueue` earliest-due popping,
and `KeyRateLimiter` per-tenant token isolation and refill.

### `test_weir_iana_tz_cron_dst() -> bool`
Verifies `cron_next_after_tz` & `cron_matches_tz` across `America/Chicago` spring-forward (23h day)
and fall-back (25h day), skipped gap handling (`02:30`), and bare offset rejection (`"-06:00"`).

### `test_weir_multi_curve_sim_and_ops_ui_v2() -> bool`
Verifies `sim_run_curve` (`CURVE_STEP_BURST`, `CURVE_RAMP`, `CURVE_SINE`, sink-outage window,
damped vs undamped A/B comparison), live inline `ui_topology_svg`, `ui_ops_panel_v2_html` (DLQ
table + Replay/Discard + Send Test Event form), and multi-curve `ui_simulate_curve_html`.
