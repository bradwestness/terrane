# ext/weir/tests/weir_host_suite

Native unit test suite for `ext/weir/envelope` and `ext/weir/host`: verifies the worker resilience
FSM (`Starting` -> `Healthy` -> `Backoff` -> `CircuitOpen` -> `Healthy`, plus `Fatal` / `Stopped`
terminality), `WorkerPolicy` clamping, thread-safe `WeirHost` multi-sink registration, per-sink
circuit-breaker tripping with automatic DLQ shedding, fault-isolated transient worker recovery,
fatal worker isolation, criticality-aware `/readyz` semantics, and `/api/workers` + Prometheus
exposition.

## Permissions
- Only: `alloc, async, clock, fs, io, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/async` (allow: `alloc, async`)
- `std/time` (allow: `alloc, clock`)
- `ext/host` (allow: `alloc, async, clock, fs, http, io, net, rng`)
- `ext/weir` (allow: `alloc, async, clock, fs, io, net, rng`)

## Limits
- Wasm size: <= 192 KB
- Memory: <= 8 MB
- Fuel: <= 20,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Tests

### `test_envelope_fsm_and_policy() -> bool`
Verifies `worker_fsm_step`, `worker_state_is_terminal`, `worker_policy_new` clamping, and
`envelope_to_json`.

### `test_host_sink_breaker_dlq_and_worker_isolation() -> bool`
Verifies `weir_host_new`, multi-sink registration, healthy delivery, downstream sink outage
tripping the per-sink circuit breaker and automatically shedding to DLQ, fault-isolated transient
worker backoff/recovery, fatal worker isolation, `/api/workers` JSON, and Prometheus metrics.
