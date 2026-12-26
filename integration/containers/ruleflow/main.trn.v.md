# integration/containers/ruleflow/main

Real-image Testcontainers end-to-end integration suite for `examples/ruleflow` against
`docker.io/apache/kafka:3.9.0` (single-node KRaft). Produces 6 payment events with `CODEC_ZSTD`
to `payments.inbound`, consumes them through `ext/kafka/cluster` consumer groups, evaluates each
event through `examples/ruleflow/engine` (`Only: alloc` Z3-verified rules + `ext/cel`), routes
every transformed JSON event to its proved Kafka destination topic (`payments.approved`,
`payments.settlement`, `payments.review`, `payments.quarantine`, `payments.dlq`), and fetches back
each destination topic to assert payload integrity and conservation of money.

## Permissions
- Only: `alloc, clock, fs, io, net, proc, rng`

## Dependencies
- `std` (allow: `alloc, clock, fs, io, net, proc, rng`)
- `ext/testcontainers` (allow: `alloc, clock, fs, io, net, proc, rng`)
- `ext/kafka` (allow: `alloc, clock, fs, net, rng`)
- `ext/cel` (allow: `alloc`)
- `ext/rules` (allow: `alloc`)
- `examples/ruleflow/rules` (allow: `alloc`)
- `examples/ruleflow` (allow: `alloc`)

## Limits
- Wasm size: <= 512 KB
- Memory: <= 8 MB
- Fuel: <= 60,000,000
- Max fn branches: <= 35
- Overflow: checked

## Behavior

### `main(args: bytes) -> int`
Starts an ephemeral `apache/kafka:3.9.0` KRaft container via `ext/testcontainers`, exercises the
full RuleFlow Kafka consume -> evaluate -> transform -> route pipeline end-to-end, verifies all 5
destination topics, stops and removes the container, and returns `0` on success.
- Unchecked: `live container integration test entrypoint`
