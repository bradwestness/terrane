# Durable Background Job Queues & Transactional Outbox (`ext/jobs`)

`plates/ext/jobs` provides a Z3-verified, zero-external-broker durable background job queue and
**transactional outbox** backed by either embedded **SQLite 3.55.0** (`ext/sqlite`, single-node /
desktop / mobile) or horizontally scalable **PostgreSQL v3.0** (`ext/postgres`, multi-pod
Kubernetes using `FOR UPDATE SKIP LOCKED`), with OpenTelemetry tracing/metrics and
`SIGINT`/`SIGTERM`-aware worker supervision (`ext/host/worker`).

---

## Module Architecture

| Module | Permissions | Responsibility |
| :--- | :--- | :--- |
| **`ext/jobs/core`** | `Only: alloc` | Exhaustively verified job lifecycle FSM (Mermaid `stateDiagram-v2`, `127/127` proofs, `90` scenarios), overflow-proof exponential backoff + deterministic jitter (`RetryPolicy`), queue/kind/idempotency validators, and RFC 8259 JSON formatters. |
| **`ext/jobs/sql_codec`** | `Only: alloc` | Zero-interpolation parameterized SQLite & PostgreSQL DDL (`_terrane_jobs` with active idempotency partial unique index + `_terrane_outbox`) and query builders (including PostgreSQL `FOR UPDATE SKIP LOCKED` CTE claims, `55/55` proofs). |
| **`ext/jobs/sqlite_store`** | `alloc, io, fs` | Embedded SQLite 3.55.0 store (`sqlite_jobs_migrate`, `sqlite_jobs_enqueue`, `sqlite_jobs_claim`, `sqlite_jobs_heartbeat`, `sqlite_jobs_complete`, `sqlite_jobs_fail`, `sqlite_jobs_reclaim_expired`, `sqlite_jobs_requeue_dlq`, `sqlite_jobs_cancel`, `sqlite_jobs_stats`, `sqlite_jobs_dlq_json`, `sqlite_outbox_*`, `59/59` proofs). |
| **`ext/jobs/pg_store`** | `alloc, clock, fs, net, rng` | Multi-pod PostgreSQL v3.0 store using single-round-trip `FOR UPDATE SKIP LOCKED` CTE claims (`pg_jobs_*` and `pg_outbox_*`, `98/98` proofs). |
| **`ext/jobs/otel`** | `alloc, async, clock, io, rng` | Semantic OTel spans (`messaging.system = "terrane.jobs"`), lock-free Prometheus counters/gauges/latency histogram (`JobOtelMetrics`), and batched OTLP/HTTP JSON exports (`84/84` proofs). |
| **`ext/jobs/runner`** | `alloc, async, clock, fs, http, io, net, rng` | Pluggable `JobHandlerFn` & `OutboxPublishFn` worker/relay loops (`sqlite_worker_poll_once`, `sqlite_worker_run`, `sqlite_outbox_relay_once`, `sqlite_outbox_relay_run`, `pg_worker_poll_once`, `pg_outbox_relay_once`, `106/106` proofs). |

---

## Job Lifecycle & Retry Guarantees

Every job follows the mechanically verified state machine in `ext/jobs/core`:

```mermaid
stateDiagram-v2
    [*] --> Pending
    Pending --> Running : Claim
    Pending --> Cancelled : Cancel
    Running --> Completed : Succeed
    Running --> Pending : RetrySchedule
    Running --> DeadLetter : DeadLettered
    DeadLetter --> Pending : Requeue
    Completed --> [*]
    Cancelled --> [*]
```

- **Crash safety via lease expiration:** Workers claim jobs with a bounded `lease_ms` (`1s..=1h`)
  and can renew long-running work via `*_jobs_heartbeat`. If a worker crashes, `*_jobs_reclaim_expired`
  sweeps stale leases back to `Pending` (with capped exponential backoff + jitter) or to `DeadLetter`
  once `attempt >= max_attempts`.
- **Idempotency deduplication:** Providing a non-empty `idempotency_key` deduplicates active
  (`Pending` or `Running`) jobs per queue via a partial unique index, returning the existing job ID.
- **Dead-letter inspection & operator replay:** Fatal failures (`job_outcome_fatal`) or exhausted
  retries route to `DeadLetter` with `last_error` preserved; inspect via `sqlite_jobs_dlq_json` and
  replay cleanly via `*_jobs_requeue_dlq` (resetting `attempt = 0`).

---

## Transactional Outbox Pattern (Pave & Weir)

Stage background jobs and domain outbox events **inside the exact same database transaction** as
your business state mutation (`ext/sqlite/db::with_tx` or `ext/postgres/client::pg_with_tx`):

```lisp
; Atomic order write + transactional outbox event + follow-up email job
(let tx_fn (lambda sq::TxFn (cap) (params (mut d sq::SqliteDb))
  (let _o  (call sq::exec d "INSERT INTO orders (id) VALUES ('ord-42');"))
  (let _ob (call sjs::sqlite_outbox_insert d "orders.created" "ord-42"
                 "{\"id\":\"ord-42\"}" "{}" 5 now_ms))
  (let _j  (call sjs::sqlite_jobs_enqueue d "emails" "email:receipt"
                 "ord-42" "ord-42:receipt" 5 now_ms 5 now_ms))
  (ret 0)))
(let rc (call sq::with_tx db tx_fn))
```

If the transaction rolls back, **zero** outbox rows and **zero** jobs are persisted. Once committed,
`sqlite_outbox_relay_run` (or `pg_outbox_relay_once` across multiple pods) relays pending rows to
Kafka (`ext/kafka`), NATS (`ext/nats`), AMQP (`ext/amqp`), Weir (`ext/weir`), or webhooks with
exponential backoff and dead-letter handling.

---

## Observability (`ext/jobs/otel`)

Expose `job_otel_prometheus_text(metrics)` directly on your Pave `/metrics` endpoint (or push
`job_otel_export_traces_json(batch)` and `job_otel_export_all_otlp_json(service, ts_ns, metrics)`
over OTLP/HTTP JSON):

- **Counters:** `jobs_enqueued_total`, `jobs_claimed_total`, `jobs_completed_total`,
  `jobs_retried_total`, `jobs_dead_lettered_total`, `jobs_reclaimed_total`,
  `outbox_published_total`, `outbox_failed_total`
- **Gauges:** `jobs_in_flight`, `jobs_pending_depth`, `jobs_dlq_depth`
- **Histogram:** `jobs_execution_duration_ms`

---

**See also:** [[SQL Databases & Storage|Ext-Relational-Databases-and-Storage]] · [[Hybrid L1/L2 Cache & Backplane|Ext-Cache]] · [[Host, Config, CLI & OTel|Ext-Host-Config-CLI-and-Observability]] · [[Weir Stocks & Flows Framework|Weir]]
