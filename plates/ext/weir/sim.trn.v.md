# ext/weir/sim

Deterministic in-memory **"What-If" System-Dynamics Simulator** (`Only: alloc`) for validated
`ext/weir/graph::WeirGraph` topologies. Steps bounded `Stock`s, hysteresis/cooldown `DampingGate`
feedback loops, and weighted flow/DLQ edges over discrete ticks with exact conservation verification
(`total_injected == sum(stock_deltas) + total_sunk + total_dlq`) and RFC 8259 JSON / RFC 4180 CSV
trajectory exporters.

## Constants
- `SIM_MAX_TICKS = 1000`
- `SIM_MAX_INFLOW = 1000000`
- `CURVE_CONSTANT = 0`
- `CURVE_STEP_BURST = 1`
- `CURVE_RAMP = 2`
- `CURVE_SINE = 3`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `ext/weir/stock` (allow: `alloc`)
- `ext/weir/graph` (allow: `alloc`)

## Limits
- Wasm size: <= 48 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Max fn params: <= 8
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Run `sim_run_constant` or `sim_run_schedule` against every `WeirGraph` topology to test spike/backpressure behavior and confirm `result.conserved == true` before deploying live connectors.

## Invariants
- `SimResult`: `0 <= ticks and ticks <= 1000 and 0 <= node_count and node_count <= 64 and total_injected >= 0 and total_sunk >= 0 and total_dlq >= 0 and total_gate_flips >= 0`

## Behavior

### `sim_run_schedule(g: ext/weir/graph::WeirGraph, ticks: int, inflow_schedule: buf) -> SimResult`

Validates `g` via `graph_validate` and executes a deterministic `ticks`-step (`1..=1000`) system
dynamics simulation using per-tick signal inflow `inflow_schedule[t]` (`0..=1000000`). Returns
`result.ok == false` if `g` fails validation or arguments are out of range; otherwise records
per-tick trajectories, gate flips, and exact conservation status (`result.conserved`).

- Returns `(ticks < 1 or ticks > 1000 or len(inflow_schedule) < ticks) implies not result.ok`

### `sim_run_constant(g: ext/weir/graph::WeirGraph, ticks: int, inflow_per_tick: int) -> SimResult`

Convenience wrapper running `sim_run_schedule` with constant `inflow_per_tick` (`0..=1000000`)
for `ticks` (`1..=1000`) steps.

- Returns `(ticks < 1 or ticks > 1000 or inflow_per_tick < 0 or inflow_per_tick > 1000000) implies not result.ok`

### `sim_level_at(res: SimResult, tick: int, node_idx: int) -> int`

Returns the recorded level (or cumulative sink/DLQ count) of `node_idx` at `tick`, or `0` if out
of range.

- Returns `(tick < 0 or tick >= res.ticks or node_idx < 0 or node_idx >= res.node_count) implies result == 0`
- Unchecked: `reads history_levels snapshot slot; covered by ext/weir unit tests`

### `sim_result_to_json(g: ext/weir/graph::WeirGraph, res: SimResult) -> bytes`

Serializes a `SimResult` (totals, `conserved`, `gate_flips`, `final_levels`, and per-tick `series`)
as a compact RFC 8259 JSON object.

- Returns `len(result) >= 2`
- Unchecked: `JSON trajectory serializer; covered by ext/weir unit tests`

### `sim_result_to_csv(g: ext/weir/graph::WeirGraph, res: SimResult) -> bytes`

Exports per-tick node trajectories as RFC 4180 CSV (`tick,<node_0>,<node_1>,...\n`).

- Returns `len(result) >= 5`
- Unchecked: `CSV trajectory exporter; covered by ext/weir unit tests`

### `sim_build_curve_schedule(ticks: int, base_inflow: int, curve_kind: int) -> buf`

Builds a deterministic per-tick inflow schedule (`len(result) == clamp(ticks, 1, 1000)`) for
`CURVE_CONSTANT` (`0`), `CURVE_STEP_BURST` (`1`, 3x surge across the middle third), `CURVE_RAMP`
(`2`, linear ramp `0 -> 2x`), or `CURVE_SINE` (`3`, 8-phase oscillation between `0.5x` and `1.5x`).

- Returns `len(result) >= 1 and len(result) <= 1000`

### `sim_run_curve(g: ext/weir/graph::WeirGraph, ticks: int, base_inflow: int, curve_kind: int, outage_start: int, outage_end: int, damping_enabled: bool) -> SimResult`

Executes a deterministic multi-curve simulation over `ticks` (`1..=1000`) with optional downstream
sink-outage window `[outage_start, outage_end)` (pausing stock drain while preserving exact mass
conservation) and optional hysteresis `damping_enabled` toggle for side-by-side A/B damping diffs.

- Returns `(ticks < 1 or ticks > 1000 or base_inflow < 0 or base_inflow > 1000000) implies not result.ok`
