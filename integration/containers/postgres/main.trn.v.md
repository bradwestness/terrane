# integration/containers/postgres/main

Real-image Testcontainers integration suite exercising `ext/postgres/client` (RFC 7677
`SCRAM-SHA-256` auth, DDL/DML, `ext/cel/sql` `DIALECT_POSTGRES` -> `pg_query_tlv`, and
closure-driven `pg_with_tx` commit + rollback) against `docker.io/library/postgres:17-alpine`.

## Dependencies
- `std` (allow: `alloc, clock, fs, io, net, proc, rng`)
- `ext/testcontainers` (allow: `alloc, clock, fs, io, net, proc, rng`)
- `ext/postgres` (allow: `alloc, clock, fs, net, rng`)
- `ext/cel` (allow: `alloc`)

## Behavior

### `main(args: string) -> int`
Starts an ephemeral `postgres:17-alpine` container via `ext/testcontainers`, runs live
PostgreSQL + CEL assertions against it, stops and removes the container, and returns `0` on
success.
- Unchecked: `live container integration test entrypoint`
