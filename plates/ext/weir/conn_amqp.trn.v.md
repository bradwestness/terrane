# ext/weir/conn_amqp

Thin, opt-in AMQP 0-9-1 / RabbitMQ queue connector adapter (`ext/weir/conn_amqp`) wiring
`ext/amqp/client` into `ext/weir/host` as pluggable fault-isolated `SourcePollFn` queue consumers
and publisher-confirmed `SinkWriteFn` producers.

## Permissions
- Only: `alloc, async, clock, fs, io, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/time` (allow: `alloc, clock`)
- `ext/amqp` (allow: `alloc, clock, fs, net, rng`)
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
- Pass `amqp_source_poll(weir_host_ingestor(h), cfg, queue, signal_id)` to `weir_host_spawn_source` to consume an AMQP queue with explicit `Basic.Ack` after ingestion succeeds and automatic `STEP_TRANSIENT` reconnect/backoff on broker drop.
- Pass `amqp_sink_write(cfg, exchange, routing_key, content_type)` into your `WeirHost` sink dispatcher for publisher-confirmed AMQP publishing.

## Behavior

### `amqp_source_poll(ingest: ext/weir/envelope::IngestFn, cfg: ext/amqp/client::AmqpConfig, queue: bytes, signal_id: bytes) -> ext/weir/envelope::SourcePollFn`
Creates a resilient, `arena_scope`-safe AMQP 0-9-1 queue consumer closure for
`weir_host_spawn_source`. Pulls deliveries from `queue` via `amqp_basic_get`, normalizes each into
`SignalEnvelope` (`SRC_AMQP`), calls `ingest(ev)`, and acknowledges (`amqp_ack`) on success or
requeues (`amqp_nack`) on routing error. Returns `0` when the queue is empty, `1` when a delivery
was processed, or `STEP_TRANSIENT` (`-1`) on broker disconnect.
- Unchecked: `constructs live AMQP TCP/TLS SourcePollFn closure; covered by E2E multi-source tests`

### `amqp_sink_write(cfg: ext/amqp/client::AmqpConfig, exchange: bytes, routing_key: bytes, content_type: bytes) -> ext/weir/envelope::SinkWriteFn`
Creates a publisher-confirmed AMQP 0-9-1 producer closure for `WeirHost` sink dispatch that
publishes `RouteResult.out_payload` to `(exchange, routing_key)`. Returns `0` on broker confirm or
`-1` on transport/broker error.
- Unchecked: `constructs live AMQP TCP/TLS SinkWriteFn closure; covered by E2E multi-source tests`
