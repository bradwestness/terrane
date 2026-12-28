# Weir — Verified Event-Processing & Background Service Framework

**Weir** (`plates/ext/weir` + `terrane gen weir`) is Terrane's sibling framework to **[[Pave|Pave-Web-Framework]]** for building reliable event-driven services, background workers, data routers, and rule/decision pipelines in a single native binary.

Where **Pave** is for request/response web, desktop, and mobile apps, **Weir** is for services that continuously pull or receive work from many places at once—Kafka topics, AMQP / Service Bus queues, NATS subjects, inbound HTTP webhooks, durable job queues, and scheduled cron tasks—evaluate business rules or probabilistic decision models, absorb traffic spikes safely, deliver results to downstream sinks, and optionally expose an HTTP API in the exact same process.

> **What is a *weir*?** In hydraulic engineering, a **weir** is a low barrier built across a river that regulates water flow, measures discharge, holds a controlled buffer behind the crest, and lets sudden flood surges spill safely over a designated spillway without stopping the river or flooding downstream.
>
> **Weir** brings that same idea to backend services: instead of scattering ad-hoc consumer loops, retries, queues, and dead-letter handlers across a codebase, every message flows through explicit **ingress sources**, **routing valves**, **bounded buffers**, **downstream sinks**, and a **mandatory spillway (DLQ / human-review queue)**—with Z3 proving at compile time that your buffers stay within bounds and that no event is ever silently lost.

---

## How Weir Works

A Weir service is built from five concrete pieces that compile into one zero-dependency native executable:

```text
  Heterogeneous Sources                Routing & Regulation                 Outputs & Spillway
  ┌─────────────────────┐             ┌───────────────────────────┐        ┌─────────────────────┐
  │ Kafka topics        │──┐          │                           │───────►│ Kafka / AMQP / NATS │
  │ AMQP / Service Bus  │──┤          │   Weir Valve Pipeline     │        │ Outbound Webhooks   │
  │ NATS subjects       │──┼─► Signal │  • Deterministic rules    │───────►│ SQL / Durable Jobs  │
  │ Cron / Inbox poll   │──┤  Envelope│    (ext/rules, ext/cel)   │        └─────────────────────┘
  │ Durable ext/jobs    │──┤          │  • Decision models        │
  │ POST /webhooks/:id  │──┤          │    (ext/decision)         │        ┌─────────────────────┐
  │ Custom HTTP API     │──┘          │  • L1/L2 Cache + Backplane│═══════►│ DLQ / Human Review  │
  └─────────────────────┘             │  • Bounded Buffers &      │  shed  │ (Durable Outbox)    │
  (Each background source runs on     │    Hysteresis Backpressure│        └─────────────────────┘
   its own OS thread with isolated    └───────────────────────────┘
   CircuitBreaker + jittered backoff)        └─► /healthz · /readyz · /api/workers · /metrics · UI
```

1. **Multi-source ingestion (`ext/weir/host` + `conn_*`):** Wire as many sources as your service needs—multiple Kafka topics, AMQP queues, NATS subjects, interval/cron pollers (such as checking an email inbox every minute), durable `ext/jobs` queues, inbound webhooks, and custom HTTP endpoints. Every source emits a normalized `SignalEnvelope`.
2. **Per-worker blast-radius isolation:** Every background consumer runs on its own OS thread with an independent `CircuitBreaker` and full-jitter exponential backoff. If a Kafka broker goes down or an inbox server times out, *only* that worker backs off, trips its circuit, and auto-recovers when the broker returns—your HTTP API, webhooks, and sibling consumers keep running uninterrupted.
3. **Rules, decision models & caching (`ext/rules`, `ext/cel`, `ext/decision`, `ext/weir/cache`):** Route and transform events with fast, Z3-verified deterministic rules, plug in a vendor-agnostic probabilistic decision model (Foundry, ONNX, local Ollama/vLLM, OpenRouter) behind a Z3-proved confidence/margin gate for unstructured inputs, and share a multi-pod L1/L2 cache with cross-pod invalidation to avoid redundant database lookups.
4. **Bounded buffers, backpressure & exact conservation (`ext/weir/stock`, `runtime`):** Every buffer declares explicit `[min..max]` bounds and optional hysteresis backpressure (`DampingGate`). Z3 proves `injected == Δbuffers + delivered + dlq`—no silent drops, no runaway memory growth, and no oscillating gate flaps.
5. **Single-binary HTTP API & built-in Control Plane (`ext/weir/http_host`, `ext/weir/ui`, `ext/weir/otel`):** Mount your own REST/Pave HTTP routes alongside `/webhooks/:signal_id`, `/healthz`, criticality-aware `/readyz`, `/api/workers`, unified Prometheus `/metrics`, W3C `traceparent` OpenTelemetry spans, and a zero-Node live dashboard & burst simulator (`/simulate`).

---

## Topic Guides

Explore each layer of Weir in depth:

- **[[Multi-Source Runtime, Connectors & Fault Isolation|Weir-Sources-Sinks-and-Fault-Isolation]]** — `WeirHost`, `WeirHttpHost`, opt-in protocol adapters (`conn_kafka`, `conn_amqp`, `conn_servicebus`, `conn_nats`, `conn_jobs`, `conn_http`), cron/interval pollers, per-worker blast-radius isolation, per-sink circuit breakers & DLQ shedding, custom HTTP APIs, and Kubernetes `/healthz` vs. `/readyz`.
- **[[Azure Service Bus (`ext/servicebus`)|Ext-ServiceBus]]** — Pure-Terrane OASIS AMQP 1.0 Azure Service Bus client (`$cbs` SAS + Entra ID JWT, Peek-Lock `Complete`/`Abandon`/`Dead-Letter`, Topics/Subscriptions, Testcontainers Emulator, and Weir `conn_servicebus`).
- **[[Valves: Rules, Decision Models & Multi-Pod Caching|Weir-Valves-Rules-Decisions-and-Caching]]** — Deterministic `ext/rules` + `ext/cel` valves, vendor-agnostic probabilistic decision models (`ext/decision` + `ext/weir/valve_decision`), rules-first hybrid routing, and FusionCache-style multi-pod L1/L2 valve caching with cross-pod invalidation.
- **[[Topologies, Burst Simulation & Production Ops|Weir-Topologies-Simulation-and-Ops]]** — Authoring Mermaid `topology.md` specs, `terrane gen weir` + drift-lock CI, offline burst simulation (`ext/weir/sim` + `/simulate` UI), `terrane dev` hot-reload, end-to-end OpenTelemetry (`ext/weir/otel`), and the zero-Node Control-Plane Dashboard.
- **[[Decision Models Reference (`ext/decision`)|Ext-Decision]]** — Full API reference for `ChoiceTable`, `GatePolicy`, `evaluate_gate`, calibrated HTTP & OpenAI-compatible logprobs scorers, breaker, and atomic `ScoreCache`.
- **[[Durable Job Queues & Outbox (`ext/jobs`)|Ext-Jobs]]** — SQLite and PostgreSQL durable queues & transactional outbox used as Weir sources and crash-safe DLQ sinks.

---

## Pave vs. Weir — Which Should I Use?

| If you are building… | Reach for… | Why |
| :--- | :--- | :--- |
| A web app, REST API, desktop app, or mobile app | **[[Pave|Pave-Web-Framework]]** | Compile-time HTML/SVG views, HATEOAS Wasm, OIDC/sessions/CSRF, SSE/WS, desktop & mobile shells |
| An event processor, message router, webhook ingester, scheduled worker, or rules/triage service | **Weir** | Heterogeneous multi-source consumers, per-worker fault isolation, bounded backpressure, rules & decision valves, mandatory DLQ |
| A service that needs **both** an HTTP API/UI **and** resilient background workers | **Weir (`ext/weir/http_host`) + Pave views** | `weir_http_serve` mounts your custom HTTP API routes and `ext/weir/ui` in the same binary as your supervised background workers, sharing graceful shutdown |

---

## Quick Start (`terrane init --weir`)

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
- **`topology.md`** — readable Mermaid flowchart defining your sources, valves, bounded buffers, sinks, and DLQ spillway
- **`rules/high_priority.trn.v.md`** — starter 1-file-per-rule VerifiedMark spec (`ext/rules`)
- **`weir.trn.v.md` & `main.trn.v.md`** — pre-wired `demo`, `simulate`, and `monitor` (live Control-Plane UI + unified `/metrics` + OTLP `/api/traces`)
- **`tests/weir_suite.trn.v.md`** — native unit tests proving topology invariants and exact message conservation
- **`.mcp.json`, Weir-aware `AGENTS.md`, and `.agents/skills/weir-architect/SKILL.md`** — teaches your AI coding agent to interview you about sources, rules, decision models, caches, and sinks, validate and burst-test your topology via MCP (`terrane_weir_validate`, `terrane_weir_simulate`) *before* generating code, and iterate until `terrane verify` + `terrane test` pass 100%.

---

## Module Architecture (`plates/ext/weir`)

Weir is split into pure (`Only: alloc`) core modules and opt-in runtime/connector adapters so your binary only links (and grants capabilities for) what you actually use:

| Module | Capabilities | Role |
| :--- | :--- | :--- |
| **`ext/weir/stock`** | `Only: alloc` | Bounded buffers (`min <= level <= max`), atomic conserving transfers, and hysteresis `DampingGate` |
| **`ext/weir/graph`** | `Only: alloc` | Typed topology graph builder, static structural verifier (mandatory DLQ, no undamped cycles), Mermaid & JSON export |
| **`ext/weir/sim`** | `Only: alloc` | Deterministic offline burst simulator (`sim_run_constant`, `sim_run_schedule`) with JSON/CSV trajectories |
| **`ext/weir/runtime`** | `Only: alloc` | Live `WeirEngine` state machine, conservation verifier (`engine_is_conserved`), and SQL snapshot emitters |
| **`ext/weir/envelope`** | `Only: alloc` | Unified `SignalEnvelope`, `RouteResult`, Z3-proved `WorkerPolicy`, closure interfaces, and verified worker FSM |
| **`ext/weir/ui`** | `Only: alloc` | Zero-Node Control-Plane Dashboard, interactive `/simulate` UI, SSE stream, and Prometheus text renderer |
| **`ext/weir/cache`** | `Only: alloc` | Multi-pod L1/L2 + cross-pod backplane valve cache (over [[`ext/cache`|Ext-Cache]]) |
| **`ext/weir/otel`** | `alloc, async, clock, io, rng` | End-to-end W3C `traceparent` spans, histograms, unified `/metrics`, and batched OTLP JSON export |
| **`ext/weir/host`** | `alloc, async, clock, fs, io, net, rng` | Headless, hardware-atomic multi-source / multi-sink `WeirHost` supervisor (`~45 KB` Wasm, zero `ext/http` dep) |
| **`ext/weir/http_host`** | `alloc, async, clock, fs, io, net, rng` | Optional single-binary HTTP server (`ApiHandlerFn`, `/webhooks/:id`, `/healthz`, `/readyz`, `/api/workers`, `/metrics`, UI) |
| **`ext/weir/valve_decision`** | `alloc, async, clock, fs, io, net, rng` | Pluggable probabilistic decision-model & rules-first hybrid `ValveRouterFn` over [[`ext/decision`|Ext-Decision]] (`~10 KB` Wasm) |
| **`ext/weir/conn_{kafka,amqp,servicebus,nats,jobs,pg_jobs,http}`** | scoped per protocol | Thin, opt-in `arena_scope`-safe source & sink connectors for Kafka, AMQP 0-9-1, Azure Service Bus (AMQP 1.0), NATS, SQLite & PostgreSQL (`FOR UPDATE SKIP LOCKED`) durable jobs/outbox, and webhooks |

---

## Production Case Study: Northstar Wholesale B2B Order Hub (`examples/orderhub`)

Want to see all of Weir working together in a realistic multi-broker business service? Check out **[`examples/orderhub`](https://github.com/bradwestness/terrane/tree/main/examples/orderhub)** — a standalone B2B wholesale purchase-order hub compiled into one native binary (`541 KB` Wasm, `411/411` Z3 proofs) with a turnkey `compose.yaml` (`postgres:16-alpine` + `apache/kafka:3.9.0` + `nats:2-alpine` + `redis:7-alpine`):

- **Four heterogeneous sources + HTTP API in one binary:** ingests storefront orders over `POST /api/orders` & `POST /webhooks/checkout`, partner EDI over Kafka (`orders.edi`), warehouse events over NATS (`warehouse.events`), and ERP back-office tasks over PostgreSQL `FOR UPDATE SKIP LOCKED` jobs (`erp.sync` via `ext/weir/conn_pg_jobs`) while serving `GET /api/orders`, `/healthz`, `/readyz`, `/api/workers`, `/metrics`, and the Control-Plane UI.
- **PostgreSQL persistence + transactional outbox + Redis L2 Fail-Safe cache:** atomically commits every evaluated order into `orderhub_orders` and appends a relay row to `_terrane_outbox` inside a single PostgreSQL transaction (`pg_with_tx`), with buyer credit tiers cached in Redis (`ext/redis/client` + `ext/weir/cache`).
- **Z3-proved financial & policy invariants + rules-first hybrid decision valve:** deterministic rules prove blocked-buyer/credit-limit dominance, `$25,000+` bulk protection, and exact money conservation (`subtotal - discount + tax == total`) with zero model calls; borderline/rush POs fall through to a pluggable probabilistic `ScorerFn` (offline calibrated scorer or live Ollama/OpenAI endpoint) with safe abstention to `ops_review`.
- **Try it offline or with Docker Compose:** run `terrane run examples/orderhub -- demo` (zero Docker required) or `terrane dev examples/orderhub --compose -- serve --port 8080` and stop `kafka` live to observe per-worker fault isolation while `/healthz` and `POST /api/orders` stay `200 OK`.

*(Looking for a leaner single-broker Kafka + `ext/rules` + `ext/cel` reference? See [`examples/ruleflow`](https://github.com/bradwestness/terrane/tree/main/examples/ruleflow).)*
