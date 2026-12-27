# ext/weir/tests/weir_envelope_suite

Pure (`Only: alloc`) unit tests for `ext/weir/envelope`: verifies the Mermaid `stateDiagram-v2`
worker resilience FSM (`Starting` -> `Healthy` -> `Backoff` -> `CircuitOpen` -> `Healthy`, plus
`Fatal` / `Stopped` terminality), `WorkerPolicy` clamping, `RouteResult` builders, and RFC 8259
`envelope_to_json` serialization.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `ext/weir` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 2 MB
- Fuel: <= 5,000,000
- Overflow: checked

## Tests

### `test_envelope_fsm_policy_and_json() -> bool`
Verifies every worker FSM transition, terminal state invariants, `worker_policy_new` clamping,
`route_result_new` / `route_result_dlq`, and `envelope_to_json`.
