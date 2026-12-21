# ext/otel/tests/otel_suite

Pure-allocation unit tests for `ext/otel/{context,span,log,otlp}`: W3C `traceparent` parsing and
propagation, `Server-Timing` formatting, span attributes, deterministic sampling, OTLP/HTTP JSON
trace/log/metric encoding, and RFC 1952 gzip compression.

## Permissions
- Only: `alloc`

## Dependencies
- `std` (allow: `alloc`)
- `ext/otel` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Fuel: <= 1,000,000

## Tests

### `test_traceparent_roundtrip_and_rejection() -> bool`

Verifies W3C `traceparent` round-trip parsing, header extraction, child span derivation, and
rejection of invalid/zero traceparent inputs.

### `test_span_batch_otlp_json_and_logs() -> bool`

Builds root and child spans with typed attributes, verifies deterministic sampling, OTLP/HTTP JSON
encoding (validated by `std/json/parser::validate`), gzip compression round-trip, and
trace-correlated JSON log formatting.

### `test_headers_sampling_and_http_helpers() -> bool`

Verifies deterministic ratio sampling (`0%`, `100%`, boundary), `OTEL_EXPORTER_OTLP_HEADERS`
comma/percent decoding (`parse_otlp_headers_env`), outbound `traceparent` header injection, and
Prometheus `/metrics` HTTP response formatting.
