# ext/otel/export

OpenTelemetry `OTEL_*` environment configuration (`config_from_env`, `parse_otlp_headers_env`),
OTLP/HTTP JSON exporters (`export_traces_http`, `export_metrics_json_http`, `export_logs_json_http`)
with optional RFC 1952 gzip compression, and local `stdout` JSONL exporter (`export_traces_stdout`).

## Permissions
- Only: `alloc, clock, rng, fs, http, io, net`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/io` (allow: `alloc, io`)
- `std/http` (allow: `alloc`)
- `ext/http` (allow: `alloc, clock, rng, fs, http, io, net`)

## Limits
- Wasm size: <= 320 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Behavior

### `parse_otlp_headers_env(raw: bytes) -> bytes`

Parses an `OTEL_EXPORTER_OTLP_HEADERS` comma-separated `key=value` string into newline-delimited
`key: value\n` HTTP headers, trimming surrounding ASCII whitespace on each key and value and
percent-decoding `%XX` sequences in values (per the OTel OTLP headers specification).

| raw | returns |
| --- | --- |
| "" | "" |
| "X-Api-Key=abc123" | "X-Api-Key: abc123\n" |
| "Authorization=Bearer%20tok, X-Org=acme" | "Authorization: Bearer tok\nX-Org: acme\n" |

### `config_new(service_name: bytes, endpoint: bytes, headers: bytes, use_gzip: bool) -> OtlpConfig`

Constructs an explicit `OtlpConfig`.

### `config_from_env(default_service: bytes) -> OtlpConfig`

Reads `OTEL_SERVICE_NAME`, `OTEL_EXPORTER_OTLP_ENDPOINT`, `OTEL_EXPORTER_OTLP_HEADERS`, and
`OTEL_EXPORTER_OTLP_COMPRESSION` (`"gzip"`) from process environment variables.

### `export_traces_http(cfg: OtlpConfig, batch: ext/otel/span::SpanBatch) -> bool`

Encodes `batch` via `ext/otel/otlp::encode_traces_json`, POSTs it to `<cfg.endpoint>/v1/traces`
with `Content-Type: application/json` (and optional gzip request compression), clears `batch` on
2xx success, and returns `true` on success or empty/disabled export.

### `export_metrics_json_http(cfg: OtlpConfig, otlp_json: bytes) -> bool`

POSTs pre-encoded OTLP/HTTP metrics JSON to `<cfg.endpoint>/v1/metrics`, returning `true` on 2xx
or empty/disabled export.

### `export_logs_json_http(cfg: OtlpConfig, otlp_json: bytes) -> bool`

POSTs pre-encoded OTLP/HTTP logs JSON to `<cfg.endpoint>/v1/logs`, returning `true` on 2xx or
empty/disabled export.

### `export_traces_stdout(batch: ext/otel/span::SpanBatch) -> unit`

Writes `ext/otel/otlp::encode_traces_json(batch)` followed by `\n` to stdout and clears `batch`
(zero network egress).
