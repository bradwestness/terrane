# Hybrid L1/L2 Cache & Backplane (`ext/cache`)

**`plates/ext/cache`** is Terrane's FusionCache-inspired, Z3-verified **Hybrid L1/L2 Cache +
Distributed Backplane** library — built for horizontally scaled multi-pod services (e.g. Kubernetes
deployments consuming Kafka topics, Cosmos/Postgres change feeds, or webhooks) where pods need fast
local L1 reads to avoid hammering databases on every event, shared L2 warmth, Fail-Safe stale
fallback during outages, and instant **cross-pod cache busting** when one pod handles a mutating
event.

```text
   Kafka / Change Feed Partition 0                Kafka / Change Feed Partition 1
                 │                                              │
                 ▼                                              ▼
      ┌─────────────────────┐                        ┌─────────────────────┐
      │   Pod A (Weir/Pave) │                        │   Pod B (Weir/Pave) │
      │  L1 LRU + Fail-Safe │                        │  L1 LRU + Fail-Safe │
      │  (Only: alloc)      │                        │  (Only: alloc)      │
      └──────────┬──────────┘                        └──────────┬──────────┘
                 │ GET/SET/DEL + PUBLISH  ◄── Backplane ──► SUBSCRIBE  │
                 └───────────────────►  Redis L2 / PubSub  ◄───────────┘
```

---

## Modules & Capability Attenuation

Core caching, backplane framing, loop suppression, and L2 circuit-breaker orchestration live under
**`Only: alloc`** (zero `net`, `fs`, or `clock`), so domain logic, Weir topologies, and unit tests
stay 100% pure and deterministic while network-enabled pods attach `ext/cache/redis_l2` (or any
NATS/Kafka transport) at the outer boundary.

| Module | Permissions | Key Capabilities |
| :--- | :--- | :--- |
| **`ext/cache/l1`** | `Only: alloc` | Bounded L1 LRU (`1..=256` entries), dual logical + Fail-Safe TTLs (`CACHE_HIT_FRESH` / `CACHE_HIT_STALE` / `CACHE_MISS`), tag-based bulk invalidation, single-flight stampede leases, deterministic jitter (`cache_effective_ttl_ms`), and JSON stats (`l1_stats_json`). |
| **`ext/cache/backplane`** | `Only: alloc` | Transport-agnostic RFC 8259 JSON backplane codec (`BP_OP_SET`, `BP_OP_REMOVE`, `BP_OP_EXPIRE`, `BP_OP_CLEAR_TAG`) with Z3-proved **self-origin loop suppression** (`bp_should_apply`) and Fail-Safe-preserving soft invalidation (`bp_apply_to_l1`). |
| **`ext/cache/hybrid`** | `Only: alloc` | Pure FusionCache orchestrator (`HybridCache`): L2 Fail-Safe circuit breaker (`hybrid_on_l2_error`, `hybrid_l2_is_open`), lookup planner (`hybrid_plan_get`), write-through backplane broadcast generation (`hybrid_on_set`, `hybrid_on_remove`, `hybrid_on_expire`, `hybrid_on_clear_tag`), and unified JSON telemetry (`hybrid_stats_json`). |
| **`ext/cache/redis_l2`** | `Only: alloc, clock, fs, net, rng` | Ready-to-use Redis L2 + Redis Pub/Sub cross-pod backplane adapter built over `ext/redis/client` (`redis_hybrid_get`, `redis_hybrid_set`, `redis_hybrid_remove`, `redis_hybrid_expire`, `redis_hybrid_clear_tag`, `redis_hybrid_subscribe_backplane`, `redis_hybrid_poll_backplane`). |

---

## Key FusionCache Patterns Supported

### 1. Cross-Pod Cache Busting (Key & Tag Invalidation)
When **Pod A** consumes a change-feed event (e.g., `"account.sanctioned"` or `"policy.updated"`):
- **Single-key soft bust (`BP_OP_EXPIRE` / `BP_OP_SET`):** Marks the key logically expired on every peer pod while **preserving its Fail-Safe stale value** in case L2 or the upstream DB fails during refresh.
- **Single-key hard bust (`BP_OP_REMOVE`):** Removes the key from L1 and L2 everywhere (ideal for security revocations or hard deletes).
- **Entity / Tag bust (`BP_OP_CLEAR_TAG`):** Invalidates every cached key carrying a tag (e.g., `"acct:acct-42"` or `"policy:fraud"`) across every pod in one broadcast.
- **Self-Origin Loop Suppression:** Every pod tags broadcasts with its unique `instance_id` (`pod-a`, hostname, or K8s pod UID). `bp_should_apply` is Z3-verified to drop self-origin echoes so a pod never invalidates the fresh value it just wrote.

### 2. Fail-Safe + L2 Circuit Breaker
Every L1 entry carries two timestamps: `logical_exp_ms` and `failsafe_exp_ms` (`>= logical_exp_ms`).
- While `now_ms < logical_exp_ms`, `l1_get` returns `CACHE_HIT_FRESH` with zero network RTT.
- When `logical_exp_ms <= now_ms < failsafe_exp_ms`, `hybrid_plan_get` probes L2 while keeping the stale value ready.
- If L2 errors exceed `l2_fail_threshold`, the L2 circuit breaker opens for `l2_cooldown_ms`: subsequent reads skip the unhealthy L2 immediately (`PLAN_FACTORY_WITH_FAILSAFE`) and serve the Fail-Safe stale value without blocking the consumer loop.

### 3. Using `ext/cache` Inside Weir (`ext/weir/cache`)
Weir provides a first-class valve cache wrapper in **`ext/weir/cache`** (`WeirValveCache`):
- Attach `weir_cache_new(pod_id, valve_node, ...)` to decision valves to cache hot reference/account lookups across messages.
- Call `weir_cache_bust_key` or `weir_cache_bust_tag` when a mutating event arrives, publish the returned frame on your backplane (Redis Pub/Sub via `ext/cache/redis_l2`, NATS, or Kafka), and feed peer messages into `weir_cache_receive_backplane`.
- See [[Weir Stocks & Flows Framework|Weir]] and [`examples/ruleflow`](https://github.com/bradwestness/terrane/tree/main/examples/ruleflow) for a complete runnable integration.
