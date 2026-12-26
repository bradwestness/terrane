# examples/ruleflow/main

CLI and Apache Kafka streaming runner for the **RuleFlow** verified event rules engine.
Wires the pure `Only: alloc` decision core (`examples/ruleflow/engine`) to offline `demo` and
`eval` workflows as well as live Kafka `seed` and `run` commands powered by `ext/kafka/cluster`
(multi-broker leader/coordinator routing + `CODEC_ZSTD`).

## Permissions
- Only: `alloc, async, clock, fs, io, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/cli` (allow: `alloc`)
- `std/io` (allow: `alloc, io`)
- `std/time` (allow: `clock`)
- `std/net` (allow: `alloc, net`)
- `ext/cli` (allow: `alloc, io`)
- `ext/rules` (allow: `alloc`)
- `ext/otel` (allow: `alloc, async, clock, io, rng`)
- `ext/cache` (allow: `alloc, async, clock, io, rng`)
- `ext/weir` (allow: `alloc, async, clock, io, rng`)
- `examples/ruleflow/rules` (allow: `alloc`)
- `ext/kafka` (allow: `alloc, clock, fs, net, rng`)

## Limits
- Wasm size: <= 384 KB
- Memory: <= 8 MB
- Fuel: <= 40,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Behavior

### `parse_broker_host(broker: bytes) -> bytes`
Extracts the hostname portion of a `host:port` broker address (defaulting to `"127.0.0.1"` if empty).
- Returns `len(result) >= 1`

| broker | returns |
| --- | --- |
| "127.0.0.1:9092" | "127.0.0.1" |
| "kafka.internal:19092" | "kafka.internal" |
| "localhost" | "localhost" |
| "" | "127.0.0.1" |

### `parse_broker_port(broker: bytes) -> int`
Extracts the TCP port from a `host:port` broker address (defaulting to `9092` when omitted or
outside `1..=65535`).
- Returns `1 <= result <= 65535`

| broker | returns |
| --- | --- |
| "127.0.0.1:9092" | 9092 |
| "kafka.internal:19092" | 19092 |
| "localhost" | 9092 |
| "127.0.0.1:99999" | 9092 |

### `main(args: bytes) -> int`
Runs the `ruleflow` CLI (`demo`, `eval`, `simulate`, `monitor`, `seed`, `run`, `--help`, `--version`).
- Returns `result >= 0`
- Unchecked: `CLI entrypoint performing console I/O, optional Pave Weir control-plane HTTP server, and optional Kafka network streaming; verified by unit suite, mock-broker E2E, and real-Kafka Testcontainers integration test`
