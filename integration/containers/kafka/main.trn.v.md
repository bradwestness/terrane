# integration/containers/kafka/main

Real-image Testcontainers integration suite exercising `ext/kafka/client` (`ApiVersions`,
`Metadata`, `Produce` + `Fetch` across `CODEC_NONE`, `CODEC_GZIP`, and `CODEC_ZSTD` RecordBatch
v2 with CRC32C verification, and consumer-group `join`/`poll`/`commit`/`leave`) against
`docker.io/apache/kafka:3.9.0` (single-node KRaft).

## Dependencies
- `std` (allow: `alloc, clock, fs, io, net, proc, rng`)
- `ext/testcontainers` (allow: `alloc, clock, fs, io, net, proc, rng`)
- `ext/kafka` (allow: `alloc, clock, fs, net, rng`)

## Behavior

### `main(args: string) -> int`
Starts an ephemeral `apache/kafka:3.9.0` KRaft container via `ext/testcontainers`, runs live
Kafka Produce/Fetch (none/gzip/zstd) and consumer group assertions against it, stops and removes
the container, and returns `0` on success.
- Unchecked: `live container integration test entrypoint`
