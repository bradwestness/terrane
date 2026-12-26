# ext/cache/redis_l2

Concrete **Redis L2 + Redis Pub/Sub Cross-Pod Backplane** adapter (`Only: alloc, clock, fs, net, rng`)
built over `ext/redis/client` and `ext/cache/{l1,backplane,hybrid}`. Designed for horizontally scaled
multi-pod services (e.g. Kubernetes consumers reading Kafka topics or change feeds) that need local
L1 speed, shared Redis L2 durability, Fail-Safe stale fallback during Redis outages, and instant
cross-pod cache busting (`SET`, `REMOVE`, `EXPIRE`, `CLEAR_TAG`) over Redis Pub/Sub.

## Permissions
- Only: `alloc, clock, fs, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `ext/redis` (allow: `alloc, clock, fs, net, rng`)
- `ext/cache/l1` (allow: `alloc`)
- `ext/cache/backplane` (allow: `alloc`)
- `ext/cache/hybrid` (allow: `alloc`)

## Limits
- Wasm size: <= 256 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Max fn params: <= 8
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Use `redis_cache_config_new(key_prefix, bp_channel, l1_ttl_ms, l2_ttl_s, failsafe_ms)` with a `HybridCache` (`ext/cache/hybrid`) and two `RedisConn` connections (one command connection for `GET`/`SET`/`DEL`/`PUBLISH`, one dedicated Pub/Sub connection subscribed via `redis_hybrid_subscribe_backplane`) for full FusionCache-style cross-pod L1/L2 + backplane coherence.

## Behavior

### `redis_cache_config_new(key_prefix: bytes, bp_channel: bytes, l1_ttl_ms: int, l2_ttl_s: int, failsafe_ms: int) -> RedisCacheConfig`
Creates a normalized `RedisCacheConfig` (defaulting `bp_channel` to `"weir:cache:bp"`, clamping
`l1_ttl_ms` to `0..=86400000`, `l2_ttl_s` to `1..=604800`, and `failsafe_ms >= l1_ttl_ms`).
- Returns `1 <= result.l2_ttl_s <= 604800 and len(result.bp_channel) >= 1`

### `redis_hybrid_get(hc: ext/cache/hybrid::HybridCache, conn: ext/redis/client::RedisConn, cfg: RedisCacheConfig, key: bytes, tag: bytes, now_ms: int) -> RedisCacheGetResult`
Executes a FusionCache-style L1 -> L2 -> Fail-Safe lookup: returns immediately on fresh L1 hit
(zero network RTT), probes Redis L2 when L1 misses/stales and the L2 circuit breaker is closed,
populates L1 on L2 hit, and automatically falls back to Fail-Safe stale data (tripping the L2
breaker on consecutive errors) if Redis errors or is bypassed.
- Returns `(not result.found) implies (not result.from_l1 and not result.from_l2 and not result.is_failsafe)`
- Unchecked: `performs Redis TCP GET when L1 misses; verified by loopback mock-Redis multi-pod E2E test`

### `redis_hybrid_set(hc: ext/cache/hybrid::HybridCache, conn: ext/redis/client::RedisConn, cfg: RedisCacheConfig, key: bytes, val: bytes, tag: bytes, now_ms: int) -> bool`
Updates L1, writes `SET EX` to Redis L2 (degrading gracefully on L2 outage), and publishes a
`BP_OP_SET` backplane notification to `cfg.bp_channel` so peer pods refresh stale L1 copies.
- Returns `len(key) == 0 implies not result`
- Unchecked: `performs Redis SET EX + PUBLISH; verified by loopback mock-Redis multi-pod E2E test`

### `redis_hybrid_remove(hc: ext/cache/hybrid::HybridCache, conn: ext/redis/client::RedisConn, cfg: RedisCacheConfig, key: bytes, now_ms: int) -> bool`
Hard-removes `key` from L1 and Redis L2 (`DEL`) and broadcasts `BP_OP_REMOVE` on `cfg.bp_channel`
for immediate cross-pod hard cache busting.
- Returns `len(key) == 0 implies not result`
- Unchecked: `performs Redis DEL + PUBLISH; verified by loopback mock-Redis multi-pod E2E test`

### `redis_hybrid_expire(hc: ext/cache/hybrid::HybridCache, conn: ext/redis/client::RedisConn, cfg: RedisCacheConfig, key: bytes, now_ms: int) -> bool`
Soft-expires `key` in L1 (preserving Fail-Safe stale fallback) and broadcasts `BP_OP_EXPIRE` on
`cfg.bp_channel` for cross-pod soft cache busting.
- Returns `len(key) == 0 implies not result`
- Unchecked: `performs Redis PUBLISH; verified by loopback mock-Redis multi-pod E2E test`

### `redis_hybrid_clear_tag(hc: ext/cache/hybrid::HybridCache, conn: ext/redis/client::RedisConn, cfg: RedisCacheConfig, tag: bytes, now_ms: int) -> bool`
Soft-invalidates every L1 entry carrying `tag` and broadcasts `BP_OP_CLEAR_TAG` on `cfg.bp_channel`
so every peer pod busts all keys matching `tag` in one round-trip.
- Returns `len(tag) == 0 implies not result`
- Unchecked: `performs Redis PUBLISH; verified by loopback mock-Redis multi-pod E2E test`

### `redis_hybrid_subscribe_backplane(sub_conn: ext/redis/client::RedisConn, cfg: RedisCacheConfig) -> bool`
Subscribes `sub_conn` to `cfg.bp_channel` via Redis `SUBSCRIBE`.
- Returns `len(cfg.bp_channel) == 0 implies not result`
- Unchecked: `performs Redis SUBSCRIBE; verified by loopback mock-Redis multi-pod E2E test`

### `redis_hybrid_poll_backplane(hc: ext/cache/hybrid::HybridCache, sub_conn: ext/redis/client::RedisConn, now_ms: int) -> bool`
Reads the next Pub/Sub message from `sub_conn` and applies peer invalidations to `hc`'s L1 cache
with automatic self-origin loop suppression. Returns `true` iff a peer invalidation was applied.
- Unchecked: `reads Redis Pub/Sub push frame; verified by loopback mock-Redis multi-pod E2E test`
