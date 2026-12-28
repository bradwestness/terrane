# Weir Sources, Sinks & Fault Isolation

Production event-driven services rarely talk to a single broker. A typical backend might simultaneously consume two Kafka topics, an AMQP / Service Bus queue, a NATS subject, a scheduled task that polls an email inbox every 60 seconds, a durable SQLite/Postgres job queue, and inbound HTTP webhooks—while also exposing a REST API for operators or internal callers.

**`ext/weir/host`** and **`ext/weir/http_host`** let you run all of those in a single bare-metal binary with **per-worker blast-radius isolation**: if one Kafka broker becomes unreachable or one downstream webhook starts returning `503`, *only* that worker or sink isolates, backs off, and recovers automatically without bringing down your HTTP API or sibling consumers.

---

## Core Architecture: Decoupled Closure Interfaces

`ext/weir/host` stays lightweight (`~45 KB` Wasm) and has **zero** dependency on `ext/http` or any broker driver. All sources, valves, and sinks plug together through four closure contracts defined in `ext/weir/envelope` (`Only: alloc`):

| Closure Type | Signature | Responsibility |
| :--- | :--- | :--- |
| **`IngestFn`** | `(SignalEnvelope) -> i64` | Provided by `weir_host_ingestor(host)`. Routes an envelope through the valve pipeline, updates `WeirEngine` atomically, dispatches to the target sink (or DLQ), and emits OTel spans/metrics. |
| **`SourcePollFn`** | `() -> i64` | Executed inside a per-tick `(arena_scope ...)` on a dedicated OS thread. Returns `>= 0` (number of events processed), `STEP_TRANSIENT` (`-1`, triggers backoff + circuit breaker), or `STEP_FATAL` (`-2`, halts only this worker). |
| **`ValveRouterFn`** | `(SignalEnvelope) -> RouteResult` | Evaluates deterministic rules (`ext/rules` / `ext/cel`), probabilistic decision models (`ext/weir/valve_decision`), or custom transforms to choose `(valve_node, dest_node, dlq_node, sink_id, out_payload, out_headers_kv)`. |
| **`SinkWriteFn`** | `(RouteResult) -> i64` | Delivers a routed envelope to a downstream sink. Returns `>= 0` on success or `< 0` on failure (triggering per-sink retry, circuit breaker, and automatic DLQ shedding). |

Because `WeirHost` stores all live engine levels, worker telemetry, and sink breaker state in hardware-atomic buffers (`host atomic.load/store/fetch_add/cas`), every host method takes `(ref h WeirHost)`—making concurrent multi-thread access provably data-race-free under Terrane's static checker.

---

## Opt-In Protocol Connectors (`ext/weir/conn_*`)

Import only the connectors your service uses—unused broker drivers are never linked into your binary:

| Module | Source Poller (`SourcePollFn`) | Sink Writer (`SinkWriteFn`) | Notes |
| :--- | :--- | :--- | :--- |
| **`ext/weir/conn_kafka`** | `kafka_source_poll(ingest, cfg, topic, part, start_off, sig_id)` | `kafka_sink_write(cfg, topic, part, codec)` | Maintains offset cursor outside `arena_scope`; advances offset only after `ingest(ev) >= 0`. |
| **`ext/weir/conn_amqp`** | `amqp_source_poll(ingest, cfg, queue, sig_id)` | `amqp_sink_write(cfg, exchange, routing_key)` | Pulls via AMQP 0-9-1 `Basic.Get` and sends `Basic.Ack` only after successful ingestion. |
| **`ext/weir/conn_servicebus`** | `servicebus_source_poll(...)` / `servicebus_session_source_poll(...)` | `servicebus_sink_write(...)` / `servicebus_session_sink_write(...)` | Consumes standard & **Session Mode** (`RequiresSession: true`) Azure Service Bus Queues & Topic Subscriptions over OASIS AMQP 1.0 (`ext/servicebus`) in Peek-Lock FIFO mode (`sb_complete` / `sb_abandon` / `sb_release_session`) and forwards `out_key` (`SessionId`) & `out_headers_kv` (`ApplicationProperties`). |
| **`ext/weir/conn_nats`** | `nats_source_poll(ingest, cfg, subject, queue_group, sig_id)` | `nats_sink_write(cfg, subject)` | Preserves NATS headers (`out_headers_kv`) for W3C `traceparent` and decision metadata. |
| **`ext/weir/conn_jobs`** | `sqlite_jobs_source_poll(ingest, db_dir, db_file, queue, worker_id, lease_ms, sig_id)` | `sqlite_outbox_sink_write(db_dir, db_file, topic)` | Claims durable SQLite `ext/jobs` rows with lease heartbeats and acks/fails atomically; outbox writer makes an ideal single-node crash-safe DLQ sink. |
| **`ext/weir/conn_pg_jobs`** | `pg_jobs_source_poll(ingest, pg_cfg, queue, worker_id, lease_ms, sig_id)` | `pg_outbox_sink_write(pg_cfg, topic)` | Claims durable PostgreSQL `ext/jobs/pg_store` rows via `FOR UPDATE SKIP LOCKED` for multi-pod workers and writes transactional `_terrane_outbox` relay / DLQ rows. |
| **`ext/weir/conn_http`** | Built into `ext/weir/http_host` (`POST /webhooks/:signal_id`) | `webhook_sink_write(url, timeout_ms)` | Outbound HTTP/HTTPS POST forwarding `X-Weir-Key` and `out_payload`. |
| **Built-in Timers** | `weir_host_spawn_interval(...)` / `weir_host_spawn_cron(...)` | — | Cancel-aware interval and 5-field cron pollers (e.g., periodic inbox checks, reconciliation sweeps). |

Writing a custom connector (e.g., IMAP email polling, Cosmos change feed, or an S3 bucket watcher) is just a single `SourcePollFn` lambda that reads a batch, wraps each item in `env::envelope_new(...)`, calls `(call_fn ingest ev)`, and returns the processed count or `env::STEP_TRANSIENT` / `env::STEP_FATAL`.

---

## Per-Worker Blast-Radius Isolation & Resilience FSM

Every background worker spawned via `weir_host_spawn_source`, `weir_host_spawn_interval`, or `weir_host_spawn_cron` follows a Z3-verified state machine (`ext/weir/envelope::worker_fsm_step`):

```text
  Starting ──(ready)──► Healthy ◄──(probe succeeds)── Backoff
                           │                             ▲  │
                    (STEP_TRANSIENT)        (cooldown)   │  │ (failures >= threshold)
                           ▼                             │  ▼
                        Backoff ────(STEP_FATAL)───► CircuitOpen
                           │                             │
                     (STEP_FATAL)                  (STEP_FATAL)
                           ▼                             ▼
                         Fatal ────────(shutdown)────► Stopped
```

Configure resilience per worker with `WorkerPolicy`:

```lisp
; base_backoff_ms=100, max_backoff_ms=15000, breaker_threshold=5,
; breaker_cooldown_ms=5000, idle_poll_ms=50, max_sink_retries=2, criticality=CRIT_DEGRADABLE
(let policy (call env::worker_policy_new 100 15000 5 5000 50 2 env::CRIT_DEGRADABLE))
```

- **Transient failure (`STEP_TRANSIENT`):** Increments `consecutive_failures`, applies AWS full-jitter exponential backoff (`[base_backoff_ms, max_backoff_ms]`), and trips the worker's `CircuitBreaker` to `circuit_open` once `breaker_threshold` is hit. After `breaker_cooldown_ms`, a single `HALF_OPEN` probe checks if the broker has recovered; on success, the worker automatically returns to `healthy`.
- **Fatal error (`STEP_FATAL`):** Immediately transitions *only* that worker to `fatal` (e.g., bad credentials or invalid topic config) and exits its thread cleanly without affecting any sibling worker or the HTTP server.
- **Per-sink circuit breakers & automatic DLQ shedding:** Register each sink with `weir_host_register_sink(host, sink_id, sink_kind, is_dlq, policy)`. When a downstream sink returns `< 0`, Weir retries with full-jitter backoff up to `max_sink_retries` and tracks its per-sink `CircuitBreaker`. If delivery fails or the sink breaker is open, Weir **automatically sheds the envelope to your registered DLQ sink** (`is_dlq == true`, such as `conn_jobs::sqlite_outbox_sink_write`) and increments `weir_sink_dlq_shed_total`.

---

## Single-Binary HTTP API, Webhooks & Kubernetes Probes (`ext/weir/http_host`)

`ext/weir/http_host` layers an `ext/http/app` server over your `WeirHost` so one binary handles background consumers, inbound webhooks, custom HTTP endpoints, probes, metrics, and the live UI—sharing a single `CancelToken` for coordinated drain on `SIGINT`/`SIGTERM`:

| Route | Behavior |
| :--- | :--- |
| **Custom `ApiHandlerFn`** | Checked **first**—return `true` if handled (e.g., `GET /api/orders`, `POST /api/direct-order`, or Pave HTML views), or `false` to fall through to Weir's built-in routes. |
| **`POST /webhooks/:signal_id`** | Decodes body + `traceparent` / `X-Weir-Key` / `X-Weir-Amount` headers, ingests through `weir_host_ingest`, and returns `202 Accepted` (`{"accepted":true,"signal":"...","routed_node":...}`). |
| **`GET /healthz`** | **Liveness probe.** Returns `200 OK` (`{"status":"ok","degraded":true|false}`) while the HTTP server and `WeirEngine` are alive—even if an individual Kafka/AMQP worker is in `circuit_open`—preventing Kubernetes crash-loops during upstream broker blips. |
| **`GET /readyz`** | **Criticality-aware readiness probe.** Returns `200 OK` (`"ready"` or `"degraded"`) if all `CRIT_CRITICAL` workers are healthy (non-critical `CRIT_DEGRADABLE` workers may be degraded without pulling the pod out of rotation); returns `503 Service Unavailable` if any `CRIT_CRITICAL` worker is open/fatal or host is draining. |
| **`GET /api/workers`** | Live JSON snapshot of every registered worker (`name`, `signal`, `channel`, `source_kind`, `criticality`, `state`, `breaker`, `restarts_total`, `events_total`, `next_retry_ms`) and every sink (`id`, `kind`, `is_dlq`, `breaker`, `delivered_total`, `failed_total`, `dlq_shed_total`, `retries_total`). |
| **`GET /metrics`** | Unified Prometheus exposition combining `weir_worker_*`, `weir_sink_*`, `weir_otel_*` conservation/stock gauges, and process metrics. |
| **`GET /`, `/simulate`, `/api/snapshot`, `/events`** | Built-in zero-Node Weir Control-Plane Dashboard, interactive burst simulator, and SSE live feed. |

<details>
<summary><strong>Under the hood:</strong> Wiring a multi-source service with custom HTTP API + durable SQLite outbox DLQ</summary>

```lisp
; 1. Register sinks (mark the durable SQLite outbox as the primary DLQ sink)
(let h (call wh::weir_host_new "order-router" g router dispatcher))
(let spol (call env::worker_policy_new 50 1000 3 5000 25 2 env::CRIT_DEGRADABLE))
(let _s0 (call wh::weir_host_register_sink h "webhook_sink" env::SINK_WEBHOOK false spol))
(let _s1 (call wh::weir_host_register_sink h "nats_sink" env::SINK_NATS false spol))
(let _s2 (call wh::weir_host_register_sink h "dlq_sink" env::SINK_JOBS true spol))

; 2. Spawn heterogeneous background sources (each on its own isolated OS thread)
(let ing (call wh::weir_host_ingestor h))
(let wpol (call env::worker_policy_new 100 15000 5 5000 50 0 env::CRIT_DEGRADABLE))
(let _w1 (call wh::weir_host_spawn_source h "kafka-orders" "sig_in" env::SRC_KAFKA "orders.in" wpol
           (call ckafka::kafka_source_poll ing kcfg "orders.in" 0 -2 "sig_in")))
(let _w2 (call wh::weir_host_spawn_source h "amqp-invoices" "sig_in" env::SRC_AMQP "invoices.q" wpol
           (call camqp::amqp_source_poll ing acfg "invoices.q" "sig_in")))
(let _w3 (call wh::weir_host_spawn_interval h "inbox-poll" "sig_in" "imap:ops" 60000 wpol poll_inbox_fn))

; 3. Serve custom HTTP API + /webhooks/:id + probes + /metrics + UI in one binary
(let rc (call whh::weir_http_serve h "Order Router" "0.0.0.0" 8080 1 custom_api_handler))
```

</details>

> **Full Multi-Broker Case Study:** See **[`examples/orderhub`](https://github.com/bradwestness/terrane/tree/main/examples/orderhub)** for a runnable B2B wholesale order hub combining `conn_kafka`, `conn_nats`, `conn_pg_jobs`, PostgreSQL `pg_with_tx` persistence + outbox, Redis L2 credit caching, a rules-first hybrid decision valve, and `compose.yaml` (`terrane dev examples/orderhub --compose`) where you can stop Kafka live and watch `/healthz` and `POST /api/orders` stay `200 OK` while only the `edi-kafka` worker backs off and auto-recovers.
