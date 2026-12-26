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
- **`ext/weir/runtime` (`Only: alloc`):** Live `WeirEngine` state machine coupling a validated
  `WeirGraph` with live bounded stocks, hysteresis/cooldown valve gates, conserved event routing,
  unified connector JSON envelopes (Kafka/NATS/AMQP/webhooks/cron), SQL snapshot DDL/INSERT
  emitters, and live RFC 8259 telemetry snapshots.
- **`ext/weir/ui` (`Only: alloc`):** Zero-Node **Pave** Control-Plane Dashboard & SSE renderer
  with inline Lucide SVG icons, live stock utilization bars, damping gate badges, conservation
  status, Mermaid topology view, and ready-to-serve HTTP/1.1 + `text/event-stream` responses.
- **`ext/weir/cache` (`Only: alloc`):** FusionCache-style L1/L2 + Backplane Valve Cache built over
  `ext/cache/{l1,backplane,hybrid}` for horizontally scaled multi-pod Weir consumers (avoiding
  redundant DB lookups per event while supporting instant cross-pod key and tag cache busting).
- **`ext/weir/otel` (`Only: alloc, async, clock, io, rng`):** End-to-end distributed OpenTelemetry
  tracing (`Signal` `CONSUMER` -> `Valve` `INTERNAL` -> `Stock`/`Sink`/`DLQ` `PRODUCER` linked by
  W3C `traceparent`), lock-free Weir latency histograms, per-stock utilization gauges, unified
  Prometheus `/metrics` (merging Weir + per-stock + process runtime + optional `ext/cache/otel`),
  and batched OTLP/HTTP JSON export via `ext/otel/otlp::MetricBatch`.

## Permissions
- Only: `alloc, async, clock, io, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/html` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `ext/cache` (allow: `alloc`)
- `ext/otel` (allow: `alloc, async, clock, io, rng`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked
