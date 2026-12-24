# integration/containers/redis/main

Real-image Testcontainers integration suite exercising `ext/redis/client` (RESP3 `HELLO 3`,
`PING`, KV `SET`/`GET`/`INCRBY`, Hash `HSET`/`HGET`, List `LPUSH`/`RPOP`, single-write
`RedisPipeline`, and live `SUBSCRIBE`/`PUBLISH`/`redis_next_message` Pub/Sub) against
`docker.io/library/redis:7-alpine`.

## Dependencies
- `std` (allow: `alloc, clock, fs, io, net, proc, rng`)
- `ext/testcontainers` (allow: `alloc, clock, fs, io, net, proc, rng`)
- `ext/redis` (allow: `alloc, clock, fs, net, rng`)

## Behavior

### `main(args: string) -> int`
Starts an ephemeral `redis:7-alpine` container via `ext/testcontainers`, runs live RESP3
assertions against it, stops and removes the container, and returns `0` on success.
- Unchecked: `live container integration test entrypoint`
