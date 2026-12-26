# ext/weir/tests/weir_phase1

Unit and system-dynamics invariant tests for Weir Phase 1 (`ext/weir/{stock,graph,sim}`):
bounded `Stock` accounting and atomic `stock_transfer` conservation, `DampingGate` hysteresis
and cooldown flap-freedom, `WeirGraph` structural verification across all error codes, Mermaid
and JSON topology exporters, and deterministic `SimResult` conservation & feedback damping.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/json` (allow: `alloc`)
- `ext/weir` (allow: `alloc`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Overflow: checked

## Tests

### `test_stock_bounds_and_atomic_transfer() -> bool`
Verifies bounded `Stock` inflows/outflows, clamped admission/drain, overflow/underflow rejections,
atomic `stock_transfer` conservation, utilization basis points, and RFC 8259 `stock_to_json`.

### `test_damping_gate_hysteresis_and_cooldown() -> bool`
Verifies `DampingGate` deadband stability, high-watermark trip to `GATE_CLOSED`, cooldown hold
preventing rapid oscillation, recovery at low watermark, and `damping_gate_allow_amount`.

### `test_graph_validation_rules_and_exporters() -> bool`
Verifies `WeirGraph` structural checks (`VALID_OK` on a damped feedback loop and every `ERR_*`
rejection), plus deterministic `graph_to_mermaid` and RFC 8259 `graph_to_json` output.

### `test_sim_conservation_and_feedback_damping() -> bool`
Verifies deterministic multi-tick spike/recovery simulation with exact mass conservation
(`conserved == true`), feedback gate closing/reopening under burst, DLQ shedding, and JSON/CSV
trajectory exports.
