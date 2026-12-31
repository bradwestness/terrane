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
- **`ext/weir/envelope` (`Only: alloc`):** Unified cross-protocol `SignalEnvelope`, `RouteResult`,
  Z3-proved bounded `WorkerPolicy`, and exhaustively verified Mermaid `stateDiagram-v2` worker
  resilience FSM (`STARTING`/`HEALTHY`/`BACKOFF`/`CIRCUIT_OPEN`/`FATAL`/`STOPPED`).
- **`ext/weir/dlq` (`Only: alloc`):** Bounded fixed-capacity dead-letter ring buffer (`WeirDlq`)
  capturing shed/failed events with monotonic IDs, RFC 8259 JSON inspection (`dlq_list_json`), and
  single-item or batch replay extraction (`dlq_take_by_id`, `dlq_pop_oldest`).
- **`ext/weir/dedup` (`Only: alloc`):** Bounded fixed-capacity TTL inbound idempotency guard
  (`WeirDedup`) using dual 64-bit hashes (128-bit key fingerprint) with zero unbounded arena growth
  to drop duplicate webhook/broker deliveries within a configurable window.
- **`ext/weir/host` (`Only: alloc, async, clock, fs, io, net, rng`):** Headless, fault-isolated
  multi-source / multi-sink `WeirHost` service runtime combining pluggable background source
  workers (each on its own OS thread with independent `CircuitBreaker` + AWS full-jitter backoff),
  per-sink breakers with automatic DLQ shedding, built-in cron/interval pollers, and lock-free
  JSON + Prometheus worker/sink telemetry (`~45 KB` Wasm, zero `ext/http` dependency).
- **`ext/weir/http_host` (`Only: alloc, async, clock, fs, io, net, rng`):** Optional unified HTTP
  server layering custom application API routes, `POST /webhooks/:id`, `/healthz`,
  criticality-aware `/readyz`, `/api/workers`, `/metrics`, and the zero-Node Weir Control-Plane UI
  on top of `WeirHost` + `ext/http/app`.
- **`ext/weir/conn_http`, `ext/weir/conn_kafka`, `ext/weir/conn_amqp`, `ext/weir/conn_nats`, `ext/weir/conn_servicebus`, `ext/weir/conn_jobs`, `ext/weir/conn_pg_jobs`, `ext/weir/conn_stratadb`:**
  Thin, opt-in protocol connector adapters bridging outbound HTTP webhooks, `ext/kafka`,
  `ext/amqp`, `ext/nats`, `ext/servicebus` (Azure Service Bus AMQP 1.0), `ext/jobs` (SQLite
  and PostgreSQL `FOR UPDATE SKIP LOCKED` durable queues & transactional outbox), and **StrataDB**
  (Connect/HTTP-JSON change-feed `SourcePollFn` with consumer-group checkpointing and UUIDv7
  idempotent document `SinkWriteFn`) directly into `WeirHost` sources and sinks without coupling
  unused broker clients into your binary.
- **`ext/weir/valve_decision` (`Only: alloc, async, clock, fs, io, net, rng`):** Pluggable
  probabilistic decision-model and rules-first hybrid `ValveRouterFn` adapter over
  `ext/decision/core` with Z3-verified confidence/margin gating, safe fallback routing, and
  lock-free Prometheus metrics (`weir_decision_*`).
- **`ext/weir/testing` (`Only: alloc`):** Zero-socket deterministic in-memory `WeirTestHarness`
  for unit testing topologies, virtual clocks, tripped sinks, TTL dedup, DLQ replay, and mass
  conservation inside `terrane test`.
- **`ext/weir/batch` (`Only: alloc`):** Conservation-preserving micro-batch sink accumulator
  (`WeirBatcher`) flushing on `max_count` or `flush_interval_ms` while proving exact item & unit
  conservation.
- **`ext/weir/delay` (`Only: alloc`):** Bounded material-delay / delayed-retry queue
  (`WeirDelayQueue`) and `256`-slot per-key token-bucket valve limiter (`KeyRateLimiter`).
- **`ext/weir/persist` (`Only: alloc, fs, io`):** Crash-surviving embedded SQLite DLQ store (with
  `attempt_count`, `max_attempts`, and automatic poison-pill tagging) and automatic `WeirEngine`
  stock checkpoint save/restore.

## Permissions
- Only: `alloc, async, clock, fs, http, io, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/async` (allow: `alloc, async`)
- `std/crypto` (allow: `alloc, rng`)
- `std/html` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/time` (allow: `alloc, clock`)
- `std/http` (allow: `alloc, net`)
- `std/net` (allow: `alloc, fs, net`)
- `ext/cache` (allow: `alloc`)
- `ext/otel` (allow: `alloc, async, clock, io, rng`)
- `ext/resilience` (allow: `alloc, clock, rng`)
- `ext/host` (allow: `alloc, async, clock, fs, http, io, net, rng`)
- `ext/http` (allow: `alloc, async, clock, fs, http, io, net, rng`)
- `ext/kafka` (allow: `alloc, clock, fs, net, rng`)
- `ext/amqp` (allow: `alloc, clock, fs, net, rng`)
- `ext/servicebus` (allow: `alloc, clock, fs, net, rng`)
- `ext/nats` (allow: `alloc, clock, fs, net, rng`)
- `ext/sqlite` (allow: `alloc, fs, io`)
- `ext/postgres` (allow: `alloc, clock, fs, net, rng`)
- `ext/jobs` (allow: `alloc, async, clock, fs, http, io, net, rng`)
- `ext/decision` (allow: `alloc, async, clock, fs, io, net, rng`)

## Limits
- Wasm size: <= 352 KB
- Memory: <= 16 MB
- Fuel: <= 50,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked
