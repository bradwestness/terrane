# ext/weir/runtime

Live, capability-neutral (`Only: alloc`) **Weir Execution Engine** (`WeirEngine`) coupling a
validated `ext/weir/graph::WeirGraph` with live bounded stocks, flap-free `DampingGate` feedback
valves, exact mass-conservation routing, unified connector JSON envelopes (Kafka, NATS, AMQP,
HTTP webhooks, cron), SQL stock-snapshot emitters (SQLite/Postgres), and live RFC 8259 telemetry
snapshots.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `ext/weir/stock` (allow: `alloc`)
- `ext/weir/graph` (allow: `alloc`)

## Limits
- Wasm size: <= 56 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Max fn params: <= 8
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Construct a live `WeirEngine` via `engine_new(graph)` and route live connector events (Kafka, NATS, AMQP, HTTP webhooks, cron) through `engine_apply_signal_route` so damped valves shed bursts to DLQ and stock levels preserve exact mass conservation (`engine_is_conserved(eng) == true`).
- Persist durable stock checkpoints with `engine_sql_snapshot_ddl` + `engine_sql_snapshot_insert` over `ext/sqlite` or `ext/postgres`, and serve live dashboards via `ext/weir/ui`.

## Invariants
- `WeirEngine`: `0 <= node_count and node_count <= 64 and ticks >= 0 and total_injected >= 0 and total_sunk >= 0 and total_dlq >= 0 and total_gate_flips >= 0 and len(levels) >= 64 and len(gate_state) >= 64 and len(gate_tsf) >= 64`

## Behavior

### `engine_new(g: ext/weir/graph::WeirGraph) -> WeirEngine`
Validates `g` via `graph_validate` and initializes live stock levels and damping gates. Sets
`result.ok == false` if `g` is invalid.
- Returns `0 <= result.node_count <= 64 and result.ticks == 0 and result.total_injected == 0 and result.total_sunk == 0 and result.total_dlq == 0`
- Unchecked: `wraps graph_validate and initializes engine buffers; covered by ext/weir unit tests`

### `engine_stock_level(eng: WeirEngine, node_idx: int) -> int`
Returns the current live level (or cumulative sink/DLQ count) of `node_idx`, or `0` if out of range.
- Returns `(node_idx < 0 or node_idx >= eng.node_count) implies result == 0`
- Unchecked: `reads live levels buffer; covered by ext/weir unit tests`

### `engine_valve_gate_state(eng: WeirEngine, node_idx: int) -> int`
Returns the current damping gate state (`GATE_OPEN=0`, `GATE_THROTTLED=1`, `GATE_CLOSED=2`) of
`node_idx`, defaulting to `GATE_OPEN` (`0`) if out of range.
- Returns `0 <= result <= 2 and ((node_idx < 0 or node_idx >= eng.node_count) implies result == 0)`
- Unchecked: `reads live gate_state buffer; covered by ext/weir unit tests`

### `engine_step_gates(eng: WeirEngine) -> int`
Advances every damped `NODE_VALVE` in `eng` by one tick against its `EDGE_FEEDBACK` stock level
(enforcing hysteresis deadband and cooldown), returning the number of gate transitions on this tick.
- Returns `result >= 0 and eng.ok == old(eng.ok) and eng.node_count == old(eng.node_count)`
- Unchecked: `steps live feedback gates; covered by ext/weir unit tests`

### `engine_apply_signal_route(eng: WeirEngine, amount: int, valve_idx: int, dest_idx: int, dlq_idx: int) -> int`
Applies a live incoming signal of `amount` (`>= 0`) units through `valve_idx` toward `dest_idx`
(with fallback `dlq_idx`). If `valve_idx` is a damped valve currently in `GATE_CLOSED`, sheds the
entire `amount` to `dlq_idx`; if `dest_idx` is a bounded stock that overflows, admits up to headroom
and sheds overflow to `dlq_idx`; then steps all feedback gates. Returns the actual routed node index
(`dest_idx` or `dlq_idx`) or `-1` on invalid engine/amount.
- Returns `result >= -1 and ((not eng.ok or amount < 0 or amount > 1000000000) implies result == -1)`
- Unchecked: `mutates live stock/sink/DLQ buffers and steps feedback gates; covered by ext/weir unit tests`

### `engine_drain_stock(eng: WeirEngine, stock_idx: int, sink_idx: int, amount: int) -> int`
Drains up to `amount` (`>= 0`) available units from `NODE_STOCK` `stock_idx` into terminal
`NODE_SINK` `sink_idx`, preserving exact mass conservation and stepping feedback gates.
- Returns `result >= 0 and ((not eng.ok or amount <= 0) implies result == 0)`
- Unchecked: `drains live stock buffer into sink and steps feedback gates; covered by ext/weir unit tests`

### `engine_is_conserved(eng: WeirEngine) -> bool`
Verifies the live global conservation law `total_injected == sum(stock_deltas) + total_sunk + total_dlq`.
- Returns `(not eng.ok) implies not result`
- Unchecked: `computes exact live stock delta sum across nodes; covered by ext/weir unit tests`

### `engine_snapshot_json(eng: WeirEngine) -> bytes`
Serializes the complete live `WeirEngine` state (totals, `conserved`, per-node live levels,
utilization bps, gate states, and Mermaid topology) as RFC 8259 JSON.
- Returns `len(result) >= 2`
- Unchecked: `JSON telemetry serializer; covered by ext/weir unit tests`

### `engine_envelope_json(source_kind: bytes, channel: bytes, key: bytes, amount: int, dest_node: bytes, payload_json: bytes) -> bytes`
Formats a unified Weir connector event envelope (for Kafka, NATS, AMQP, HTTP webhooks, or Cron)
as RFC 8259 JSON.
- Returns `len(result) >= 2`
- Unchecked: `JSON connector envelope builder; covered by ext/weir unit tests`

### `engine_sql_snapshot_ddl() -> bytes`
Returns portable SQLite/PostgreSQL `CREATE TABLE IF NOT EXISTS weir_stock_snapshots (...)` DDL
for durable stock-checkpoint persistence.
- Returns `len(result) >= 32`
- Unchecked: `constant portable SQL DDL; covered by ext/weir unit tests`

### `engine_sql_snapshot_insert(eng: WeirEngine, ts_ms: int) -> bytes`
Formats a portable SQL `INSERT INTO weir_stock_snapshots ...` statement capturing the live
conservation and JSON snapshot state at timestamp `ts_ms`.
- Returns `len(result) >= 32`
- Unchecked: `SQL INSERT builder with single-quote escaping; covered by ext/weir unit tests`

### `engine_restore_stock(eng: WeirEngine, node_id: bytes, level: int) -> bool`
Restores live `NODE_STOCK` `node_id` to `level` (clamped to `[min_level, max_level]`), adjusting
`total_injected` by the exact delta so `engine_is_conserved(eng)` remains `true`, and steps
feedback damping gates. Returns `false` if `not eng.ok` or `node_id` is not a `NODE_STOCK`.
- Returns `(not eng.ok) implies not result`
- Unchecked: `restores persisted stock checkpoint level into live WeirEngine; covered by ext/weir unit tests`

### `engine_restore_snapshot_json(eng: WeirEngine, snapshot_json: bytes) -> int`
Restores stock levels from a JSON snapshot previously serialized by `engine_snapshot_json` (or
loaded from `weir_stock_snapshots`), returning the count of restored stocks (`>= 0`) while
preserving exact mass conservation (`engine_is_conserved(eng) == true`).
- Returns `result >= 0`
- Unchecked: `parses persisted JSON stock snapshot levels into live WeirEngine; covered by ext/weir unit tests`
