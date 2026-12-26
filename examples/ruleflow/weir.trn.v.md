# examples/ruleflow/weir

Weir stocks-and-flows topology, live `WeirEngine` bridge, deterministic what-if simulator, and
zero-Node Pave control-plane dashboard integration (`Only: alloc`) for `examples/ruleflow`.

## Constants
- `NODE_PAYMENTS_IN = 0`
- `NODE_FRAUD_VALVE = 1`
- `NODE_APPROVED_LEDGER = 2`
- `NODE_SETTLEMENT_LEDGER = 3`
- `NODE_REVIEW_QUEUE = 4`
- `NODE_QUARANTINE_VAULT = 5`
- `NODE_SETTLED_SINK = 6`
- `NODE_PAYMENTS_DLQ = 7`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `ext/cache` (allow: `alloc`)
- `ext/weir` (allow: `alloc`)

## Limits
- Wasm size: <= 96 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Max fn params: <= 8
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Behavior

### `route_to_weir_node(route: int) -> int`
Maps canonical `examples/ruleflow/engine` route code `0..=4` to the corresponding Weir stock or
DLQ node index (`2..=5` or `7`).
- Returns `2 <= result <= 7 and result != 6`

| route | returns |
| --- | --- |
| 0 | 2 |
| 1 | 3 |
| 2 | 4 |
| 3 | 5 |
| 4 | 7 |

### `build_ruleflow_topology() -> ext/weir/graph::WeirGraph`
Constructs the 8-node, 10-edge RuleFlow Weir topology matching `examples/ruleflow/topology.md`
(with `review_queue -.-> fraud_valve` damped feedback loop and mandatory `fraud_valve ==> payments_dlq`
fallback).
- Returns `0 <= result.node_count <= 8 and 0 <= result.edge_count <= 10`
- Unchecked: `constructs RuleFlow WeirGraph topology; validated via graph_validate`

### `new_ruleflow_engine() -> ext/weir/runtime::WeirEngine`
Initializes a live `WeirEngine` backed by `build_ruleflow_topology()`.
- Returns `0 <= result.node_count <= 64 and result.ticks == 0`
- Unchecked: `wraps engine_new(build_ruleflow_topology())`

### `apply_route_to_weir(we: ext/weir/runtime::WeirEngine, route: int) -> int`
Records an evaluated RuleFlow route (`0..=4`) into the live `WeirEngine` (1 unit per payment event,
routed through `NODE_FRAUD_VALVE` to the target stock or `NODE_PAYMENTS_DLQ`, preserving exact conservation).
- Returns `result >= -1`
- Unchecked: `routes decision into live WeirEngine; verified by unit & E2E suites`

### `run_ruleflow_sim(ticks: int, inflow: int) -> ext/weir/sim::SimResult`
Runs a deterministic constant-inflow what-if simulation over the RuleFlow Weir topology.
- Returns `(ticks < 1 or ticks > 1000 or inflow < 0 or inflow > 1000000) implies not result.ok`

### `render_ruleflow_ui(path: bytes, we: ext/weir/runtime::WeirEngine) -> bytes`
Renders the zero-Node Pave control-plane HTTP/1.1 response (HTML dashboard, `/partials/stocks`,
`/api/snapshot`, `/api/topology`, `/api/mermaid`, `/events` SSE) for `we`.
- Returns `len(result) >= 32`
- Unchecked: `delegates to ext/weir/ui::ui_http_response`

### `new_ruleflow_valve_cache(pod_id: bytes) -> ext/weir/cache::WeirValveCache`
Creates a pod-scoped L1/L2 + Backplane `WeirValveCache` bound to `NODE_FRAUD_VALVE` (64 entries,
30s L1 TTL, 5m Fail-Safe, L2 circuit breaker threshold=3 / 15s cooldown) for cross-pod account
lookup caching and sanctions cache busting.
- Returns `result.valve_node == 1`
- Unchecked: `delegates to ext/weir/cache::weir_cache_new`
