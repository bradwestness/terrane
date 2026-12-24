# integration/containers/mssql/main

Real-image Testcontainers integration suite exercising `ext/mssql/client` (MS-TDS `PRELOGIN`/
`LOGIN7` SQL Auth, `SQL_BATCH` DDL/DML, `ext/cel/sql` `DIALECT_MSSQL` -> `sp_executesql` RPC via
`mssql_query_params`, and closure-driven `mssql_with_tx` commit + rollback with `ENVCHANGE`
transaction descriptors) against `mcr.microsoft.com/mssql/server:2022-latest`.

## Dependencies
- `std` (allow: `alloc, clock, fs, io, net, proc, rng`)
- `ext/testcontainers` (allow: `alloc, clock, fs, io, net, proc, rng`)
- `ext/mssql` (allow: `alloc, clock, fs, net, rng`)
- `ext/cel` (allow: `alloc`)

## Behavior

### `main(args: string) -> int`
Starts an ephemeral SQL Server 2022 container via `ext/testcontainers`, runs live MS-TDS + CEL
assertions against it, stops and removes the container, and returns `0` on success.
- Unchecked: `live container integration test entrypoint`
