# ext/kafka

Pure-Terrane, Z3-verified Apache Kafka wire protocol client over dual-stack TCP (`std/net/tcp`)
and pure-Terrane TLS 1.3 (`ext/tls`). Implements RecordBatch v2 (`magic = 2`) with Castagnoli
CRC32C integrity checks and `none`/`gzip`/`zstd` compression (`ext/kafka/batch`), binary wire
protocol framing for 15 Kafka APIs (`ext/kafka/wire`), SASL `PLAIN`, `SCRAM-SHA-256`,
`SCRAM-SHA-512`, and `OAUTHBEARER` authentication (`ext/kafka/sasl`), and a high-level broker
producer plus `poll()`-driven consumer group client supporting both classic
`JoinGroup`/`SyncGroup`/`Heartbeat` and KIP-848 `ConsumerGroupHeartbeat` (`ext/kafka/client`).

## Permissions
- Only: `alloc, clock, fs, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/time` (allow: `clock`)
- `std/compress` (allow: `alloc`)
- `std/crypto` (allow: `alloc, rng`)
- `std/net` (allow: `alloc, fs, net`)
- `ext/tls` (allow: `alloc, clock, fs, net, rng`)

## Limits
- Wasm size: <= 256 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Overflow: checked
- Max fn branches: <= 35
- Max file lines: <= 500
