# integration/containers/mongo/main

Real-image Testcontainers integration suite exercising `ext/mongo/client` (`hello` Zstd
`OP_COMPRESSED` negotiation, RFC 7677 `SCRAM-SHA-256` auth with server-signature verification,
`mongo_ping`, `mongo_insert_one`, CEL-to-BSON `mongo_find_cel` / `mongo_update_one_cel` /
`mongo_delete_one_cel`, and `$where` injection guard) against `docker.io/library/mongo:7`.

## Dependencies
- `std` (allow: `alloc, clock, fs, io, net, proc, rng`)
- `ext/testcontainers` (allow: `alloc, clock, fs, io, net, proc, rng`)
- `ext/mongo` (allow: `alloc, clock, fs, net, rng`)

## Behavior

### `main(args: string) -> int`
Starts an ephemeral `mongo:7` container via `ext/testcontainers`, runs live MongoDB + Zstd +
SCRAM-SHA-256 + CEL assertions against it, stops and removes the container, and returns `0` on
success.
- Unchecked: `live container integration test entrypoint`
