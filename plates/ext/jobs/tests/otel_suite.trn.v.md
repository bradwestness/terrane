# ext/jobs/tests/otel_suite

OpenTelemetry instrumentation tests for `ext/jobs/otel`: semantic job execution spans
(`completed`, `retried`, `dead_lettered`), atomic counters, queue depth gauges, latency histogram,
Prometheus text exposition, and valid RFC 8259 OTLP/HTTP JSON trace & metric batch exports.

## Permissions
- Only: `alloc, async, clock, io, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/json` (allow: `alloc`)
- `ext/otel` (allow: `alloc, async, clock, io, rng`)
- `ext/jobs` (allow: `alloc, async, clock, io, rng`)

## Limits
- Wasm size: <= 96 KB
- Memory: <= 2 MB
- Fuel: <= 10,000,000
- Overflow: checked

## Tests

### `test_job_otel_spans_prometheus_and_otlp_exports() -> bool`
Verifies `job_otel_new`, `job_span_start`/`job_span_finish`, `job_otel_record_enqueue`,
`job_otel_record_reclaimed`, `job_otel_record_outbox`, `job_otel_sync_stats`, Prometheus text
output, and valid JSON OTLP trace & batched metric exports.
