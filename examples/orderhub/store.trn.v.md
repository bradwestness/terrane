# orderhub/store

PostgreSQL order persistence, atomic `orderhub_orders` + `_terrane_outbox` transactional commits
(`ext/postgres/client` + `ext/jobs/pg_store`), and optional Redis L2 buyer credit-tier lookup
(`ext/redis/client`) for `examples/orderhub`.

## Permissions
- Only: `alloc, clock, fs, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `ext/postgres` (allow: `alloc, clock, fs, net, rng`)
- `ext/redis` (allow: `alloc, clock, fs, net, rng`)
- `ext/jobs` (allow: `alloc, clock, fs, net, rng`)
- `orderhub/core` (allow: `alloc`)

## Limits
- Wasm size: <= 384 KB
- Memory: <= 8 MB
- Fuel: <= 30,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Behavior

### `orderhub_pg_migrate(conn: ext/postgres/client::PgConn) -> int`
Ensures `orderhub_orders`, `_terrane_jobs`, and `_terrane_outbox` tables exist in PostgreSQL,
returning `>= 0` on success or `-1` on error.
- Unchecked: `executes PostgreSQL DDL over live TCP/TLS connection; verified in OrderHub E2E`

### `orderhub_persist_order_and_outbox(cfg: ext/postgres/client::PgConfig, f: orderhub/core::OrderFact, route: int, decision_mode: bytes, source: bytes, payload_json: bytes, outbox_topic: bytes, now_ms: int) -> int`
Atomically upserts the evaluated B2B order into `orderhub_orders` and appends a relay event into
`_terrane_outbox` inside a single PostgreSQL transaction (`pg_with_tx`), returning `0` on commit
or `-1` on database failure.
- Unchecked: `executes live PostgreSQL transaction via pg_with_tx`

### `orderhub_list_orders_json(cfg: ext/postgres/client::PgConfig, limit: int) -> bytes`
Queries up to `limit` (clamped `1..=100`) recent orders from `orderhub_orders` as an RFC 8259
JSON array, or returns `""` when PostgreSQL is unreachable.
- Unchecked: `queries live PostgreSQL orderhub_orders table`

### `orderhub_redis_credit_tier(rcfg: ext/redis/client::RedisConfig, buyer_id: bytes) -> bytes`
Fetches `orderhub:buyer:<buyer_id>` from Redis L2 cache, returning the cached tier value or `""`
on miss or Redis outage (triggering L1 Fail-Safe fallback).
- Unchecked: `queries live Redis TCP/TLS connection`

### `orderhub_redis_seed_buyer(rcfg: ext/redis/client::RedisConfig, buyer_id: bytes, tier: bytes) -> bool`
Writes `orderhub:buyer:<buyer_id>` with a 300-second TTL into Redis for local Docker Compose demos.
- Unchecked: `writes live Redis key`
