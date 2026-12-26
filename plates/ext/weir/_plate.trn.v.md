# ext/weir

Z3-verified **Stocks, Flows & Systems-Thinking framework** (`ext/weir`) — a sibling framework to
`ext/pave` that turns Mermaid `flowchart` topologies and VerifiedMark specs into verified,
single-binary event-flow systems with bounded stocks, flap-free damping valves, mandatory DLQ
fallbacks, and deterministic "what-if" system-dynamics simulation.

Provides:
- **`ext/weir/stock` (`Only: alloc`):** Bounded `Stock` primitives (`min_level <= level <= max_level`,
  exact accounting `level == initial + total_in - total_out`), atomic value-conserving transfers
  (`stock_transfer`), and Schmitt-trigger hysteresis + cooldown `DampingGate` valves for feedback
  control loops.
- **`ext/weir/graph` (`Only: alloc`):** Typed `WeirGraph` (`SIGNAL`/`VALVE`/`STOCK`/`SINK`/`DLQ`)
  topology builder with static verification (zero dangling routes, mandatory DLQ fallback on every
  decision valve, reachability, and cycle detection rejecting undamped feedback loops) plus Mermaid
  `flowchart LR` and RFC 8259 JSON exporters.
- **`ext/weir/sim` (`Only: alloc`):** Deterministic in-memory "what-if" system-dynamics simulator
  stepping stocks, feedback damping gates, and weighted flow edges over discrete ticks with exact
  conservation accounting and JSON / CSV trajectory exporters.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked
