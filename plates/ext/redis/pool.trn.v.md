# ext/redis/pool

Bounded Redis connection pool (`RedisPool`, up to 4 reusable TCP/TLS connections with automatic
lazy reconnect on broken sockets), closure-driven `redis_pool_with_conn`, and distributed
fixed-window rate limiting (`redis_rate_limit_allow`).

## Permissions
- Only: `alloc, clock, fs, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/net` (allow: `alloc, fs, net`)
- `ext/tls` (allow: `alloc, clock, fs, net, rng`)

## Limits
- Wasm size: <= 256 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Guidance
- Allocate `redis_pool_new(cfg, max_conns)` once outside `(arena_scope ...)`; use `redis_rate_limit_allow` for distributed fixed-window rate limiting.

## Behavior

### `redis_pool_new(cfg: ext/redis/client::RedisConfig, max_conns: int) -> RedisPool`

Creates a lazy Redis connection pool bounded to `clamp(max_conns, 1, 4)` reusable connections.

### `redis_pool_with_conn(pool: RedisPool, body: RedisOpFn) -> int`

Selects the next pool slot in round-robin order (reconnecting transparently if closed), invokes
closure `body(conn)`, and returns `body`'s result code (or `-1` if connection fails).

### `redis_rate_limit_allow(pool: RedisPool, key: bytes, max_requests: int, window_secs: int) -> bool`

Distributed fixed-window rate limiter using `INCR` + `EXPIRE` on first hit: returns `true` iff
the counter for `key` is `<= max_requests` within `window_secs`.

### `redis_pool_close(pool: RedisPool) -> unit`

Closes all open pooled connections cleanly.
