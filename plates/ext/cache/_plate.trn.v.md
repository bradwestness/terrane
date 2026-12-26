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
  circuit breaker, single-flight stampede coalescing (`PLAN_COALESCED_WAIT`), negative-miss
  penetration protection, sliding-window retry-storm budget + exponential full-jitter backoff,
  write-through backplane message emission (with optional per-key storm coalescing), and unified
  JSON stats.
- **`ext/cache/otel` (`Only: alloc, async, clock, io, rng`):** OpenTelemetry instrumentation over
  `ext/otel/{span,metrics,otlp}` emitting semantic cache/backplane spans, lock-free Prometheus
  counters/gauges/latency histograms, and OTLP/HTTP JSON trace & metric exports.
- **`ext/cache/redis_l2` (`Only: alloc, clock, fs, net, rng`):** Ready-to-use Redis L2 + Redis
  Pub/Sub backplane adapter built over `ext/redis/client`.

## Permissions
- Only: `alloc, async, clock, fs, io, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `ext/redis` (allow: `alloc, clock, fs, net, rng`)
- `ext/otel` (allow: `alloc, async, clock, io, rng`)

## Limits
- Wasm size: <= 256 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked
