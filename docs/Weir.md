# Weir — Verified Stocks, Flows & Systems-Thinking Framework

**Weir** (`plates/ext/weir` + `terrane gen weir`) is Terrane's sibling framework to **[[Pave Web Framework|Pave-Web-Framework]]** for building Z3-verified event-flow, backpressure, and systems-thinking applications. Instead of scattering queues, circuit breakers, DLQs, and ledger accounting across ad-hoc imperative handlers, you author a human-readable **Mermaid `flowchart`** topology and **VerifiedMark** contracts (`.trn.v.md`), simulate bursts offline before deploying, and run a single bare-metal binary with live conservation checks and a zero-Node Pave control-plane dashboard.

> **Spec-first workflow:** Humans author the Mermaid topology (`topology.md`), `## Permissions` ceilings, and business rule specs (`rules/*.trn.v.md`). `terrane init <name> --weir` installs a bundled **Weir Architect** agent skill + MCP oracle (`terrane_weir_validate`, `terrane_weir_simulate`) so your coding agent interviews you, stress-tests bursts before generating code, and wires everything to Z3 verification.

---

## Quick Start & Agent-Assisted Setup (`terrane init --weir`)

Scaffold a complete, Z3-verifiable Weir project in one command:

```bash
terrane init order-flow --weir
cd order-flow
terrane verify .
terrane test .
terrane run . -- demo
terrane run . -- simulate --ticks 20 --inflow 25
terrane run . -- monitor --port 8090
```

`terrane init <name> --weir` generates:
- **`topology.md`** — starter Mermaid flowchart (`Signal -> [damped] Valve -> Stock -> Sink` + `==>` `DLQ` + `-.->` feedback)
- **`rules/high_priority.trn.v.md`** — starter 1-file-per-rule VerifiedMark spec (`ext/rules`)
- **`weir.trn.v.md` & `main.trn.v.md`** — pre-wired `demo`, `simulate`, and `monitor` (Pave Control-Plane UI + unified Weir/Cache/Runtime `/metrics` + OTLP `/api/traces`)
- **`tests/weir_suite.trn.v.md`** — native tests proving topology validity and simulation mass conservation
- **`.mcp.json`, Weir-aware `AGENTS.md`, and `.agents/skills/weir-architect/SKILL.md`** — teaches any coding agent to guide you through an interactive systems-thinking design loop:
  1. **Interview:** Clarifies Signals (Kafka/NATS/AMQP/webhook/cron), Valve rules & invariants, Stock capacities/damping thresholds, multi-pod L1/L2 caching (`ext/weir/cache`), and Sinks/OTel.
  2. **Validate & stress-test via MCP before coding:** Calls `terrane_weir_validate` (structural + capability ceiling check with actionable `fix_hint`s) and `terrane_weir_simulate` (normal + burst inflow reports with `peak_util_bps`, `dlq_shed_bps`, `total_gate_flips`, and `conserved`).
  3. **Generate, prove & launch:** Runs `terrane gen weir`, authors per-rule specs, iterates until `terrane verify` + `terrane test` pass 100%, and starts `monitor`.

---

## Core Mental Model (Stocks & Flows)

Weir maps classic systems-thinking primitives directly onto typed Mermaid flowchart shapes and edge arrows:

| Primitive | Mermaid Syntax | Meaning & Mechanical Guarantee |
| :--- | :--- | :--- |
| **Signal** | `id(["Label [net]"])` | Entry event stream (Kafka topic, NATS subject, AMQP queue, HTTP webhook, or cron tick). Every topology requires `>= 1` Signal and every Signal must route to an outgoing flow. |
| **Valve** | `id{"Label [damped 20..60 cd=2]"}` | Decision / routing node (`ext/rules` or `ext/cel`). **Every Valve MUST declare a `==>` DLQ fallback edge.** Marking `[damped lo..hi cd=N]` attaches a Schmitt-trigger hysteresis + cooldown `DampingGate` that breaks feedback cycles. |
| **Stock** | `id[("Label [0..100] init=0 drain=10")]` | Bounded accumulator, queue, vault, or ledger. Z3 proves `min_level <= level <= max_level` and exact accounting `level == initial + total_in - total_out` at compile time. |
| **Sink** | `id["Label [net]"]` | Terminal downstream output (external topic, database write, webhook). Proved to have **zero outgoing edges**. |
| **DLQ** | `id[["Label [net]"]]` | Mandatory dead-letter / backpressure shedding sink. Terminal, reachable, and required for every Valve. |

### Edge Kinds

- **`-->` / `-->|label @weight|`** (`EDGE_FLOW`): Normal weighted flow routing (default weight `1`).
- **`-.->` / `-.->|label|`** (`EDGE_FEEDBACK`): Feedback observation edge from a `Stock` back to a `[damped]` `Valve`. Any directed cycle that does **not** pass through a `[damped]` Valve is rejected at build time (`ERR_UNDAMPED_CYCLE`).
- **`==>` / `==>|label|`** (`EDGE_DLQ`): Mandatory failure / overflow / backpressure shedding edge targeting a `[[DLQ]]` node.

---

## Modules in `plates/ext/weir` (`Only: alloc`)

All five modules in `ext/weir` are strictly **`Only: alloc`** (zero ambient `net`, `fs`, `io`, `clock`, or `rng`), so your topology logic, stock math, what-if simulator, live state engine, and Pave UI HTML/SSE renderers remain 100% pure, deterministic, and offline-testable while your application wires capability-scoped connectors (`ext/kafka`, `ext/nats`, `ext/amqp`, `ext/http/app`, `ext/sqlite`, `ext/postgres`, `ext/resilience`) at the outer boundary.

| Module | Role | Key Exports |
| :--- | :--- | :--- |
| **`ext/weir/stock`** | Bounded stocks, atomic transfers & flap-free damping valves | `stock_new`, `stock_inflow`, `stock_outflow`, `stock_inflow_clamped`, `stock_outflow_clamped`, `stock_transfer`, `stock_utilization_bps`, `damping_gate_new`, `damping_gate_step`, `damping_gate_allow_amount`, `stock_to_json` |
| **`ext/weir/graph`** | Typed `WeirGraph` builder, static structural verifier & exporters | `graph_new`, `graph_add_node`, `graph_set_stock_bounds`, `graph_set_gate_config`, `graph_add_edge`, `graph_validate`, `graph_to_mermaid`, `graph_to_json` |
| **`ext/weir/sim`** | Deterministic "what-if" system-dynamics simulator | `sim_run_schedule`, `sim_run_constant`, `sim_level_at`, `sim_result_to_json`, `sim_result_to_csv` |
| **`ext/weir/runtime`** | Live `WeirEngine`, unified connector envelopes & SQL snapshots | `engine_new`, `engine_apply_signal_route`, `engine_drain_stock`, `engine_step_gates`, `engine_is_conserved`, `engine_snapshot_json`, `engine_envelope_json`, `engine_sql_snapshot_ddl`, `engine_sql_snapshot_insert` |
| **`ext/weir/ui`** | Zero-Node Pave Control-Plane Dashboard, What-If Simulator & SSE renderer | `ui_dashboard_html`, `ui_simulate_html`, `ui_metrics_partial_html`, `ui_sse_snapshot_frame`, `ui_prometheus_metrics`, `ui_http_response` |
| **`ext/weir/cache`** | FusionCache-style L1/L2 + Cross-Pod Backplane Valve Cache (over [[`ext/cache`|Ext-Cache]]) | `weir_cache_new`, `weir_cache_lookup`, `weir_cache_populate`, `weir_cache_write_through`, `weir_cache_bust_key`, `weir_cache_bust_tag`, `weir_cache_receive_backplane`, `weir_cache_stats_json` |
| **`ext/weir/envelope`** | Unified cross-protocol `SignalEnvelope`, `RouteResult`, `WorkerPolicy` & verified worker resilience FSM (`Only: alloc`) | `envelope_new`, `route_result_new`, `route_result_dlq`, `worker_policy_default`, `worker_policy_new`, `worker_fsm_step`, `envelope_to_json` |
| **`ext/weir/host`** | Headless fault-isolated multi-source / multi-sink `WeirHost` service runtime (`~45 KB` Wasm, zero `ext/http` dep) | `weir_host_new`, `weir_host_register_sink`, `weir_host_spawn_source`, `weir_host_spawn_interval`, `weir_host_spawn_cron`, `weir_host_ingest`, `weir_host_ingestor`, `weir_host_workers_json`, `weir_host_prometheus_text`, `weir_host_stop` |
| **`ext/weir/http_host`** | Optional single-binary HTTP API + `POST /webhooks/:id` + `/healthz` + `/readyz` + `/api/workers` + `/metrics` + Control-Plane UI | `weir_http_serve`, `weir_http_serve_listener`, `weir_http_handle`, `weir_http_noop_api` |
| **`ext/weir/conn_*`** | Thin, opt-in protocol adapters (`conn_kafka`, `conn_amqp`, `conn_nats`, `conn_jobs`, `conn_http`) | `kafka_source_poll`/`kafka_sink_write`, `amqp_source_poll`/`amqp_sink_write`, `nats_source_poll`/`nats_sink_write`, `sqlite_jobs_source_poll`/`sqlite_outbox_sink_write`, `webhook_sink_write` |

---

## Multi-Source / Multi-Sink Service Runtime & Fault Isolation (`ext/weir/host` + `ext/weir/http_host`)

Real event-driven services rarely have a single broker or a single sink. **`ext/weir/host`** lets one bare-metal Terrane binary combine heterogeneous sources—multiple Kafka topics (`ext/weir/conn_kafka`), AMQP queues (`ext/weir/conn_amqp`), NATS subjects (`ext/weir/conn_nats`), scheduled interval/cron pollers (`weir_host_spawn_interval` / `weir_host_spawn_cron`, e.g., periodic email inbox checks), durable `ext/jobs` queues (`ext/weir/conn_jobs`), inbound HTTP webhooks (`POST /webhooks/:signal_id`), and custom HTTP API routes—routing and transforming every event through the same `ext/rules` / `ext/cel` valve pipeline into heterogeneous sinks (Kafka, AMQP, NATS, outbound webhooks via `ext/weir/conn_http`, or durable SQLite `_terrane_outbox` DLQ).

### Per-Worker Blast-Radius Isolation
- **Independent OS thread + `CircuitBreaker` + AWS full-jitter backoff per source:** If one Kafka broker or queue becomes unreachable (`STEP_TRANSIENT`), *only* that worker enters `backoff` -> `circuit_open` -> `HALF_OPEN` auto-recovery. Sibling consumers, inbound webhooks, and your custom HTTP API continue serving with zero downtime.
- **Fatal error containment:** Returning `STEP_FATAL` halts *only* the misconfigured worker (`state = "fatal"`) without crashing the process or triggering host shutdown.
- **Per-sink circuit breakers & automatic DLQ shedding:** Each registered sink tracks its own `CircuitBreaker` and full-jitter retries; when a downstream sink is down or trips open, events automatically shed to the registered durable DLQ sink (e.g. `conn_jobs::sqlite_outbox_sink_write`).
- **Nuanced Kubernetes probes (`/healthz` vs `/readyz`):**
  - `GET /healthz` stays `200 OK` while the HTTP host and core `WeirEngine` are alive (preventing K8s crash-loops when an upstream broker blips).
  - `GET /readyz` checks host lifecycle + per-source criticality (`CRIT_DEGRADABLE` keeps `/readyz` `200 OK` with `"status": "degraded"`; `CRIT_CRITICAL` flips `/readyz` to `503` if that critical worker opens/fails).
  - `GET /api/workers` and `GET /metrics` expose live per-worker state, breaker state, restarts, events, and per-sink deliveries / DLQ sheds.

---

## Workflow: From Mermaid Spec to Verified Binary

### 1. Author a Human-Readable Weir Topology (`topology.md`)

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

### 2. Generate & Z3-Verify the Weir Plate (`terrane gen weir`)

```bash
# Parse Mermaid, validate topology & ## Permissions ceiling, emit verified Plate + gen.lock
terrane gen weir topology.md --name payments_weir -o plates/payments_weir

# Prove every generated stock bound, conservation transfer, and topology invariant with Z3
terrane verify plates/payments_weir

# Fail closed in CI if topology.md or any generated file drifts
terrane gen --check plates/payments_weir topology.md
```

`terrane gen weir` fails closed before writing files if:
- Any `Valve` is missing a `==>` DLQ fallback edge,
- Any feedback cycle lacks a `[damped]` Valve (`undamped feedback cycle`),
- Any node is unreachable from a `Signal` or any `Sink`/`DLQ` has outgoing edges,
- Any `Stock` violates `min <= init <= max`, or
- Any node capability tag (`[net]`, `[fs]`, `[io]`, `[clock]`, `[rng]`, `[proc]`, `[http]`, `[db]`) exceeds the Markdown's `## Permissions` ceiling.

### 3. Simulate Spike / Backpressure Scenarios Offline

Use `ext/weir/sim` (`sim_run_constant` or `sim_run_schedule`) to verify burst handling, damping gate stability, and exact mass conservation (`total_injected == sum(stock_deltas) + total_sunk + total_dlq`) before touching live brokers:

```bash
# Flagship example: RuleFlow on Weir + per-rule ext/rules specs
terrane run examples/ruleflow -- simulate --ticks 20 --inflow 120 --format json
terrane run examples/ruleflow -- simulate --ticks 20 --inflow 120 --format csv
```

### 4. Wire Live Connectors, Pave Control-Plane Dashboard & End-to-End OpenTelemetry

- **Live engine (`ext/weir/runtime`):** Feed incoming events from `ext/kafka`, `ext/nats`, `ext/amqp`, `ext/http/app` webhooks, or `ext/host/cron` through `engine_apply_signal_route`. Persist durable checkpoints to `ext/sqlite` or `ext/postgres` with `engine_sql_snapshot_ddl` + `engine_sql_snapshot_insert`.
- **End-to-End Distributed OTel (`ext/weir/otel`):** Propagate W3C `traceparent` across Kafka/NATS/AMQP/webhook signals (`weir_span_start_signal` -> `weir_span_start_valve` -> `ext/cache/otel` / `ext/otel/db` -> `weir_span_start_sink` -> `weir_span_finish_flow`), track `weir_event_duration_ms` histograms and `weir_otel_max_stock_util_bps` gauges, merge Weir + per-stock + process runtime + cache metrics on a unified `/metrics` endpoint (`weir_otel_prometheus_text`), and export batched OTLP JSON via `weir_otel_export_otlp_json`.
- **Zero-Node Control Plane & Interactive What-If Simulator (`ext/weir/ui`):** Serve `ui_http_response(path, title, engine)` for the live dashboard (`/`), interactive zero-Node **"What-If" burst simulator** (`/simulate?ticks=20&inflow=120` with presets, peak stock utilization meters, DLQ shed %, and CLI copy command), JSON simulation trajectory API (`/api/simulate?ticks=20&inflow=120`), Pave partials (`/partials/stocks`), JSON telemetry (`/api/snapshot`, `/api/topology`), Mermaid source (`/api/mermaid`), live SSE (`/events`), Prometheus (`/metrics`), and OTLP JSON traces (`/api/traces` in `examples/ruleflow`).
- **Live Topology Hot-Reload (`terrane dev`):** Run `terrane dev . -- monitor --port 8090` while iterating with your coding agent. `terrane dev` watches `topology.md`, `rules/`, `.trn.v.md`, and `.trn`, mechanically validates `topology.md` (and auto-regenerates `terrane gen weir`-managed plates when `gen.lock` is present) before every rebuild, and keeps the previous server running if an edit breaks a DLQ, damping cycle, or permission ceiling:

```bash
# Run RuleFlow's built-in Weir control-plane dashboard & /simulate UI locally
terrane run examples/ruleflow -- monitor --port 8090

# Or iterate live with automatic topology validation & hot-reload
terrane dev . -- monitor --port 8090
```

### Pluggable Decision Model & Rules-First Hybrid Valves (`ext/weir/valve_decision`, `ext/decision`)

For unstructured signals (emails, support tickets, webhooks, logs) that cannot be classified by deterministic rules alone, `ext/weir/valve_decision` adapts any vendor-agnostic `ext/decision/core::ScorerFn` into a `WeirHost` `ValveRouterFn`:

- **Pure Z3-verified fixed-point gate (`ext/decision/core`):** evaluates calibrated probabilities in exact basis points (`0..=10000` bps) with global + per-choice confidence floors and top-2 margin abstention (`OUTCOME_DECIDED`, `OUTCOME_ABSTAIN_CONF`, `OUTCOME_ABSTAIN_MARGIN`, `OUTCOME_FALLBACK_ERR`).
- **Provider-agnostic (`ext/decision/providers`):** includes `calibrated_http_scorer` (dedicated calibrated decision APIs such as Foundry or ONNX/Triton classifiers), `openai_logprobs_scorer` (Ollama, vLLM, llama.cpp, OpenRouter, Azure OpenAI, OpenAI with `softmax` logprobs calibration), plus thread-safe hardware-atomic `scorer_with_breaker` and `ScoreCache` decorators.
- **Rules-first hybrid routing (`hybrid_valve_router`):** runs deterministic `ext/rules` / `ext/cel` guardrails first (0 model calls) and delegates only undecided inputs to the decision model, routing low-confidence/ambiguous/outage cases cleanly to a `human_review` stock while preserving conservation and exposing `weir_decision_*` Prometheus metrics. See [docs/Ext-Decision.md](Ext-Decision.md).

See [`examples/ruleflow`](https://github.com/bradwestness/terrane/tree/main/examples/ruleflow) for the complete flagship Weir + `ext/rules` + `ext/weir/otel` + Apache Kafka reference application.
