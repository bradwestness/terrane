# ext/weir/graph

Typed **Stocks-and-Flows Topology Graph** (`WeirGraph`, `Only: alloc`) with static structural
verification (`graph_validate`) and deterministic Mermaid `flowchart LR` + RFC 8259 JSON exporters.

## Constants
- `NODE_SIGNAL = 0`
- `NODE_VALVE = 1`
- `NODE_STOCK = 2`
- `NODE_SINK = 3`
- `NODE_DLQ = 4`
- `EDGE_FLOW = 0`
- `EDGE_FEEDBACK = 1`
- `EDGE_DLQ = 2`
- `MAX_NODES = 64`
- `MAX_EDGES = 128`
- `VALID_OK = 0`
- `ERR_EMPTY_GRAPH = 1`
- `ERR_NO_SIGNAL = 2`
- `ERR_NO_DLQ = 3`
- `ERR_DANGLING_EDGE = 4`
- `ERR_VALVE_NO_OUT = 5`
- `ERR_VALVE_NO_DLQ = 6`
- `ERR_SINK_OUTGOING = 7`
- `ERR_UNDAMPED_CYCLE = 8`
- `ERR_UNREACHABLE_NODE = 9`
- `ERR_BAD_STOCK_BOUNDS = 10`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)

## Limits
- Wasm size: <= 48 KB
- Memory: <= 2 MB
- Fuel: <= 5,000,000
- Max fn params: <= 8
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Always validate every Weir topology with `graph_validate` before running a simulation or live connector loop so zero dangling routes, mandatory DLQ fallbacks on every decision valve, terminal sinks, valid stock bounds, full signal reachability, and feedback-loop damping are guaranteed.

## Invariants
- `WeirGraph`: `0 <= node_count and node_count <= 64 and 0 <= edge_count and edge_count <= 128 and len(node_meta) >= 512 and len(node_stock) >= 256 and len(node_gate) >= 192 and len(edge_meta) >= 768`

## Behavior

### `graph_new() -> WeirGraph`

Creates an empty typed `WeirGraph` with capacity for up to `64` nodes and `128` edges.

- Returns `result.node_count == 0 and result.edge_count == 0`

### `graph_find_node(g: WeirGraph, id: bytes) -> int`

Looks up a node index `0..g.node_count-1` by its identifier `id`, returning `-1` if absent.

- Returns `-1 <= result and result < g.node_count`
- Unchecked: `linear scan over arena-backed node IDs; covered by ext/weir unit tests`

### `graph_add_node(g: WeirGraph, id: bytes, label: bytes, kind: int, cap_mask: int, damped: bool) -> int`

Registers a typed node (`NODE_SIGNAL..NODE_DLQ`) in `g`, returning its assigned index `0..63` or
`-1` if `id` is empty/duplicate, `kind` is out of range, or `g` is full.

- Returns `-1 <= result and result < 64 and g.edge_count == old(g.edge_count) and (result >= 0 implies g.node_count == old(g.node_count) + 1) and (result < 0 implies g.node_count == old(g.node_count))`

### `graph_set_stock_bounds(g: WeirGraph, node_idx: int, initial: int, min_level: int, max_level: int, drain_rate: int) -> bool`

Configures initial level, `[min_level, max_level]` bounds, and per-tick outflow `drain_rate` for a
`NODE_STOCK` node. Returns `false` if `node_idx` is not a valid `NODE_STOCK` node.

- Returns `g.node_count == old(g.node_count) and g.edge_count == old(g.edge_count) and ((node_idx < 0 or node_idx >= g.node_count) implies not result)`
- Unchecked: `mutates node_stock descriptor slot; covered by ext/weir unit tests`

### `graph_set_gate_config(g: WeirGraph, node_idx: int, low_wm: int, high_wm: int, cooldown_ticks: int) -> bool`

Configures Schmitt-trigger hysteresis watermarks and cooldown ticks for a damped `NODE_VALVE`.

- Returns `g.node_count == old(g.node_count) and g.edge_count == old(g.edge_count) and ((node_idx < 0 or node_idx >= g.node_count or low_wm >= high_wm or cooldown_ticks < 1) implies not result)`
- Unchecked: `mutates node_gate descriptor slot; covered by ext/weir unit tests`

### `graph_add_edge(g: WeirGraph, from_idx: int, to_idx: int, edge_kind: int, label: bytes, weight: int) -> int`

Adds a directed typed edge (`EDGE_FLOW`, `EDGE_FEEDBACK`, or `EDGE_DLQ`) with positive routing
`weight` (`1..=10000`), returning its assigned index `0..127` or `-1` on invalid arguments/full graph.

- Returns `-1 <= result and result < 128 and g.node_count == old(g.node_count) and (result >= 0 implies g.edge_count == old(g.edge_count) + 1) and (result < 0 implies g.edge_count == old(g.edge_count))`

### `graph_node_id(g: WeirGraph, node_idx: int) -> bytes`

Returns the identifier slice of `node_idx`, or `""` if out of range.

- Returns `len(result) >= 0`
- Unchecked: `reads node ID slice from str_arena; covered by ext/weir unit tests`

### `graph_node_label(g: WeirGraph, node_idx: int) -> bytes`

Returns the human-readable label slice of `node_idx`, or `""` if out of range.

- Returns `len(result) >= 0`
- Unchecked: `reads node label slice from str_arena; covered by ext/weir unit tests`

### `graph_validate(g: WeirGraph) -> GraphReport`

Statically verifies all 10 structural invariants of `g`: non-empty, has entry `SIGNAL`, has `DLQ`
sink, valid edge endpoints, zero dangling `SIGNAL`/`VALVE` outputs, mandatory `EDGE_DLQ` fallback
on every `VALVE`, terminal `SINK`/`DLQ` nodes, valid stock bounds, full reachability from signals,
and cycle detection rejecting any undamped feedback cycle (`ERR_UNDAMPED_CYCLE`).

- Returns `0 <= result.code <= 10 and (g.node_count == 0 implies result.code == 1)`

### `graph_to_mermaid(g: WeirGraph) -> bytes`

Exports `g` as a deterministic Mermaid `flowchart LR` diagram with typed node shapes and labeled
flow / feedback / DLQ edges.

- Returns `len(result) >= 13`
- Unchecked: `Mermaid flowchart exporter; covered by ext/weir unit tests`

### `graph_to_json(g: WeirGraph) -> bytes`

Exports `g` as a compact RFC 8259 JSON topology document suitable for Pave control-plane dashboards
and MCP introspection.

- Returns `len(result) >= 2`
- Unchecked: `JSON topology serializer; covered by ext/weir unit tests`
