# ext/otel/db

Driver-agnostic OpenTelemetry database & connection-pool instrumentation (`ext/otel/db`,
`Only: alloc, async, clock, io, rng`) for PostgreSQL (`ext/postgres`), MySQL (`ext/mysql`),
MSSQL (`ext/mssql`), MongoDB (`ext/mongo`), Redis (`ext/redis`), Cassandra (`ext/cassandra`),
ClickHouse (`ext/clickhouse`), and SQLite (`ext/sqlite`). Provides lock-free query/error counters,
active/idle pool gauges, explicit-bucket query latency histograms, `CLIENT` spans with W3C
`Server-Timing` formatting, Prometheus exposition, and batched OTLP/HTTP JSON export via
`ext/otel/otlp::MetricBatch`.

## Permissions
- Only: `alloc, async, clock, io, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/time` (allow: `clock`)
- `std/rand` (allow: `rng`)
- `std/async` (allow: `alloc, async`)

## Limits
- Wasm size: <= 48 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Max fn params: <= 8
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Invariants
- `DbOtelMetrics`: `len(query_duration_ms.bounds) == 10 and len(query_duration_ms.buckets) == 11`

## Guidance
- Allocate `DbOtelMetrics` once at service startup via `db_otel_new()`, sync pool gauges via `db_otel_sync_pool(m, active, idle)`, and wrap queries with `db_otel_begin_span` + `db_otel_finish_span` (passing the returned `db;dur=...` timing directly into `ext/otel/http::app_finish_span`).

## Behavior

### `db_otel_new() -> DbOtelMetrics`
Allocates lock-free DB counters (`db_client_queries_total`, `db_client_errors_total`), pool gauges
(`db_client_connections_active`, `db_client_connections_idle`), and explicit-bucket query latency
histogram (`db_client_query_duration_ms`).
- Returns `len(result.query_duration_ms.bounds) == 10 and len(result.query_duration_ms.buckets) == 11`

### `db_otel_sync_pool(m: DbOtelMetrics, active_conns: int, idle_conns: int) -> unit`
Updates `db_client_connections_active` and `db_client_connections_idle` gauges (clamped `>= 0`).
- Unchecked: `updates atomic DB pool gauges; covered by ext/otel E2E tests`

### `db_otel_begin_span(parent: ext/otel/context::TraceCtx, db_system: bytes, operation: bytes, target: bytes, start_ns: int) -> ext/otel/span::Span`
Derives a child `TraceCtx` under `parent` and starts a `SPAN_KIND_CLIENT` DB span tagged with
`db.system`, `db.operation.name`, and (when non-empty) `db.collection.name` at `start_ns`.
- Unchecked: `starts DB CLIENT span with semantic attributes; covered by ext/otel E2E tests`

### `db_otel_finish_span(s: ext/otel/span::Span, batch: ext/otel/span::SpanBatch, m: DbOtelMetrics, ok: bool, err_msg: bytes, end_ns: int) -> bytes`
Ends DB span `s` at `end_ns`, updates `db_client_queries_total`, `db_client_errors_total`, and
`db_client_query_duration_ms`, pushes `s` into `batch`, and returns a W3C `Server-Timing` token
(`db;dur=...`) ready to compose with HTTP responses.
- Returns `len(result) >= 6`
- Unchecked: `ends DB span, updates atomic DB metrics, and formats Server-Timing; covered by ext/otel E2E tests`

### `db_otel_prometheus_text(m: DbOtelMetrics) -> bytes`
Renders all `db_client_*` counters, pool gauges, and query latency histogram in Prometheus /
OpenMetrics text exposition format.
- Returns `len(result) >= 32`
- Unchecked: `formats Prometheus text; covered by ext/otel E2E tests`

### `db_otel_export_otlp_json(service_name: bytes, ts_ns: int, m: DbOtelMetrics) -> bytes`
Bundles all 5 `DbOtelMetrics` instruments into a single batched OTLP/HTTP JSON
`ExportMetricsServiceRequest` via `ext/otel/otlp::MetricBatch`.
- Returns `len(result) >= 2`
- Unchecked: `encodes batched OTLP JSON metrics; covered by ext/otel E2E tests`
