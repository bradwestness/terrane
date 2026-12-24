# integration/containers/mysql/main

Real-image Testcontainers integration suite exercising `ext/mysql/client` (STARTTLS TLS 1.3 +
`caching_sha2_password` auth, `COM_PING`, DDL/DML, `ext/cel/sql` `DIALECT_MYSQL` -> binary
`COM_STMT_PREPARE`/`COM_STMT_EXECUTE` via `mysql_query_params`, and closure-driven
`mysql_with_tx` commit + rollback) against `docker.io/library/mysql:8.4`.

## Dependencies
- `std` (allow: `alloc, clock, fs, io, net, proc, rng`)
- `ext/testcontainers` (allow: `alloc, clock, fs, io, net, proc, rng`)
- `ext/tls` (allow: `alloc, clock, fs, net, rng`)
- `ext/mysql` (allow: `alloc, clock, fs, net, rng`)
- `ext/cel` (allow: `alloc`)

## Behavior

### `main(args: string) -> int`
Starts an ephemeral `mysql:8.4` container via `ext/testcontainers`, runs live MySQL + TLS 1.3 +
CEL assertions against it, stops and removes the container, and returns `0` on success.
- Unchecked: `live container integration test entrypoint`
