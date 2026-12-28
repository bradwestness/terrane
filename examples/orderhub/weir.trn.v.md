# orderhub/weir

Weir multi-source topology, deterministic what-if simulator, hybrid probabilistic decision-valve
configuration (`ChoiceTable`, `GatePolicy`, calibrated offline scorer), and L1/L2 buyer credit-tier
cache (`Only: alloc`) for `examples/orderhub`.

## Constants
- `NODE_CHECKOUT_API = 0`
- `NODE_EDI_KAFKA = 1`
- `NODE_WAREHOUSE_NATS = 2`
- `NODE_ERP_PG_JOBS = 3`
- `NODE_ORDER_VALVE = 4`
- `NODE_FULFILLMENT_QUEUE = 5`
- `NODE_OPS_REVIEW = 6`
- `NODE_CREDIT_HOLD = 7`
- `NODE_FULFILLMENT_SINK = 8`
- `NODE_ERP_OUTBOX_SINK = 9`
- `NODE_ORDER_DLQ = 10`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `ext/cache` (allow: `alloc`)
- `ext/decision` (allow: `alloc`)
- `ext/weir` (allow: `alloc`)
- `orderhub` (allow: `alloc`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Max fn params: <= 8
- Max fn branches: <= 30
- Max file lines: <= 500
- Overflow: checked

## Behavior

### `build_orderhub_topology() -> ext/weir/graph::WeirGraph`
Constructs the 11-node, 12-edge `orderhub` Weir topology matching `examples/orderhub/topology.md`
(4 heterogeneous sources -> damped `order_valve` -> `fulfillment_queue` / `ops_review` / `credit_hold`
/ `order_dlq`, with damped backpressure feedback `ops_review -.-> order_valve`).
- Returns `0 <= result.node_count <= 16 and 0 <= result.edge_count <= 16`
- Unchecked: `constructs OrderHub WeirGraph topology; validated via graph_validate`

### `run_orderhub_sim(ticks: int, inflow: int) -> ext/weir/sim::SimResult`
Runs a deterministic constant-inflow what-if simulation over the `orderhub` Weir topology.
- Returns `(ticks < 1 or ticks > 1000 or inflow < 0 or inflow > 1000000) implies not result.ok`

### `orderhub_decision_choices() -> ext/decision/core::ChoiceTable`
Returns the closed-world 3-choice table (`fulfill_queue` floor 80%, `ops_review` floor 55%,
`credit_hold` floor 75%) used by `ext/weir/valve_decision` for borderline B2B purchase orders.
- Unchecked: `constructs static ChoiceTable; verified in orderhub_suite`

### `orderhub_decision_policy() -> ext/decision/core::GatePolicy`
Returns the Z3-verified confidence-gating policy (`min_confidence_bps = 7500`, `min_margin_bps = 1500`,
safe fallback `"ops_review"`).
- Unchecked: `constructs GatePolicy via gate_policy_new`

### `orderhub_offline_scorer() -> ext/decision/core::ScorerFn`
Returns a deterministic calibrated `ScorerFn` for offline demo/testing (or when `ORDERHUB_LLM_URL`
is not set) that scores borderline B2B orders by expedite note and risk score, demonstrating both
high-confidence routing and margin-based abstention to `ops_review`.
- Unchecked: `constructs pure offline ScorerFn closure; covered by orderhub_suite`

### `new_orderhub_credit_cache(pod_id: bytes) -> ext/weir/cache::WeirValveCache`
Creates a pod-scoped L1/L2 + Backplane `WeirValveCache` for buyer credit-tier lookups (64 entries,
30s L1 TTL, 5m Fail-Safe, L2 breaker threshold=3 / 15s cooldown).
- Returns `result.valve_node >= 0`
- Unchecked: `delegates to ext/weir/cache::weir_cache_new`
