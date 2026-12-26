# Host, Config, CLI, Observability & Resilience

These six extension plates provide the operational backbone for production Terrane services and CLIs: 12-factor typed configuration (`ext/config`), graceful lifecycle & supervised background workers (`ext/host`), opinionated CLI argument handling (`ext/cli`), structured logging (`ext/log`), capability-tiered OpenTelemetry (`ext/otel`), and backoff/circuit-breaker/rate-limit resilience (`ext/resilience`).

> **Spec-first note:** Declare capabilities and `## Dependencies` in `_plate.trn.v.md`; your AI agent reads module signatures and `## Guidance` steering directly via `terrane mcp` (`terrane_std_catalog`) and synthesizes `.trn/`. Expand any **Under the hood** block to inspect the `.trn`.

---

## Module & Capability Overview

| Plate / Module | Permissions | Purpose |
| :--- | :--- | :--- |
| `ext/config/{loader,dotenv,secret}` | `alloc, fs, io` (`dotenv`/`secret`: `alloc`) | 12-factor layered config (`defaults < config.toml < .env < ENV < *_FILE / $CREDENTIALS_DIRECTORY < CLI`), range validation, and opaque `Secret` (`[REDACTED]`, constant-time compare, zeroize) |
| `ext/host/{lifecycle,scope,worker,cron}` | `alloc, async, clock, fs, http, io, net, rng` (`lifecycle`/`cron`: `alloc`) | Z3-verified monotonic `HostState` (`INIT -> STARTING -> STARTED -> STOPPING -> STOPPED`), `/healthz`/`/readyz`, per-request `RequestScope`, cancelable supervised workers, `ConcurrencyLimit`, and 5-field UTC cron scheduler |
| `ext/cli/app` | `alloc, io` | Standard `--help`/`-h`/`--version`/`-V`/unknown-flag dispatch (`handle_common_flags`), positional joining, validated port parsing (`require_port`), and styled `die_unknown_cmd` |
| `ext/log/{logger,record}` | `alloc, async, clock, fs, http, io, net, rng` (`record`: `alloc`) | Structured JSON and pretty colored logging, `LogBuf` pure buffering, trace/request ID correlation, and OTLP log export |
| `ext/otel/{context,span,metrics,log,otlp,export,http,messaging,db}` | Tiered (`alloc` up to `alloc, async, clock, rng, fs, http, io, net`) | W3C `traceparent` & `Server-Timing`, nanosecond spans, atomic Prometheus counters/gauges/histograms + runtime metrics, batched OTLP/HTTP JSON (`MetricBatch`), HTTP/Pave/CLI, messaging (Kafka/NATS/AMQP), and DB pool/query instrumentation |
| `ext/resilience/{backoff,breaker}` | `alloc, clock, rng` (`breaker`: `alloc`) | Full-jitter exponential backoff, RFC 9110 `Retry-After` parsing, `retry_with`, Z3-proved 3-state `CircuitBreaker` (`CLOSED`/`OPEN`/`HALF_OPEN`), and millitoken `TokenBucket` rate limiter |

---

## 1. 12-Factor Config & Secrets (`ext/config`)

You can declare settings declaratively via `## Config` in `_plate.trn.v.md`, or load them directly with `ext/config/loader`:

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/config/loader as cfg)
(use ext/config/secret as sec)

(let c (call cfg::config_new args "MYAPP"))
(do (call cfg::config_load_toml_file c "config.toml" false))
(do (call cfg::config_load_dotenv_file c ".env"))

(let host (call cfg::config_get_str c "host" "HOST" "--host" "127.0.0.1"))
(let port (call cfg::config_get_int c "port" "PORT" "--port" 8080 1 65535))
(let debug (call cfg::config_get_bool c "debug" "DEBUG" "--debug" false))
; Loads from MYAPP_API_KEY, MYAPP_API_KEY_FILE, or $CREDENTIALS_DIRECTORY/api_key (rejects plaintext TOML by default)
(let api_key (call cfg::config_get_secret c "api_key" "API_KEY" "api_key" true))

(if (not (call cfg::config_is_ok c))
  (then
    ; Single aggregated error report listing every missing or out-of-range setting
    (let report (call cfg::config_error_report c))
    ...))

; Constant-time Bearer token check; secret_redacted(api_key) always returns "[REDACTED]"
(let authed (call sec::secret_check_bearer req_headers api_key))
```

</details>

---

## 2. Lifecycle, Supervised Workers & Cron (`ext/host`)

### Monotonic Lifecycle & Probes (`ext/host/lifecycle`)

`HostState` enforces legal startup/drain transitions mechanically and renders Kubernetes-ready probe envelopes (`healthz_response`, `readyz_response`):

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/host/lifecycle as life)
(use std/time/clock as clk)

(let h (call life::host_state_new "billing-api" 5000))
(do (call life::host_begin_start h))
; ... connect DBs, bind listener ...
(do (call life::host_mark_started h))
; On shutdown:
(do (call life::host_begin_stop h (call clk::now_ms)))
(do (call life::host_mark_stopped h))
```

</details>

### Supervised Workers, Parallel Pools, Concurrency Limits & Cron (`ext/host/worker`, `ext/host/cron`)

For CPU-bound multi-core loops (`alloc, async`), use `std/async/parallel::{parallel_for, parallel_map_i64, parallel_reduce_i64}`. For concurrent I/O, filesystem, network, or HTTP work, use `ext/host/worker::{cpu_count, parallel_for_io_auto, parallel_for_io}` (lock-free atomic work-stealing OS threads with per-item `arena_scope` reclamation) and `supervisor_spawn_worker` to run supervised background workers on dedicated OS threads.

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use std/async/atomic as atom)
(use ext/host/worker as wk)
(use ext/host/cron as cron)

; Work-stealing parallel I/O across auto-detected host CPU cores (`cpu_count`)
(let failed (call wk::parallel_for_io_auto item_count io_task_closure))

; Supervisor with 5s drain timeout, up to 5 restarts on error, 250ms initial backoff, and SIGINT/SIGTERM handling
(let sup (call wk::supervisor_new 5000 5 250))

; Spawn a supervised worker on a dedicated OS thread and join cleanly after drain
(let tid (call wk::supervisor_spawn_worker sup worker_closure))

; Run a cancelable interval job every 30s (0 = until SIGTERM / cancel_trigger)
(let _ticks (call wk::supervisor_run_interval sup 30000 0 job_closure))

; Or schedule via standard 5-field UTC cron ("every 15 minutes")
(let expr (call cron::cron_parse "*/15 * * * *"))
(if (call cron::cron_is_valid expr)
  (then (let _runs (call wk::supervisor_run_cron sup expr 0 cron_job_closure))))

; Cap concurrent jobs lock-free with ConcurrencyLimit
(let lim (call wk::concurrency_limit_new 8))
(let rc (call wk::with_concurrency_limit lim (call wk::supervisor_token sup) worker_closure))

(do (call wk::supervisor_drain sup))
(let _rc (call atom::thread_join tid))
```

</details>

---

## 3. Opinionated CLI Apps (`ext/cli/app`)

Eliminate repetitive `--help`, `--version`, unknown-flag, and port-validation boilerplate in 4 lines:

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/cli/app as cli_app)

(const VALUE_FLAGS bytes "--host\x00-H\x00--port\x00-p")
(const KNOWN_FLAGS bytes "--help\x00-h\x00--version\x00-V\x00--host\x00-H\x00--port\x00-p")

(let pre (call cli_app::handle_common_flags args KNOWN_FLAGS VALUE_FLAGS "mytool 1.0.0" USAGE_TEXT))
(if (ge pre 0) (then (ret pre))) ; 0 for --help/--version, 2 for unknown flag
(let port (call cli_app::require_port args "--port" "-p" 8080))
(if (lt port 0) (then (ret 2)))
```

</details>

---

## 4. Structured Logging (`ext/log`) & OpenTelemetry (`ext/otel`)

`ext/otel` is strictly capability-tiered: pure modules can format/parse `TraceCtx` (`ext/otel/context`, `Only: alloc`), while exporters opt into `net` only at the edge.

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/log/logger as log)
(use ext/otel/context as octx)
(use ext/otel/span as ospan)
(use ext/otel/metrics as omet)
(use ext/otel/export as oexp)
(use std/alloc/str_buf as sb)

; Structured logger configured from TERRANE_LOG_LEVEL / TERRANE_LOG_FORMAT
(let lg (call log::logger_from_env "orders" "orders::http"))
(let otlp (call oexp::config_from_env "orders")) ; reads OTEL_EXPORTER_OTLP_ENDPOINT & headers
(do (call log::logger_with_otlp lg otlp))

; Distributed tracing: extract incoming W3C traceparent (or mint a new root trace)
(let parent (call octx::extract_traceparent_from_headers req_headers))
(let child  (call ospan::mint_child_ctx parent))
(let sp     (call ospan::span_start child "POST /orders" 2))
(do (call ospan::span_attr_str sp "http.method" "POST"))
(do (call log::logger_emit lg 2 "" "order created" "{\"id\":42}" child req_id))
(do (call ospan::span_set_ok sp))
(let dur_ns (call ospan::span_end sp))

; Atomic Prometheus metrics & batched OTLP export (MetricBatch bundles N counters/gauges/histograms into one payload)
(let reqs (call omet::counter_new "http_requests_total" "Total HTTP requests"))
(let hist (call omet::hist_default_ms "http_duration_ms" "Request latency in ms"))
(do (call omet::counter_add reqs 1))
(do (call omet::hist_observe hist (div dur_ns 1000000)))

(let out (call sb::str_buf_new 2048))
(do (call omet::prom_push_counter out reqs))
(do (call omet::prom_push_hist out hist))
(do (call omet::prom_push_runtime_metrics out))

(let_mut mb (call otlp::metric_batch_new "orders" ts_ns))
(do (call otlp::metric_batch_add_counter mb reqs))
(do (call otlp::metric_batch_add_hist mb hist))
(let otlp_json (call otlp::metric_batch_finish_json mb))

; Or use the turnkey adapters across the stack:
;   - ext/otel/http:      http_otel_new / http_otel_sync_pool / app_begin_span / app_finish_span / app_handle_otel_metrics / http_otel_export_otlp_json
;   - ext/otel/messaging: messaging_otel_new / msg_inject_traceparent_kv / msg_extract_traceparent_kv / msg_begin_{produce,consume}_span / msg_otel_{prometheus_text,export_otlp_json}
;   - ext/otel/db:        db_otel_new / db_otel_sync_pool / db_otel_begin_span / db_otel_finish_span / db_otel_{prometheus_text,export_otlp_json}
;   - ext/weir/otel:      weir_otel_new / weir_span_start_{signal,valve,sink} / weir_span_finish_flow / weir_otel_sync_engine / weir_otel_{prometheus_text,export_otlp_json}
```

</details>

*(For turnkey Pave `/healthz` + `/readyz` + `/metrics` mounting and `ext/otel/http` on `ext/http/app`, see [[Persistence, Observability & Testing|Pave-Data-Persistence-Observability-and-Testing]].)*

---

## 5. Resilience: Backoff, Circuit Breakers & Rate Limiters (`ext/resilience`)

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/resilience/backoff as bo)
(use ext/resilience/breaker as brk)
(use std/time/clock as clk)

; Z3-proved 3-state Circuit Breaker (opens after 5 consecutive failures; half-opens after 30s)
(let cb (call brk::breaker_new 5 30000))
(let now_ms (call clk::now_ms))
(let rc (call brk::breaker_call cb now_ms guarded_op_closure))

; Millitoken Token-Bucket Rate Limiter (burst 20, steady 10 req/s)
(let tb (call brk::bucket_new 20 10 now_ms))
(if (call brk::bucket_allow tb 1 now_ms)
  (then ...))

; Full-jitter exponential backoff retry loop (up to 4 attempts, 50ms..2000ms)
(let attempt_rc (call bo::retry_with 4 50 2000 retry_op_closure))
```

</details>

---

**Prev:** [[Browser Wasm & Web Platform APIs|Ext-Browser-Wasm]] · **Hub:** [[Extensions (`plates/ext/`)|Extensions]] · **Next:** [[XML, Testcontainers, Benchmarking & Native FFI|Ext-XML-Testcontainers-Bench-and-FFI]]
