# ext/cache/tests/cache_suite

Unit and multi-pod coherence tests for `ext/cache/{l1,backplane,hybrid}`: bounded L1 LRU
eviction, logical vs Fail-Safe TTLs, tag-based bulk invalidation, single-flight stampede leases,
deterministic jitter, `FCBP1` backplane encoding + Z3-proved self-origin loop suppression,
3-pod cross-pod cache busting (`SET`/`REMOVE`/`EXPIRE`/`CLEAR_TAG`), and L2 Fail-Safe circuit
breaker trip/recovery.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/json` (allow: `alloc`)
- `ext/cache` (allow: `alloc`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Overflow: checked

## Tests

### `test_l1_lru_ttl_failsafe_tags_leases_and_jitter() -> bool`
Verifies bounded L1 LRU eviction, fresh vs Fail-Safe stale vs hard-expired lookups, soft expiry,
tag invalidation, single-flight stampede leases, deterministic jitter, and JSON stats.

### `test_multipod_backplane_cache_bust_and_loop_suppression() -> bool`
Simulates 3 horizontally scaled consumer pods (`pod-a`, `pod-b`, `pod-c`) sharing a backplane:
verifies self-origin echo suppression on `pod-a`, cross-pod soft-expire (`BP_OP_EXPIRE` /
`BP_OP_SET`) preserving Fail-Safe on `pod-b`/`pod-c`, cross-pod tag bust (`BP_OP_CLEAR_TAG`),
and cross-pod hard removal (`BP_OP_REMOVE`).

### `test_hybrid_l2_circuit_breaker_and_failsafe_fallback() -> bool`
Verifies L2 circuit breaker tripping open after `l2_fail_threshold` errors, automatic bypass into
`PLAN_FACTORY_WITH_FAILSAFE` serving stale data during L2 outages, cooldown recovery, and
`hybrid_stats_json`.

### `test_stampede_coalescing_negative_cache_and_retry_storm_budget() -> bool`
Verifies cold-miss single-flight coalescing (`PLAN_COALESCED_WAIT`), stale-while-revalidate on
active lease, negative-miss penetration protection (`PLAN_RETURN_NEGATIVE`), sliding-window
retry-storm budget shedding (`RETRY_DENY_BUDGET`), open-breaker retry denial (`RETRY_DENY_BREAKER`),
and overflow-safe exponential full-jitter backoff.
