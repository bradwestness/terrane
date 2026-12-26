# ext/otel

First-party, capability-tiered, Z3-verified **OpenTelemetry** observability library built strictly
on `std/` and sibling `ext/` plates with zero ambient global state and zero cost when unused:
- `ext/otel/context` (`Only: alloc`) — W3C Trace Context (`traceparent` / `tracestate`) and
  `Server-Timing` header formatting
- `ext/otel/span` (`Only: alloc, clock, rng`) — nanosecond spans, semantic attributes,
  deterministic sampling, and bounded `SpanBatch` collection
- `ext/otel/log` (`Only: alloc, clock`) — trace-correlated structured JSON log lines and OTLP log
  records
- `ext/otel/metrics` (`Only: alloc, async`) — lock-free atomic counters, gauges, explicit-bucket
  histograms, and Prometheus/OpenMetrics `/metrics` exposition
- `ext/otel/otlp` (`Only: alloc, async`) — pure OTLP/HTTP JSON (`v1/traces`, `v1/metrics`,
  `v1/logs`) encoders with optional `gzip` compression
- `ext/otel/export` (`Only: alloc, clock, fs, http, io, net`) — `OTEL_*` environment configuration,
  OTLP/HTTP JSON exporter, and local stdout JSONL exporter
- `ext/otel/http` (`Only: alloc, async, clock, fs, http, io, net, rng`) — HTTP server/client and
  Pave request/view/SQLite/CLI instrumentation adapters
- `ext/otel/messaging` (`Only: alloc, async, clock, io, rng`) — W3C `traceparent` header
  injection/extraction and `PRODUCER`/`CONSUMER` spans, consumer lag, and latency histograms for
  Kafka, NATS, AMQP, and custom event buses
- `ext/otel/db` (`Only: alloc, async, clock, io, rng`) — database `CLIENT` spans, connection-pool
  active/idle gauges, query error counters, latency histograms, and `Server-Timing` composition for
  PostgreSQL, MySQL, MSSQL, MongoDB, Redis, Cassandra, ClickHouse, and SQLite

## Permissions
- Only: `alloc, async, clock, fs, http, io, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/io` (allow: `alloc, io`)
- `std/compress` (allow: `alloc`)
- `std/time` (allow: `clock`)
- `std/rand` (allow: `rng`)
- `std/async` (allow: `alloc, async`)
- `std/http` (allow: `alloc, net`)
- `ext/http` (allow: `alloc, async, clock, rng, fs, http, io, net`)
- `ext/pave` (allow: `alloc`)

## Limits
- Wasm size: <= 320 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 1,200
- Overflow: checked
