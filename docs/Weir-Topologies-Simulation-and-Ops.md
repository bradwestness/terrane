# Weir Topologies, Burst Simulation & Production Ops

Beyond running individual workers, Weir lets you **declare your service's event topology as a readable Mermaid diagram**, verify structural safety rules at compile time, stress-test traffic spikes offline before deploying, and inspect live health, stock utilization, and traces from a built-in zero-Node dashboard.

---

## 1. Declaring a Topology in Mermaid (`topology.md`)

Weir maps five concrete service primitives onto standard Mermaid `flowchart` shapes and arrows:

| Primitive | Mermaid Syntax | What It Means & What Weir Verifies |
| :--- | :--- | :--- |
| **Signal** | `id(["Label [net]"])` | Entry point (Kafka topic, AMQP queue, NATS subject, webhook, cron poller, job queue). Every topology requires `>= 1` Signal and every Signal must connect downstream. |
| **Valve** | `id{"Label [damped 20..60 cd=2]"}` | Routing / rules / decision node. **Every Valve MUST declare a `==>` DLQ fallback edge.** Adding `[damped lo..hi cd=N]` attaches a Schmitt-trigger hysteresis + cooldown gate that prevents backpressure oscillation. |
| **Buffer (Stock)** | `id[("Label [0..100] init=0 drain=10")]` | Bounded in-flight queue, batch buffer, or ledger. Z3 proves `min_level <= level <= max_level` and exact accounting `level == initial + total_in - total_out`. |
| **Sink** | `id["Label [net]"]` | Terminal downstream output (topic, webhook, database write). Proved to have zero outgoing edges. |
| **Spillway (DLQ)** | `id[["Label [net]"]]` | Mandatory dead-letter, backpressure-shedding, or human-review sink. Terminal, reachable, and required on every Valve. |

### Arrow Types

- **`-->` / `-->|label @weight|`** (`EDGE_FLOW`): Normal weighted routing flow (default weight `1`).
- **`-.->` / `-.->|label|`** (`EDGE_FEEDBACK`): Backpressure observation from a Buffer back to a `[damped]` Valve. Any feedback cycle that does *not* pass through a `[damped]` Valve is rejected at build time (`ERR_UNDAMPED_CYCLE`).
- **`==>` / `==>|label|`** (`EDGE_DLQ`): Mandatory failure, overflow, or shedding spillway targeting a `[[DLQ]]` node.

### Example `topology.md`

```markdown
# Payments Weir Topology

## Permissions
- Only: `alloc, net`

```mermaid
flowchart LR
  payments_in(["Payments In [net]"]) -->|ingest| fraud_valve{"Fraud Valve [damped 20..60 cd=2]"}
  fraud_valve -->|review @1| review_queue[("Review Queue [0..100] init=0 drain=10")]
  fraud_valve -->|approve @3| approved_ledger[("Approved Ledger [0..10000] init=0 drain=50")]
  review_queue -->|cleared| settled_sink["Settled Sink [net]"]
  approved_ledger -->|settled| settled_sink
  review_queue -.->|backpressure| fraud_valve
  fraud_valve ==>|shed| payments_dlq[["Payments DLQ [net]"]]
```
```

---

## 2. Code Generation & Drift-Lock CI (`terrane gen weir`)

```bash
# Parse Mermaid, check structural invariants & ## Permissions ceiling, generate Plate + gen.lock
terrane gen weir topology.md --name payments_weir -o plates/payments_weir

# Prove every generated buffer bound, transfer, and topology invariant with Z3
terrane verify plates/payments_weir

# Fail closed in CI if topology.md or any generated file drifts out of sync
terrane gen --check plates/payments_weir topology.md
```

`terrane gen weir` rejects broken topologies **before writing any code** if:
- Any `Valve` is missing a `==>` DLQ spillway edge,
- Any feedback cycle lacks a `[damped]` Valve,
- Any node is unreachable from a `Signal` or any `Sink`/`DLQ` has outgoing edges,
- Any Buffer violates `min <= init <= max`, or
- Any node capability tag (`[net]`, `[fs]`, `[io]`, `[clock]`, `[rng]`, `[proc]`, `[http]`, `[db]`) exceeds `## Permissions`.

---

## 3. Offline Burst Simulation & Interactive `/simulate` UI

Before deploying new buffer sizes, drain rates, or hysteresis watermarks, simulate normal load and 5×–10× burst spikes deterministically via `ext/weir/sim` (`sim_run_constant`, `sim_run_schedule`):

```bash
# CLI simulation (JSON or CSV trajectory output)
terrane run examples/ruleflow -- simulate --ticks 20 --inflow 120 --format json
terrane run examples/ruleflow -- simulate --ticks 20 --inflow 120 --format csv
```

Or open **`/simulate`** in the built-in Control-Plane UI (`http://127.0.0.1:8090/simulate?ticks=20&inflow=120`) to run interactive What-If burst sweeps with preset buttons, peak buffer utilization bars, DLQ shed percentages, damping gate flip counts, and exact conservation verification (`total_injected == sum(buffer_deltas) + total_sunk + total_dlq`).

---

## 4. Live Hot-Reload (`terrane dev`)

While iterating on `topology.md`, `rules/*.trn.v.md`, or `.trn` handlers, run:

```bash
terrane dev . -- monitor --port 8090
```

`terrane dev` watches `topology.md`, `rules/`, `.trn.v.md`, and `.trn`, mechanically re-validates `topology.md` (and auto-regenerates `terrane gen weir`-managed plates when `gen.lock` is present) before every rebuild, and keeps the last known-good server running if an edit breaks a DLQ, cycle, or permission ceiling.

---

## 5. End-to-End OpenTelemetry, Prometheus `/metrics` & Control-Plane UI

### Distributed Tracing (`ext/weir/otel`)
- Propagates W3C `traceparent` across Kafka, AMQP, NATS, HTTP webhooks, and downstream sinks (`weir_span_start_signal` -> `weir_span_start_valve` -> `ext/cache/otel` / `ext/otel/db` -> `weir_span_start_sink` -> `weir_span_finish_flow`).
- Tracks `weir_event_duration_ms` histograms, `weir_otel_max_stock_util_bps` gauges, and `weir_otel_conserved` (`1` = exact conservation holds).
- Exports batched OTLP/HTTP JSON metrics and spans (`weir_otel_export_otlp_json`).

### Unified Prometheus `/metrics`
One `/metrics` endpoint merges:
- **Worker & sink isolation metrics (`ext/weir/host`):** `weir_worker_state`, `weir_worker_restarts_total`, `weir_worker_events_total`, `weir_sink_delivered_total`, `weir_sink_dlq_shed_total`, `weir_sink_retries_total`.
- **Decision valve metrics (`ext/weir/valve_decision`):** `weir_decision_total{valve,outcome}`, `weir_decision_rules_shortcircuit_total`, `weir_decision_latency_ms_total`, `weir_decision_last_confidence_bps`, `weir_decision_last_margin_bps`.
- **Cache & engine metrics (`ext/weir/otel`, `ext/cache/otel`):** buffer utilization, gate flips, L1/L2 hit ratios, and process RSS/runtime counters.

### Zero-Node Control-Plane Dashboard (`ext/weir/ui`)
Served automatically by `ext/weir/http_host` (or directly via `ui::ui_http_response`):
- `GET /` — Live dashboard with inline Lucide SVG icons, buffer fill bars, gate state badges, conservation indicator, and Mermaid topology view.
- `GET /events` — Live Server-Sent Events (`text/event-stream`) snapshot stream.
- `GET /simulate` & `GET /api/simulate` — Interactive What-If burst simulator.
- `GET /api/snapshot`, `GET /api/topology`, `GET /api/mermaid`, `GET /api/workers` — Machine-readable JSON & Mermaid endpoints.
