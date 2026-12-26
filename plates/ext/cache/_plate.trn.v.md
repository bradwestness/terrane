# ext/cache

FusionCache-style Z3-verified **Hybrid L1/L2 Cache + Distributed Backplane** (`plates/ext/cache`)
for Terrane services, Pave web apps, and **Weir** event-flow topologies.

Provides:
- **`ext/cache/l1` (`Only: alloc`):** Bounded deterministic in-memory L1 LRU + TTL + Fail-Safe
  cache with tag-based bulk invalidation, single-flight stampede leases, deterministic jitter, and
  JSON telemetry.
- **`ext/cache/backplane` (`Only: alloc`):** Transport-agnostic `FCBP1` backplane codec and
  Z3-proved self-origin loop-suppression state machine (`SET`, `REMOVE`, `EXPIRE` preserving
  Fail-Safe stale fallback, and `CLEAR_TAG`).
- **`ext/cache/hybrid` (`Only: alloc`):** Pure FusionCache L1/L2 orchestrator with L2 fail-safe
  circuit breaker, soft/hard factory timeout planning, write-through backplane message emission,
  and unified JSON stats.
- **`ext/cache/redis_l2` (`Only: alloc, clock, fs, net, rng`):** Ready-to-use Redis L2 + Redis
  Pub/Sub backplane adapter built over `ext/redis/client`.

## Permissions
- Only: `alloc, clock, fs, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `ext/redis` (allow: `alloc, clock, fs, net, rng`)

## Limits
- Wasm size: <= 256 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked
