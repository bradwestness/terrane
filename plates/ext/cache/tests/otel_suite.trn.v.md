# ext/cache/tests/otel_suite

OpenTelemetry instrumentation unit tests for `ext/cache/otel`: verifies semantic cache &
backplane spans (`cache.system`, `cache.tier`, `cache.stampede_coalesced`,
`cache.backplane.direction`), lock-free atomic counters/gauges/latency histogram, Prometheus
text exposition (`cache_otel_prometheus_text`), and OTLP/HTTP JSON trace & histogram exports.

## Permissions
- Only: `alloc, async, clock, io, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/json` (allow: `alloc`)
- `ext/otel` (allow: `alloc, async, clock, io, rng`)
- `ext/cache` (allow: `alloc, async, clock, io, rng`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Overflow: checked

## Tests

### `test_cache_otel_spans_prometheus_and_otlp_exports() -> bool`
Verifies `cache_otel_new`, lookup and backplane span recording, `cache_otel_record_retry_shed`,
`cache_otel_sync_from_hybrid`, Prometheus exposition text, and OTLP JSON trace + histogram output.
