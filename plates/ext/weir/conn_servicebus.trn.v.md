# ext/weir/conn_servicebus

Thin, opt-in **Azure Service Bus** (AMQP 1.0) connector adapter (`ext/weir/conn_servicebus`)
wiring `ext/servicebus/client` into `ext/weir/host` as pluggable fault-isolated `SourcePollFn`
Queue/Subscription Peek-Lock consumers and broker-confirmed `SinkWriteFn` Queue/Topic producers.

## Permissions
- Only: `alloc, async, clock, fs, io, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/time` (allow: `alloc, clock`)
- `ext/servicebus` (allow: `alloc, clock, fs, net, rng`)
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
- Pass `servicebus_source_poll(weir_host_ingestor(h), cfg, entity_path, signal_id, timeout_ms)` to `weir_host_spawn_source` to consume an Azure Service Bus Queue (`"queue.1"`) or Topic Subscription (`"topic.1/Subscriptions/subscription.3"`) in Peek-Lock mode with explicit `sb_complete` after ingestion succeeds, `sb_abandon` on routing error, and automatic `STEP_TRANSIENT` backoff/circuit-breaker recovery on broker disconnect.
- Pass `servicebus_sink_write(cfg, entity_path, content_type)` into your `WeirHost` sink dispatcher to publish routed events to an Azure Service Bus Queue or Topic with `out_headers_kv` forwarded as AMQP `ApplicationProperties`.

## Behavior

### `servicebus_source_poll(ingest: ext/weir/envelope::IngestFn, cfg: ext/servicebus/session::SbConfig, entity_path: bytes, signal_id: bytes, timeout_ms: int) -> ext/weir/envelope::SourcePollFn`
Creates a resilient, `arena_scope`-safe Azure Service Bus Peek-Lock consumer closure for
`weir_host_spawn_source`. Receives a message from `entity_path` waiting up to `timeout_ms` ms,
normalizes it into `SignalEnvelope` (`SRC_SERVICEBUS`, preserving `message_id`/`correlation_id` as
`key` and `app_props_kv` as `headers_kv`), invokes `ingest(ev)`, and settles via `sb_complete` on
success or `sb_abandon` on routing failure. Returns `0` when the queue/subscription is empty, `1`
when a delivery was processed, or `STEP_TRANSIENT` (`-1`) on broker/network error.
- Unchecked: `constructs live Azure Service Bus TCP/TLS SourcePollFn closure; covered by E2E and container suites`

### `servicebus_sink_write(cfg: ext/servicebus/session::SbConfig, entity_path: bytes, content_type: bytes) -> ext/weir/envelope::SinkWriteFn`
Creates a broker-confirmed Azure Service Bus Queue/Topic producer closure for `WeirHost` sink
dispatch that sends `RouteResult.out_payload` (forwarding `out_key` as `message_id` and
`out_headers_kv` as AMQP `ApplicationProperties`) to `entity_path`. Returns `0` on broker
`Accepted` disposition or `-1` on transport/broker error.
- Unchecked: `constructs live Azure Service Bus TCP/TLS SinkWriteFn closure; covered by E2E and container suites`
