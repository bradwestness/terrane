# ext/weir/cache

FusionCache-style **L1/L2 + Cross-Pod Backplane Valve Cache** (`Only: alloc`) for Weir
topologies, built directly on `ext/cache/{l1,backplane,hybrid}`. Designed for horizontally scaled
multi-pod consumers (Kafka, NATS, AMQP, Cosmos/Postgres change feeds) that cache hot reference or
account lookups in pod-local L1 while broadcasting instant cross-pod key/tag cache busts whenever
any pod handles a mutating event.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `ext/cache` (allow: `alloc`)

## Limits
- Wasm size: <= 48 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Max fn params: <= 8
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Attach a `WeirValveCache` (`weir_cache_new`) to Weir `NODE_VALVE` nodes to avoid redundant DB lookups per event. When a pod consumes a mutating change-feed message, call `weir_cache_bust_key` or `weir_cache_bust_tag` and publish the returned backplane frame over Redis Pub/Sub (`ext/cache/redis_l2`), NATS, or Kafka; feed peer frames into `weir_cache_receive_backplane`.

## Invariants
- `WeirValveCache`: `valve_node >= 0 and l1_ttl_ms >= 0 and l1_ttl_ms <= 86400000 and failsafe_ms >= l1_ttl_ms and failsafe_ms <= 604800000`

## Behavior

### `weir_cache_new(pod_id: bytes, valve_node: int, max_entries: int, l1_ttl_ms: int, failsafe_ms: int, l2_fail_threshold: int, l2_cooldown_ms: int) -> WeirValveCache`
Creates a pod-scoped `WeirValveCache` bound to `valve_node` with bounded L1 capacity, logical and
Fail-Safe TTLs, and an L2 Fail-Safe circuit breaker.
- Returns `result.valve_node >= 0 and result.failsafe_ms >= result.l1_ttl_ms`

### `weir_cache_lookup(vc: WeirValveCache, key: bytes, now_ms: int) -> ext/cache/hybrid::HybridPlan`
Checks pod-local L1 and the L2 circuit breaker for `key`, returning a `HybridPlan`
(`PLAN_RETURN_L1_FRESH`, `PLAN_PROBE_L2`, `PLAN_FACTORY_WITH_FAILSAFE`, or `PLAN_FACTORY_COLD`).
- Returns `0 <= result.action <= 3`
- Unchecked: `delegates to ext/cache/hybrid::hybrid_plan_get; covered by ext/weir unit tests`

### `weir_cache_populate(vc: WeirValveCache, key: bytes, value: bytes, tag: bytes, now_ms: int) -> bool`
Populates pod-local L1 after an L2 or DB lookup (resetting L2 consecutive failures) using `vc`'s
configured `l1_ttl_ms` and `failsafe_ms`.
- Returns `len(key) == 0 implies not result`
- Unchecked: `delegates to ext/cache/hybrid::hybrid_on_l2_hit; covered by ext/weir unit tests`

### `weir_cache_write_through(vc: WeirValveCache, key: bytes, value: bytes, tag: bytes, now_ms: int) -> bytes`
Writes `(key, value)` to local L1 and returns an encoded `BP_OP_SET` backplane broadcast message
for peer pods (or `""` if `key` is empty).
- Returns `len(key) == 0 implies len(result) == 0`
- Unchecked: `delegates to ext/cache/hybrid::hybrid_on_set; covered by ext/weir unit tests`

### `weir_cache_bust_key(vc: WeirValveCache, key: bytes, hard_remove: bool, now_ms: int) -> bytes`
Busts `key` on this pod (`BP_OP_REMOVE` when `hard_remove` is true, or Fail-Safe-preserving
`BP_OP_EXPIRE` when false) and returns the encoded backplane broadcast frame for all peer pods.
- Returns `len(key) == 0 implies len(result) == 0`
- Unchecked: `delegates to hybrid_on_remove / hybrid_on_expire; covered by ext/weir unit tests`

### `weir_cache_bust_tag(vc: WeirValveCache, tag: bytes, now_ms: int) -> bytes`
Soft-busts every entry carrying `tag` (e.g. `"acct:acct-1"` or `"policy:fraud"`) on this pod while
preserving Fail-Safe fallback, returning the `BP_OP_CLEAR_TAG` broadcast frame for all peer pods.
- Returns `len(tag) == 0 implies len(result) == 0`
- Unchecked: `delegates to ext/cache/hybrid::hybrid_on_clear_tag; covered by ext/weir unit tests`

### `weir_cache_receive_backplane(vc: WeirValveCache, raw_msg: bytes, now_ms: int) -> bool`
Applies an incoming backplane message from a peer pod to this pod's L1 cache, suppressing
self-origin echoes automatically.
- Returns `len(raw_msg) < 2 implies not result`
- Unchecked: `delegates to ext/cache/hybrid::hybrid_on_backplane_msg; covered by ext/weir unit tests`

### `weir_cache_record_l2_error(vc: WeirValveCache, now_ms: int) -> bool`
Records an L2/downstream failure and returns `true` iff the L2 Fail-Safe circuit breaker is open.
- Unchecked: `delegates to ext/cache/hybrid::hybrid_on_l2_error; covered by ext/weir unit tests`

### `weir_cache_use_failsafe(vc: WeirValveCache, plan: ext/cache/hybrid::HybridPlan) -> bool`
Activates Fail-Safe stale fallback for `plan` if a stale L1 entry is available.
- Returns `result == plan.has_stale`

### `weir_cache_stats_json(vc: WeirValveCache, now_ms: int) -> bytes`
Serializes live `WeirValveCache` telemetry (`pod_id`, `valve_node`, L1/L2/Fail-Safe/backplane
counters) as compact RFC 8259 JSON.
- Returns `len(result) >= 2`
- Unchecked: `delegates to ext/cache/hybrid::hybrid_stats_json; covered by ext/weir unit tests`
