# ext/jobs/otel

OpenTelemetry instrumentation (`ext/jobs/otel`, built directly on `ext/otel/{context,span,metrics,otlp}`)
for Terrane's durable background job queues and transactional outbox. Provides lock-free atomic
counters, gauges, and explicit-bucket execution latency histograms (`JobOtelMetrics`), semantic
job & outbox spans (`job_span_*`), Prometheus / OpenMetrics text exposition
(`job_otel_prometheus_text`), and batched OTLP/HTTP JSON trace & metric payloads.

## Permissions
- Only: `alloc, async, clock, io, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `ext/otel` (allow: `alloc, async, clock, io, rng`)
- `ext/jobs/core` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 2 MB
- Fuel: <= 10,000,000
- Max fn params: <= 8
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Invariants
- `JobOtelMetrics`: `len(exec_duration_ms.bounds) == 10 and len(exec_duration_ms.buckets) == 11`

## Guidance
- Allocate `JobOtelMetrics` once at startup via `job_otel_new()`, pass it to `ext/jobs/runner::sqlite_worker_*` / `sqlite_outbox_relay_*` (or call `job_span_start` / `job_span_finish` directly around PostgreSQL workers), sync queue gauges via `job_otel_sync_stats`, and expose `job_otel_prometheus_text` on `/metrics` or ship OTLP JSON via `job_otel_export_all_otlp_json`.

## Behavior

### `job_otel_new() -> JobOtelMetrics`

Allocates lock-free OpenTelemetry counters (`jobs_enqueued_total`, `jobs_claimed_total`,
`jobs_completed_total`, `jobs_retried_total`, `jobs_dead_lettered_total`, `jobs_reclaimed_total`,
`outbox_published_total`, `outbox_failed_total`), gauges (`jobs_in_flight`, `jobs_pending_depth`,
`jobs_dlq_depth`), and an explicit-bucket millisecond latency histogram (`jobs_execution_duration_ms`).

- Returns `len(result.exec_duration_ms.bounds) == 10 and len(result.exec_duration_ms.buckets) == 11`

### `job_span_start(parent: ext/otel/context::TraceCtx, job: ext/jobs/core::JobRecord, start_ns: int) -> ext/otel/span::Span`

Starts a semantic background-job execution `Span` tagged with `messaging.system = "terrane.jobs"`,
`job.queue`, `job.kind`, `job.id`, and `job.attempt` at timestamp `start_ns`.

- Unchecked: `wraps ext/otel/span::span_start_at with semantic attributes; covered by ext/jobs unit tests`

### `job_span_finish(s: ext/otel/span::Span, batch: ext/otel/span::SpanBatch, m: JobOtelMetrics, outcome_kind: int, next_status: int, error_msg: bytes, end_ns: int) -> int`

Records job outcome (`completed`, `retried`, or `dead_lettered`), updates lock-free counters and
`jobs_execution_duration_ms` histogram, appends the span to `batch`, and returns non-negative
duration in ns.

- Returns `result >= 0`
- Unchecked: `records OTel span & atomic metrics; covered by ext/jobs unit tests`

### `job_otel_record_enqueue(m: JobOtelMetrics) -> unit`

Atomically increments `jobs_enqueued_total`.

- Unchecked: `increments atomic counter; covered by ext/jobs unit tests`

### `job_otel_record_reclaimed(m: JobOtelMetrics, count: int) -> unit`

Atomically adds `count` (`> 0`) to `jobs_reclaimed_total`.

- Unchecked: `increments atomic counter; covered by ext/jobs unit tests`

### `job_otel_record_outbox(m: JobOtelMetrics, published: bool) -> unit`

Atomically increments `outbox_published_total` (when `published == true`) or
`outbox_failed_total` (when `published == false`).

- Unchecked: `increments atomic counter; covered by ext/jobs unit tests`

### `job_otel_sync_stats(m: JobOtelMetrics, stats: ext/jobs/core::JobStats) -> unit`

Updates `jobs_in_flight`, `jobs_pending_depth`, and `jobs_dlq_depth` gauges from `stats`.

- Unchecked: `updates atomic gauges; covered by ext/jobs unit tests`

### `job_otel_prometheus_text(m: JobOtelMetrics) -> bytes`

Renders all `jobs_*` and `outbox_*` counters, gauges, and latency histogram in Prometheus /
OpenMetrics text exposition format.

- Returns `len(result) >= 32`
- Unchecked: `formats Prometheus text via ext/otel/metrics; covered by ext/jobs unit tests`

### `job_otel_export_traces_json(batch: ext/otel/span::SpanBatch) -> bytes`

Encodes buffered job execution spans in `batch` as an OTLP/HTTP JSON `ExportTraceServiceRequest`.

- Returns `len(result) >= 2`
- Unchecked: `delegates to ext/otel/otlp::encode_traces_json; covered by ext/jobs unit tests`

### `job_otel_export_all_otlp_json(service_name: bytes, ts_ns: int, m: JobOtelMetrics) -> bytes`

Bundles all 12 `JobOtelMetrics` counters, gauges, and latency histogram into a single batched
OTLP/HTTP JSON `ExportMetricsServiceRequest` via `ext/otel/otlp::MetricBatch`.

- Returns `len(result) >= 2`
- Unchecked: `delegates to ext/otel/otlp::MetricBatch; covered by ext/jobs unit tests`
