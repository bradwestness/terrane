# orderhub/tests/orderhub_suite

Deterministic `Only: alloc` unit and invariant test suite for **Northstar Wholesale B2B Order Hub
(`examples/orderhub`)**, verifying:
- Overflow-safe tiered wholesale volume discounts (`0% / 5% / 10% / 15%`) and exact conservation of
  money (`subtotal - discount + tax == total`)
- Z3-verified B2B order routing dominance (blocked buyer, `risk >= 75`, and credit-limit breach ->
  `ROUTE_CREDIT_HOLD`; `$25,000+` bulk and out-of-stock -> `ROUTE_OPS_REVIEW`; clean in-stock ->
  `ROUTE_FULFILL`; borderline / rush-note -> `ROUTE_UNDECIDED`)
- Multi-source Weir topology validation (`graph_validate`) and burst-simulation conservation
  (`conserved == true` with hysteresis damping gate flips)
- Closed-world decision gate thresholds (`orderhub_decision_choices` + `orderhub_decision_policy` +
  `ext/decision/core::evaluate_gate`): high-confidence VIP expedite -> `fulfillment_queue`,
  high-confidence chargeback risk -> `credit_hold`, ambiguous scores -> safe abstention to
  `ops_review`, and scorer error -> deterministic fallback to `ops_review`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/json` (allow: `alloc`)
- `ext/decision` (allow: `alloc`)
- `ext/weir` (allow: `alloc`)
- `orderhub/core` (allow: `alloc`)
- `orderhub/weir` (allow: `alloc`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Overflow: checked

## Tests

### `test_pricing_discounts_and_conservation() -> bool`
Verifies wholesale volume discount brackets, overflow-safe total calculation, and exact
conservation `subtotal - discount + tax == total`.

### `test_order_rule_dominance_and_json_roundtrip() -> bool`
Verifies blocked-buyer / credit-limit / high-risk dominance, `$25,000+` bulk & out-of-stock
protection, clean auto-fulfill, borderline handoff to `ROUTE_UNDECIDED`, and RFC 8259 JSON
parsing/enrichment.

### `test_weir_topology_and_burst_conservation() -> bool`
Verifies that `build_orderhub_topology` passes `graph_validate`, has 11 nodes and 12 edges, and
preserves exact conservation (`conserved == true`) with backpressure damping under burst load.

### `test_decision_gate_confidence_and_abstention() -> bool`
Verifies `orderhub_decision_choices` + `orderhub_decision_policy` against `evaluate_gate`:
confident expedite routes to `fulfillment_queue`, confident fraud signal routes to `credit_hold`,
low-confidence / tight-margin scores abstain safely to `ops_review`, and scorer errors fall back
deterministically to `ops_review`.
