# ext/cache/otel

OpenTelemetry instrumentation (`ext/cache/otel`, built directly on `ext/otel/{context,span,metrics,otlp}`)
for Terrane's FusionCache-style Hybrid L1/L2 Cache + Backplane. Provides lock-free atomic counters,
gauges, and explicit-bucket latency histograms (`CacheOtelMetrics`), semantic cache & backplane
spans (`cache_span_*`), Prometheus / OpenMetrics text exposition (`cache_otel_prometheus_text`),
and OTLP/HTTP JSON trace & metric payloads.

## Permissions
- Only: `alloc, async, clock, io, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `ext/otel` (allow: `alloc, async, clock, io, rng`)
- `ext/cache/l1` (allow: `alloc`)
- `ext/cache/hybrid` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 2 MB
- Fuel: <= 10,000,000
- Max fn params: <= 8
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Invariants
- `CacheOtelMetrics`: `len(op_duration_ms.bounds) == 10 and len(op_duration_ms.buckets) == 11`

## Guidance
- Allocate `CacheOtelMetrics` once at service startup via `cache_otel_new()`, wrap cache lookups and backplane broadcasts with `cache_span_start` + `cache_span_finish_lookup` / `cache_span_finish_backplane`, call `cache_otel_sync_from_hybrid` before scraping, and expose `cache_otel_prometheus_text` on `/metrics` (or ship OTLP JSON via `cache_otel_export_traces_json`).

## Behavior

### `cache_otel_new() -> CacheOtelMetrics`
Allocates lock-free OpenTelemetry counters (`cache_l1_hits_total`, `cache_l2_hits_total`,
`cache_negative_hits_total`, `cache_misses_total`, `cache_failsafe_activations_total`,
`cache_stampede_coalesced_total`, `cache_retry_storm_shed_total`,
`cache_backplane_emitted_total`, `cache_backplane_applied_total`, `cache_l2_errors_total`),
gauges (`cache_l1_entries`, `cache_l2_breaker_open`), and an explicit-bucket millisecond latency
histogram (`cache_operation_duration_ms`).
- Returns `len(result.op_duration_ms.bounds) == 10 and len(result.op_duration_ms.buckets) == 11`

### `cache_span_start(parent: ext/otel/context::TraceCtx, op_name: bytes, instance_id: bytes, key: bytes, start_ns: int) -> ext/otel/span::Span`
Starts a semantic cache `Span` tagged with `cache.system = "terrane.hybrid"`,
`cache.operation`, `cache.instance_id`, and `cache.key` at explicit timestamp `start_ns`.
- Unchecked: `wraps ext/otel/span::span_start_at with semantic attributes; covered by ext/cache unit tests`

### `cache_span_finish_lookup(s: ext/otel/span::Span, batch: ext/otel/span::SpanBatch, m: CacheOtelMetrics, tier: bytes, hit: bool, failsafe: bool, coalesced: bool, end_ns: int) -> int`
Records lookup outcome attributes (`cache.tier`, `cache.hit`, `cache.failsafe`,
`cache.stampede_coalesced`), increments matching lock-free counters, observes duration in
`cache_operation_duration_ms`, appends the span to `batch`, and returns non-negative duration in ns.
- Returns `result >= 0`
- Unchecked: `records OTel span & atomic metrics; covered by ext/cache unit tests`

### `cache_span_finish_backplane(s: ext/otel/span::Span, batch: ext/otel/span::SpanBatch, m: CacheOtelMetrics, is_publish: bool, bp_op: int, applied: bool, end_ns: int) -> int`
Records backplane publish or receive attributes (`cache.backplane.direction`, `cache.backplane.op`,
`cache.backplane.applied`), updates backplane counters and latency histogram, appends the span to
`batch`, and returns non-negative duration in ns.
- Returns `result >= 0`
- Unchecked: `records OTel backplane span & atomic metrics; covered by ext/cache unit tests`

### `cache_otel_record_retry_shed(m: CacheOtelMetrics) -> unit`
Atomically increments `cache_retry_storm_shed_total` when retry-storm protection sheds a retry.
- Unchecked: `increments atomic counter; covered by ext/cache unit tests`

### `cache_otel_record_l2_error(m: CacheOtelMetrics) -> unit`
Atomically increments `cache_l2_errors_total` on an L2 backend failure.
- Unchecked: `increments atomic counter; covered by ext/cache unit tests`

### `cache_otel_sync_from_hybrid(m: CacheOtelMetrics, hc: ext/cache/hybrid::HybridCache, now_ms: int) -> unit`
Synchronizes live gauges (`cache_l1_entries` and `cache_l2_breaker_open`) from `hc` at `now_ms`.
- Unchecked: `updates atomic gauges from HybridCache; covered by ext/cache unit tests`

### `cache_otel_prometheus_text(m: CacheOtelMetrics) -> bytes`
Renders all `cache_*` counters, gauges, and explicit-bucket latency histogram in Prometheus /
OpenMetrics text exposition format.
- Returns `len(result) >= 32`
- Unchecked: `formats Prometheus text via ext/otel/metrics; covered by ext/cache unit tests`

### `cache_otel_export_traces_json(batch: ext/otel/span::SpanBatch) -> bytes`
Encodes buffered cache spans in `batch` as an OTLP/HTTP JSON `ExportTraceServiceRequest`.
- Returns `len(result) >= 2`
- Unchecked: `delegates to ext/otel/otlp::encode_traces_json; covered by ext/cache unit tests`

### `cache_otel_export_hist_otlp_json(service_name: bytes, ts_ns: int, m: CacheOtelMetrics) -> bytes`
Encodes `cache_operation_duration_ms` as an OTLP/HTTP JSON `ExportMetricsServiceRequest`.
- Returns `len(result) >= 2`
- Unchecked: `delegates to ext/otel/otlp::encode_hist_metric_json; covered by ext/cache unit tests`

### `cache_otel_export_all_otlp_json(service_name: bytes, ts_ns: int, m: CacheOtelMetrics) -> bytes`
Bundles all 13 `CacheOtelMetrics` counters, gauges, and latency histogram into a single batched
OTLP/HTTP JSON `ExportMetricsServiceRequest` via `ext/otel/otlp::MetricBatch`.
- Returns `len(result) >= 2`
- Unchecked: `delegates to ext/otel/otlp::MetricBatch; covered by ext/cache unit tests`
