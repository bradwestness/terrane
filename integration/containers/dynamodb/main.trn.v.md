# integration/containers/dynamodb/main

Real-image Testcontainers integration suite exercising `ext/dynamodb/client` (`ddb_create_table`,
`ddb_put_item`, `ddb_get_item`, `ddb_query`, `ddb_scan_cel` CEL item filtering, and
`ddb_delete_item`) with AWS SigV4 signing against `docker.io/amazon/dynamodb-local:latest`.

## Dependencies
- `std` (allow: `alloc, clock, fs, http, io, net, proc, rng`)
- `ext/testcontainers` (allow: `alloc, clock, fs, io, net, proc, rng`)
- `ext/dynamodb` (allow: `alloc, clock, fs, http, net, rng`)

## Behavior

### `main(args: string) -> int`
Starts an ephemeral DynamoDB Local container via `ext/testcontainers`, exercises live SigV4
table, item CRUD, Query, and CEL-filtered Scan operations, stops and removes the container, and
returns `0` on success.
- Unchecked: `live container integration test entrypoint`
