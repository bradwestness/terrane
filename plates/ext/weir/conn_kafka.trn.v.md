# ext/weir/conn_kafka

Thin, opt-in Apache Kafka connector adapter (`ext/weir/conn_kafka`) wiring `ext/kafka/client`
into `ext/weir/host` as pluggable fault-isolated `SourcePollFn` topic consumers and resilient
`SinkWriteFn` topic producers.

## Permissions
- Only: `alloc, async, clock, fs, io, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/time` (allow: `alloc, clock`)
- `ext/kafka` (allow: `alloc, clock, fs, net, rng`)
- `ext/weir/envelope` (allow: `alloc`)

## Limits
- Wasm size: <= 352 KB
- Memory: <= 8 MB
- Fuel: <= 20,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Pass `kafka_source_poll(weir_host_ingestor(h), cfg, topic, partition, start_offset, signal_id)` to `weir_host_spawn_source` for each Kafka topic you want to consume in isolation. On broker disconnect or fetch failure, the adapter returns `STEP_TRANSIENT` (`-1`) so `WeirHost`'s per-worker jittered backoff and circuit breaker recover automatically without affecting other consumers or the HTTP API.
- Pass `kafka_sink_write(cfg, topic, partition, codec)` inside your `WeirHost` sink dispatcher to produce transformed events to Kafka under per-sink circuit-breaker and DLQ shedding protection.

## Behavior

### `kafka_source_poll(ingest: ext/weir/envelope::IngestFn, cfg: ext/kafka/client::KafkaConfig, topic: bytes, partition: int, start_offset: int, signal_id: bytes) -> ext/weir/envelope::SourcePollFn`
Creates a resilient, `arena_scope`-safe Kafka partition consumer closure for
`weir_host_spawn_source`. Each poll connects to `(cfg.host, cfg.port)`, resolves `start_offset`
via `ListOffsets` (`OFFSET_EARLIEST`) when `< 0`, fetches the next batch from `topic[partition]`,
normalizes each record into `SignalEnvelope` (`SRC_KAFKA`) and calls `ingest(ev)`, advancing its
offset cursor after ingestion. Returns the count of processed records (`>= 0`) on success or
`STEP_TRANSIENT` (`-1`) on broker/network failure.
- Unchecked: `constructs live Kafka TCP/TLS SourcePollFn closure; covered by E2E multi-source tests`

### `kafka_sink_write(cfg: ext/kafka/client::KafkaConfig, topic: bytes, partition: int, codec: int) -> ext/weir/envelope::SinkWriteFn`
Creates a resilient Kafka producer closure for `WeirHost` sink dispatch that writes
`(RouteResult.out_key, RouteResult.out_payload)` to `topic[partition]` using `codec` (`CODEC_NONE`,
`CODEC_GZIP`, or `CODEC_ZSTD`). Returns `0` on broker ack or `-1` on transport/broker error so
`WeirHost` retries with jitter and sheds to DLQ if the broker remains down.
- Unchecked: `constructs live Kafka TCP/TLS SinkWriteFn closure; covered by E2E multi-source tests`
