# integration/containers/cassandra/main

Real-image Testcontainers integration suite exercising `ext/cassandra/client` (CQL Native v4
`STARTUP`/`READY`, `CREATE KEYSPACE`/`USE`, `CREATE TABLE`, `BATCH` inserts, `PREPARE`/`EXECUTE`
TLV binding, and CEL `cassandra_query_cel` with `DIALECT_CASSANDRA`) against
`docker.io/library/cassandra:4.1`.

## Dependencies
- `std` (allow: `alloc, clock, fs, io, net, proc, rng`)
- `ext/testcontainers` (allow: `alloc, clock, fs, io, net, proc, rng`)
- `ext/cassandra` (allow: `alloc, clock, fs, net, rng`)

## Behavior

### `main(args: string) -> int`
Starts an ephemeral Cassandra 4.1 container via `ext/testcontainers`, runs live CQL Native v4 +
BATCH + PREPARE/EXECUTE + CEL assertions against it, stops and removes the container, and returns
`0` on success.
- Unchecked: `live container integration test entrypoint`
