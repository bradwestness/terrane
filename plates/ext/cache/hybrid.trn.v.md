# ext/cache/hybrid

Pure, Z3-verified **FusionCache-Style L1/L2 + Backplane Orchestrator** (`Only: alloc`). Composes
`ext/cache/l1` and `ext/cache/backplane` with an L2 Fail-Safe Circuit Breaker, soft/hard factory
timeout planning (`hybrid_plan_get`), write-through backplane message generation, and unified
RFC 8259 JSON telemetry — decoupled from network I/O so it works identically over Redis L2, NATS,
Kafka, SQLite, or deterministic offline simulations.

## Constants
- `PLAN_RETURN_L1_FRESH = 0`
- `PLAN_PROBE_L2 = 1`
- `PLAN_FACTORY_WITH_FAILSAFE = 2`
- `PLAN_FACTORY_COLD = 3`
- `PLAN_COALESCED_WAIT = 4`
- `PLAN_RETURN_NEGATIVE = 5`
- `RETRY_ALLOW = 0`
- `RETRY_DENY_ATTEMPTS = 1`
- `RETRY_DENY_BREAKER = 2`
- `RETRY_DENY_BUDGET = 3`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `ext/cache/l1` (allow: `alloc`)
- `ext/cache/backplane` (allow: `alloc`)

## Limits
- Wasm size: <= 48 KB
- Memory: <= 2 MB
- Fuel: <= 10,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Create a `HybridCache` via `hybrid_new(instance_id, max_entries, l2_fail_threshold, l2_cooldown_ms)`. Use `hybrid_plan_get` to decide between returning fresh L1, probing L2 (automatically bypassed when the L2 circuit breaker is open), or running the factory with Fail-Safe stale fallback.

## Invariants
- `HybridCache`: `1 <= l2_fail_threshold and l2_fail_threshold <= 1000 and 1 <= l2_cooldown_ms and l2_cooldown_ms <= 3600000 and l2_consec_failures >= 0 and l2_open_until_ms >= 0 and len(hstats) >= 9 and len(budget) >= 8`
- `HybridPlan`: `0 <= action and action <= 5`
- `RetryDecision`: `0 <= reason and reason <= 3 and delay_ms >= 0`

## Behavior

### `hybrid_new(instance_id: bytes, max_entries: int, l2_fail_threshold: int, l2_cooldown_ms: int) -> HybridCache`
Constructs a `HybridCache` with bounded L1 capacity (`1..=256`) and an L2 circuit breaker
(clamping `l2_fail_threshold` to `1..=1000` and `l2_cooldown_ms` to `1..=3600000`).
- Returns `result.l2_consec_failures == 0 and result.l2_open_until_ms == 0`

### `hybrid_l2_is_open(hc: HybridCache, now_ms: int) -> bool`
Returns `true` iff the L2 Fail-Safe circuit breaker is currently open at `now_ms`.
- Returns `result == (now_ms < hc.l2_open_until_ms)`

### `hybrid_plan_get(hc: HybridCache, key: bytes, now_ms: int) -> HybridPlan`
Checks L1, negative tombstones, active single-flight stampede leases, and the L2 circuit breaker
to plan the next read step: `PLAN_RETURN_L1_FRESH` (`0`), `PLAN_PROBE_L2` (`1`),
`PLAN_FACTORY_WITH_FAILSAFE` (`2`, stale-while-revalidate on L2 outage OR active stampede lease),
`PLAN_FACTORY_COLD` (`3`), `PLAN_COALESCED_WAIT` (`4`, concurrent cold-miss stampede coalesced),
or `PLAN_RETURN_NEGATIVE` (`5`, cached negative miss preventing DB penetration).
- Returns `0 <= result.action <= 5`
- Unchecked: `inspects L1Cache, single-flight leases, and L2 breaker state; covered by ext/cache unit tests`

### `hybrid_begin_load(hc: HybridCache, key: bytes, lease_ms: int, now_ms: int) -> bool`
Acquires a single-flight stampede lease for `key` (`lease_ms >= 1`) so only one concurrent caller
queries L2 or the upstream database while peer callers coalesce.
- Returns `(len(key) == 0 or lease_ms < 1) implies not result`
- Unchecked: `delegates to ext/cache/l1::l1_try_acquire_lease; covered by ext/cache unit tests`

### `hybrid_end_load(hc: HybridCache, key: bytes) -> unit`
Releases any active single-flight stampede lease held on `key`.
- Unchecked: `delegates to ext/cache/l1::l1_release_lease; covered by ext/cache unit tests`

### `hybrid_on_negative_miss(hc: HybridCache, key: bytes, tag: bytes, neg_ttl_ms: int, now_ms: int) -> bool`
Caches a short-lived negative-miss tombstone in L1 to stop missing-key cache penetration stampedes.
- Returns `(len(key) == 0 or neg_ttl_ms < 1) implies not result`
- Unchecked: `delegates to ext/cache/l1::l1_put_negative; covered by ext/cache unit tests`

### `hybrid_configure_retry_budget(hc: HybridCache, window_ms: int, max_ratio_bps: int, min_retries: int) -> unit`
Configures the sliding-window retry-storm budget (`window_ms` in `100..=300000`, `max_ratio_bps`
in `0..=10000` e.g. `2000` = 20% max retry ratio, `min_retries` in `0..=1000`).
- Unchecked: `updates sliding-window retry budget configuration; covered by ext/cache unit tests`

### `hybrid_allow_retry(hc: HybridCache, attempt: int, max_attempts: int, base_ms: int, max_ms: int, seed: int, now_ms: int) -> RetryDecision`
Evaluates retry-storm defenses before retrying a failed L2 or factory call: denies if
`attempt >= min(max_attempts, 8)` (`RETRY_DENY_ATTEMPTS`), denies immediately if the L2 circuit
breaker is open (`RETRY_DENY_BREAKER`), denies if the sliding-window retry budget is exhausted
(`RETRY_DENY_BUDGET`, incrementing `retry_storm_shed`), and otherwise allows with Z3-proved
overflow-safe exponential full-jitter backoff (`0 <= result.delay_ms <= max_ms`).
- Given `1 <= base_ms <= 300000 and base_ms <= max_ms <= 300000 and seed >= 0`
- Returns `0 <= result.reason <= 3 and 0 <= result.delay_ms <= max_ms and (result.allowed implies result.reason == 0) and (not result.allowed implies (result.reason != 0 and result.delay_ms == 0))`
- Unchecked: `evaluates sliding-window retry budget and full-jitter exponential backoff; covered by ext/cache unit tests`

### `hybrid_hstat(hc: HybridCache, idx: int) -> int`
Returns hybrid telemetry counter `idx` (`0=l2_hits, 1=l2_misses, 2=l2_errors, 3=l2_breaker_skips, 4=bp_emitted, 5=bp_applied, 6=stampede_coalesced, 7=retry_storm_shed, 8=bp_storm_coalesced`), or `0` if out of range.
- Returns `(idx < 0 or idx >= 9) implies result == 0`
- Unchecked: `reads hstats[idx]; covered by ext/cache unit tests`

### `hybrid_on_l2_hit(hc: HybridCache, key: bytes, value: bytes, tag: bytes, ttl_ms: int, failsafe_ms: int, now_ms: int) -> bool`
Records a successful L2 hit (resetting consecutive L2 failures) and populates L1.
- Returns `hc.l2_consec_failures == 0`
- Unchecked: `populates L1Cache and updates L2 hit stats; covered by ext/cache unit tests`

### `hybrid_on_l2_miss(hc: HybridCache) -> unit`
Records a healthy L2 miss (resetting consecutive L2 failures).
- Returns `hc.l2_consec_failures == 0`
- Unchecked: `updates L2 miss stats; covered by ext/cache unit tests`

### `hybrid_on_l2_error(hc: HybridCache, now_ms: int) -> bool`
Records an L2 transport error; opens the L2 circuit breaker for `hc.l2_cooldown_ms` once
`l2_consec_failures >= hc.l2_fail_threshold`. Returns `true` iff the breaker is now open.
- Returns `hc.l2_consec_failures >= 1`
- Unchecked: `advances L2 circuit breaker state; covered by ext/cache unit tests`

### `hybrid_use_failsafe(hc: HybridCache, plan: HybridPlan) -> bool`
Activates Fail-Safe stale fallback if `plan.has_stale` is true (recording a Fail-Safe activation).
- Returns `result == plan.has_stale`

### `hybrid_on_set(hc: HybridCache, key: bytes, value: bytes, tag: bytes, ttl_ms: int, failsafe_ms: int, now_ms: int) -> bytes`
Writes `(key, value)` into L1 and returns an encoded `BP_OP_SET` backplane message for peer
broadcast (or `""` if `key` is empty).
- Returns `len(key) == 0 implies len(result) == 0`
- Unchecked: `mutates L1Cache and emits BP_OP_SET message; covered by ext/cache unit tests`

### `hybrid_on_remove(hc: HybridCache, key: bytes, now_ms: int) -> bytes`
Hard-removes `key` from L1 and returns an encoded `BP_OP_REMOVE` backplane message.
- Returns `len(key) == 0 implies len(result) == 0`
- Unchecked: `removes from L1Cache and emits BP_OP_REMOVE message; covered by ext/cache unit tests`

### `hybrid_on_expire(hc: HybridCache, key: bytes, now_ms: int) -> bytes`
Soft-expires `key` in L1 (preserving Fail-Safe fallback) and returns an encoded `BP_OP_EXPIRE`
backplane message.
- Returns `len(key) == 0 implies len(result) == 0`
- Unchecked: `soft-expires in L1Cache and emits BP_OP_EXPIRE message; covered by ext/cache unit tests`

### `hybrid_on_clear_tag(hc: HybridCache, tag: bytes, now_ms: int) -> bytes`
Soft-invalidates all entries carrying `tag` in L1 (preserving Fail-Safe fallback) and returns an
encoded `BP_OP_CLEAR_TAG` backplane message.
- Returns `len(tag) == 0 implies len(result) == 0`
- Unchecked: `invalidates tag in L1Cache and emits BP_OP_CLEAR_TAG message; covered by ext/cache unit tests`

### `hybrid_on_backplane_msg(hc: HybridCache, raw_msg: bytes, now_ms: int) -> bool`
Applies an incoming backplane message to L1 (suppressing self-origin echoes). Returns `true` iff
applied.
- Returns `len(raw_msg) < 2 implies not result`
- Unchecked: `delegates to ext/cache/backplane::bp_apply_to_l1; covered by ext/cache unit tests`

### `hybrid_stats_json(hc: HybridCache, now_ms: int) -> bytes`
Serializes unified L1, L2, Fail-Safe, circuit-breaker, and backplane telemetry as RFC 8259 JSON.
- Returns `len(result) >= 2`
- Unchecked: `JSON telemetry serializer; covered by ext/cache unit tests`
