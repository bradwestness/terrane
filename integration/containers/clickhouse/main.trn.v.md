# integration/containers/clickhouse/main

Real-image Testcontainers integration suite exercising `ext/clickhouse/client` (`ch_ping`,
DDL, Zstd-compressed `JSONEachRow` and `RowBinary` bulk inserts, typed `{pN:Type}` `RowBinary`
parameterized queries, and CEL `ch_query_cel` with `DIALECT_CLICKHOUSE`) against
`docker.io/clickhouse/clickhouse-server:24-alpine`.

## Dependencies
- `std` (allow: `alloc, clock, fs, io, net, proc, rng`)
- `ext/testcontainers` (allow: `alloc, clock, fs, io, net, proc, rng`)
- `ext/sql` (allow: `alloc`)
- `ext/clickhouse` (allow: `alloc, clock, fs, net, rng`)

## Behavior

### `main(args: string) -> int`
Starts an ephemeral ClickHouse 24 container via `ext/testcontainers`, runs live HTTP + Zstd +
RowBinary + JSONEachRow + CEL assertions against it, stops and removes the container, and returns
`0` on success.
- Unchecked: `live container integration test entrypoint`
