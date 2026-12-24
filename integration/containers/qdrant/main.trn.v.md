# integration/containers/qdrant/main

Real-image Testcontainers integration suite exercising `ext/qdrant/client` (`qdrant_healthz`,
`qdrant_create_collection`, `qdrant_upsert_point`, `qdrant_search_cel` CEL payload filter, and
`qdrant_delete_point`) against `docker.io/qdrant/qdrant:v1.13.4`.

## Dependencies
- `std` (allow: `alloc, clock, fs, http, io, net, proc, rng`)
- `ext/testcontainers` (allow: `alloc, clock, fs, io, net, proc, rng`)
- `ext/qdrant` (allow: `alloc, clock, fs, http, net, rng`)

## Behavior

### `main(args: string) -> int`
Starts an ephemeral Qdrant container via `ext/testcontainers`, creates a 4-dim Cosine collection,
upserts vectors with payloads, verifies CEL-filtered nearest-neighbor search and point deletion,
stops and removes the container, and returns `0` on success.
- Unchecked: `live container integration test entrypoint`
