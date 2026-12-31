# ext/resilience

First-party, Z3-verified resilience primitives built strictly on `std/`:
- `ext/resilience/backoff` — full-jitter exponential backoff (`std/rand/prng` + `std/time/clock`),
  RFC 9110 `Retry-After` delta-seconds parsing, and retryable HTTP status classification
- `ext/resilience/breaker` — Z3-proved 3-state Circuit Breaker (`CLOSED` / `OPEN` / `HALF_OPEN`
  with single-probe admission) and millitoken-precision Token-Bucket Rate Limiter
- `ext/resilience/bulkhead` (`Only: alloc`) — Z3-proved bounded concurrency-permit `Bulkhead`
  and weighted `SlidingWindowLimiter` for per-key / per-IP admission control

## Permissions
- Only: `alloc, clock, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/rand` (allow: `rng`)
- `std/time` (allow: `clock`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 1,200
- Overflow: checked
