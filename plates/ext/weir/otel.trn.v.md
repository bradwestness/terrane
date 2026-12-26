# ext/weir/otel

End-to-end OpenTelemetry distributed tracing and metrics (`ext/weir/otel`,
`Only: alloc, async, clock, io, rng`) for **Weir** event-flow topologies (`Signal` -> `Valve` ->
`Stock`/`Sink`/`DLQ`). Propagates W3C `traceparent` across inbound messaging/webhook signals,
correlates child spans through decision valves, cache/DB lookups, and downstream sinks/DLQs, tracks
lock-free `weir_events_total`, `weir_dlq_shed_total`, `weir_gate_flips_total`, `weir_conserved`,
`weir_max_stock_util_bps`, and `weir_event_duration_ms` histograms, merges Weir + per-stock +
process runtime + optional `ext/cache/otel` into a unified Prometheus `/metrics` scrape, and exports
all metrics in a single batched OTLP/HTTP JSON payload via `ext/otel/otlp::MetricBatch`.

## Permissions
- Only: `alloc, async, clock, io, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `ext/otel` (allow: `alloc, async, clock, io, rng`)
- `ext/weir/stock` (allow: `alloc`)
- `ext/weir/graph` (allow: `alloc`)
- `ext/weir/runtime` (allow: `alloc`)
- `ext/weir/ui` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 2 MB
- Fuel: <= 10,000,000
- Max fn params: <= 8
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Invariants
- `WeirOtelMetrics`: `len(event_duration_ms.bounds) == 10 and len(event_duration_ms.buckets) == 11`

## Guidance
- Allocate `WeirOtelMetrics` once at startup via `weir_otel_new()`.
- Trace each live Weir event with `weir_span_start_signal` (extracting inbound W3C `traceparent` from Kafka/NATS/AMQP/HTTP headers) -> `weir_span_start_valve` (linking cache/DB child spans to the valve `TraceCtx`) -> `weir_span_start_sink` -> `weir_span_finish_flow`.
- Call `weir_otel_sync_engine(m, eng)` and expose unified `/metrics` via `weir_otel_prometheus_text(m, eng, cache_prom)` (or export OTLP JSON via `weir_otel_export_otlp_json`).

## Behavior

### `weir_otel_new() -> WeirOtelMetrics`
Allocates lock-free Weir OTel counters (`weir_otel_events_total`, `weir_otel_dlq_shed_total`,
`weir_otel_gate_flips_total`), gauges (`weir_otel_conserved`, `weir_otel_max_stock_util_bps`), and
explicit-bucket millisecond flow latency histogram (`weir_event_duration_ms`).
- Returns `len(result.event_duration_ms.bounds) == 10 and len(result.event_duration_ms.buckets) == 11`

### `weir_span_start_signal(headers_kv: bytes, signal_node: bytes, source_kind: bytes, start_ns: int) -> ext/otel/span::Span`
Extracts inbound W3C `traceparent` from `headers_kv` (supporting both `traceparent=...` and
`traceparent: ...`), derives a child `TraceCtx`, and starts a `SPAN_KIND_CONSUMER` Weir signal
span tagged with `weir.stage = "signal"`, `weir.node`, and `weir.source` at `start_ns`.
- Unchecked: `starts Weir signal CONSUMER span; covered by ext/weir E2E tests`

### `weir_span_start_valve(parent: ext/otel/context::TraceCtx, valve_node: bytes, start_ns: int) -> ext/otel/span::Span`
Derives a child `TraceCtx` under `parent` and starts a `SPAN_KIND_INTERNAL` Weir valve decision
span tagged with `weir.stage = "valve"` and `weir.node` at `start_ns`.
- Unchecked: `starts Weir valve INTERNAL span; covered by ext/weir E2E tests`

### `weir_span_start_sink(parent: ext/otel/context::TraceCtx, sink_node: bytes, is_dlq: bool, start_ns: int) -> ext/otel/span::Span`
Derives a child `TraceCtx` under `parent` and starts a `SPAN_KIND_PRODUCER` Weir sink/DLQ egress
span tagged with `weir.stage = "dlq" | "sink"`, `weir.node`, and `weir.dlq` at `start_ns`.
- Unchecked: `starts Weir sink/DLQ PRODUCER span; covered by ext/weir E2E tests`

### `weir_span_finish_flow(s: ext/otel/span::Span, batch: ext/otel/span::SpanBatch, m: WeirOtelMetrics, routed_to_dlq: bool, conserved: bool, end_ns: int) -> int`
Ends Weir flow span `s` at `end_ns`, stamps `weir.routed_to_dlq` and `weir.conserved`, increments
`weir_otel_events_total` (and `weir_otel_dlq_shed_total` when `routed_to_dlq`), observes
`weir_event_duration_ms`, appends `s` into `batch`, and returns non-negative duration in ns.
- Returns `result >= 0`
- Unchecked: `ends Weir flow span and updates atomic Weir metrics; covered by ext/weir E2E tests`

### `weir_otel_record_gate_flips(m: WeirOtelMetrics, flips: int) -> unit`
Atomically adds `flips` (`> 0`) to `weir_otel_gate_flips_total`.
- Unchecked: `increments atomic gate-flip counter; covered by ext/weir E2E tests`

### `weir_otel_sync_engine(m: WeirOtelMetrics, eng: ext/weir/runtime::WeirEngine) -> unit`
Synchronizes `weir_otel_conserved` (`1` or `0`) and live peak stock utilization
`weir_otel_max_stock_util_bps` (`0..=10000`) from `eng`.
- Unchecked: `scans live WeirEngine stocks and updates atomic gauges; covered by ext/weir E2E tests`

### `weir_otel_prometheus_text(m: WeirOtelMetrics, eng: ext/weir/runtime::WeirEngine, extra_prom: bytes) -> bytes`
Renders unified Prometheus / OpenMetrics text merging `WeirOtelMetrics` (counters, gauges,
`weir_event_duration_ms` histogram), per-stock `ext/weir/ui::ui_prometheus_metrics(eng)`, process
runtime metrics (`prom_push_runtime_metrics`), and optional `extra_prom` (e.g. `ext/cache/otel`,
`ext/otel/messaging`, or `ext/otel/db`).
- Returns `len(result) >= 32`
- Unchecked: `composes unified Weir Prometheus exposition text; covered by ext/weir E2E tests`

### `weir_otel_export_otlp_json(service_name: bytes, ts_ns: int, m: WeirOtelMetrics) -> bytes`
Bundles all 6 `WeirOtelMetrics` counters, gauges, and latency histogram into a single batched
OTLP/HTTP JSON `ExportMetricsServiceRequest` via `ext/otel/otlp::MetricBatch`.
- Returns `len(result) >= 2`
- Unchecked: `encodes batched Weir OTLP JSON metrics; covered by ext/weir E2E tests`
