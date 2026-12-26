# ext/otel/otlp

Pure OTLP/HTTP JSON (`v1/traces`, `v1/metrics`, `v1/logs`) payload encoders with optional RFC 1952
`gzip` compression (`ext/otel/otlp`).

## Permissions
- Only: `alloc, async`

## Dependencies
- `std/alloc` (allow: `alloc`)
- `std/compress` (allow: `alloc`)
- `std/async` (allow: `alloc, async`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 1 MB
- Fuel: <= 1,000,000
- Overflow: checked

## Behavior

### `encode_traces_json(b: ext/otel/span::SpanBatch) -> bytes`

Wraps all serialized spans in `b` inside an OTLP/HTTP JSON `ExportTraceServiceRequest`
(`{"resourceSpans":[...]}`) tagged with `service.name = b.service_name`.

- Returns `len(result) >= 2`

### `encode_logs_json(service_name: bytes, log_records_csv: bytes) -> bytes`

Wraps comma-separated OTLP `LogRecord` JSON objects inside an OTLP/HTTP JSON
`ExportLogsServiceRequest` (`{"resourceLogs":[...]}`).

- Returns `len(result) >= 2`

### `encode_counter_metric_json(service_name: bytes, ts_ns: int, name: bytes, help: bytes, value: int) -> bytes`

Encodes a single monotonic cumulative `Sum` counter metric as an OTLP/HTTP JSON
`ExportMetricsServiceRequest` (`{"resourceMetrics":[...]}`).

- Returns `len(result) >= 2`

### `encode_hist_metric_json(service_name: bytes, ts_ns: int, h: ext/otel/metrics::AtomicHist) -> bytes`

Encodes an explicit-bucket `AtomicHist` as an OTLP/HTTP JSON `ExportMetricsServiceRequest`
(`{"resourceMetrics":[...]}` with `explicitBounds` and `bucketCounts`).

- Returns `len(result) >= 2`

### `metric_batch_new(service_name: bytes) -> MetricBatch`

Creates a bounded multi-metric OTLP/HTTP JSON `MetricBatch` for `service_name` so multiple
counters, gauges, and histograms can be exported in a single `/v1/metrics` POST.

- Returns `result.count == 0`

### `metric_batch_count(b: MetricBatch) -> int`

Returns the number of metrics currently buffered in `b`.

- Returns `result >= 0 and (b.count >= 0 implies result == b.count) and (b.count < 0 implies result == 0)`

### `metric_batch_add_counter(b: MetricBatch, ts_ns: int, c: ext/otel/metrics::AtomicCounter) -> unit`

Appends a monotonic cumulative `Sum` counter metric entry to `b`.

- Unchecked: `appends serialized OTLP Sum counter JSON to MetricBatch; covered by ext/otel tests`

### `metric_batch_add_gauge(b: MetricBatch, ts_ns: int, g: ext/otel/metrics::AtomicGauge) -> unit`

Appends a `Gauge` metric entry to `b`.

- Unchecked: `appends serialized OTLP Gauge JSON to MetricBatch; covered by ext/otel tests`

### `metric_batch_add_hist(b: MetricBatch, ts_ns: int, h: ext/otel/metrics::AtomicHist) -> unit`

Appends an explicit-bucket `Histogram` metric entry to `b`.

- Unchecked: `appends serialized OTLP Histogram JSON to MetricBatch; covered by ext/otel tests`

### `metric_batch_finish_json(b: MetricBatch) -> bytes`

Wraps all buffered metrics in `b` inside a single OTLP/HTTP JSON `ExportMetricsServiceRequest`
(`{"resourceMetrics":[...]}`) payload.

- Returns `len(result) >= 2`
- Unchecked: `formats OTLP ExportMetricsServiceRequest JSON; covered by ext/otel tests`

### `compress_otlp_gzip(json_payload: bytes) -> bytes`

Compresses `json_payload` with RFC 1952 GZIP (`std/compress/gzip::gzip_compress`), returning empty
bytes on failure.
