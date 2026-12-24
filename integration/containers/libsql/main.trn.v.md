# integration/containers/libsql/main

Real-image Testcontainers integration suite exercising `ext/libsql/client` (`libsql_health`,
`libsql_exec`, `libsql_query_params` with `ext/sql/driver` TLV bindings, and `libsql_query_cel`
via `ext/cel/sql`) against `ghcr.io/tursodatabase/libsql-server:latest`.

## Dependencies
- `std` (allow: `alloc, clock, fs, http, io, net, proc, rng`)
- `ext/testcontainers` (allow: `alloc, clock, fs, io, net, proc, rng`)
- `ext/sql` (allow: `alloc`)
- `ext/libsql` (allow: `alloc, clock, fs, http, net, rng`)

## Behavior

### `main(args: string) -> int`
Starts an ephemeral Turso/libSQL `sqld` container via `ext/testcontainers`, creates a table,
inserts parameterized rows over Hrana `/v2/pipeline`, runs a schema-checked CEL query, stops and
removes the container, and returns `0` on success.
- Unchecked: `live container integration test entrypoint`
