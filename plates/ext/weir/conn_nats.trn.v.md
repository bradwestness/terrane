# ext/weir/conn_nats

Thin, opt-in NATS Core & JetStream connector adapter (`ext/weir/conn_nats`) wiring
`ext/nats/client` into `ext/weir/host` as pluggable fault-isolated `SourcePollFn` subscribers and
`SinkWriteFn` publishers.

## Permissions
- Only: `alloc, async, clock, fs, io, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/time` (allow: `alloc, clock`)
- `ext/nats` (allow: `alloc, clock, fs, net, rng`)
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
- Pass `nats_source_poll(weir_host_ingestor(h), cfg, subject, queue_group, signal_id)` to `weir_host_spawn_source` for fault-isolated NATS subscription consumption, and `nats_sink_write(cfg, subject)` inside your `WeirHost` sink dispatcher.

## Behavior

### `nats_source_poll(ingest: ext/weir/envelope::IngestFn, cfg: ext/nats/client::NatsConfig, subject: bytes, queue_group: bytes, signal_id: bytes) -> ext/weir/envelope::SourcePollFn`
Creates a resilient, `arena_scope`-safe NATS Core subscriber closure for `weir_host_spawn_source`.
Connects, subscribes to `(subject, queue_group)`, reads the next delivery via `nats_next_msg`,
normalizes it into `SignalEnvelope` (`SRC_NATS`), and submits it to `ingest(ev)`. Returns `1` on
delivery or `STEP_TRANSIENT` (`-1`) on broker disconnect.
- Unchecked: `constructs live NATS TCP/TLS SourcePollFn closure; covered by E2E multi-source tests`

### `nats_sink_write(cfg: ext/nats/client::NatsConfig, subject: bytes) -> ext/weir/envelope::SinkWriteFn`
Creates a NATS publisher closure for `WeirHost` sink dispatch that publishes
`RouteResult.out_payload` (forwarding `out_headers_kv` via `HPUB` when non-empty) to `subject`.
Returns `0` on publish or `-1` on transport error.
- Unchecked: `constructs live NATS TCP/TLS SinkWriteFn closure; covered by E2E multi-source tests`
