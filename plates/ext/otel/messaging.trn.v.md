# ext/otel/messaging

Transport-agnostic OpenTelemetry messaging instrumentation (`ext/otel/messaging`,
`Only: alloc, async, clock, io, rng`) for Apache Kafka (`ext/kafka`), NATS (`ext/nats`),
AMQP/RabbitMQ (`ext/amqp`), and custom event buses. Provides W3C `traceparent` header/property
injection & extraction, `PRODUCER`/`CONSUMER` semantic spans, lock-free atomic produced/consumed/
failed counters, consumer-lag gauge, explicit-bucket produce/consume latency histograms, Prometheus
exposition, and batched OTLP/HTTP JSON export via `ext/otel/otlp::MetricBatch`.

## Permissions
- Only: `alloc, async, clock, io, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/time` (allow: `clock`)
- `std/rand` (allow: `rng`)
- `std/async` (allow: `alloc, async`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Invariants
- `MessagingOtelMetrics`: `len(produce_duration_ms.bounds) == 10 and len(produce_duration_ms.buckets) == 11 and len(consume_duration_ms.bounds) == 10 and len(consume_duration_ms.buckets) == 11`

## Guidance
- Allocate `MessagingOtelMetrics` once at service startup via `messaging_otel_new()`.
- On producers (Kafka/NATS/AMQP), call `msg_begin_produce_span`, attach W3C `traceparent` via `msg_inject_traceparent_kv`, publish the message, and close with `msg_finish_produce_span`.
- On consumers, call `msg_begin_consume_span` with inbound headers to continue the upstream distributed trace, process the message, and close with `msg_finish_consume_span` (reporting live partition/queue lag).

## Behavior

### `messaging_otel_new() -> MessagingOtelMetrics`
Allocates lock-free messaging counters (`messaging_messages_produced_total`,
`messaging_messages_consumed_total`, `messaging_messages_failed_total`), consumer lag gauge
(`messaging_consumer_lag`), and millisecond latency histograms (`messaging_produce_duration_ms`,
`messaging_consume_duration_ms`).
- Returns `len(result.produce_duration_ms.bounds) == 10 and len(result.produce_duration_ms.buckets) == 11 and len(result.consume_duration_ms.bounds) == 10 and len(result.consume_duration_ms.buckets) == 11`

### `msg_inject_traceparent_kv(headers_kv: bytes, ctx: ext/otel/context::TraceCtx) -> bytes`
Appends `traceparent=<w3c-traceparent>\n` to newline-delimited `key=value` message headers when
`ctx.valid` is `true`, or returns a copy of `headers_kv` unchanged when invalid.
- Returns `len(result) >= len(headers_kv)`

### `msg_extract_traceparent_kv(headers_kv: bytes) -> ext/otel/context::TraceCtx`
Extracts a W3C `traceparent` value from newline-delimited `key=value` or `key: value` message
headers (case-insensitive key match), returning an invalid `TraceCtx` if absent or malformed.
- Unchecked: `parses W3C traceparent from message headers; covered by ext/otel E2E tests`

### `msg_begin_produce_span(parent: ext/otel/context::TraceCtx, system: bytes, destination: bytes, start_ns: int) -> ext/otel/span::Span`
Derives a child `TraceCtx` under `parent` (or mints a root trace) and starts a `SPAN_KIND_PRODUCER`
span tagged with `messaging.system`, `messaging.destination.name`, and
`messaging.operation.name = "publish"` at `start_ns`.
- Unchecked: `starts PRODUCER span with messaging semantic conventions; covered by ext/otel E2E tests`

### `msg_finish_produce_span(s: ext/otel/span::Span, batch: ext/otel/span::SpanBatch, m: MessagingOtelMetrics, ok: bool, err_msg: bytes, end_ns: int) -> int`
Ends produce span `s` at `end_ns`, updates `messaging_messages_produced_total` /
`messaging_messages_failed_total` and `messaging_produce_duration_ms`, pushes `s` into `batch`, and
returns non-negative duration in nanoseconds.
- Returns `result >= 0`
- Unchecked: `ends PRODUCER span and updates atomic messaging metrics; covered by ext/otel E2E tests`

### `msg_begin_consume_span(headers_kv: bytes, system: bytes, destination: bytes, group: bytes, offset: int, start_ns: int) -> ext/otel/span::Span`
Extracts upstream W3C `traceparent` from `headers_kv` via `msg_extract_traceparent_kv`, derives a
child `TraceCtx`, and starts a `SPAN_KIND_CONSUMER` span tagged with `messaging.system`,
`messaging.destination.name`, `messaging.operation.name = "receive"`,
`messaging.consumer.group.name`, and `messaging.kafka.offset` at `start_ns`.
- Unchecked: `extracts traceparent and starts CONSUMER span; covered by ext/otel E2E tests`

### `msg_finish_consume_span(s: ext/otel/span::Span, batch: ext/otel/span::SpanBatch, m: MessagingOtelMetrics, ok: bool, err_msg: bytes, lag: int, end_ns: int) -> int`
Ends consume span `s` at `end_ns`, updates `messaging_messages_consumed_total` /
`messaging_messages_failed_total`, `messaging_consumer_lag` (clamped `>= 0`), and
`messaging_consume_duration_ms`, pushes `s` into `batch`, and returns non-negative duration in ns.
- Returns `result >= 0`
- Unchecked: `ends CONSUMER span and updates atomic messaging metrics; covered by ext/otel E2E tests`

### `msg_otel_prometheus_text(m: MessagingOtelMetrics) -> bytes`
Renders all `messaging_*` counters, lag gauge, and produce/consume latency histograms in Prometheus /
OpenMetrics text exposition format.
- Returns `len(result) >= 32`
- Unchecked: `formats Prometheus text; covered by ext/otel E2E tests`

### `msg_otel_export_otlp_json(service_name: bytes, ts_ns: int, m: MessagingOtelMetrics) -> bytes`
Bundles all 6 `MessagingOtelMetrics` instruments into a single batched OTLP/HTTP JSON
`ExportMetricsServiceRequest` via `ext/otel/otlp::MetricBatch`.
- Returns `len(result) >= 2`
- Unchecked: `encodes batched OTLP JSON metrics; covered by ext/otel E2E tests`
