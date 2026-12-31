# ext/resilience/bulkhead

Pure, Z3-verified bounded concurrency-permit `Bulkhead` (`bulkhead_new`, `bulkhead_try_acquire`,
`bulkhead_release`, `bulkhead_in_flight`, `bulkhead_available`, `bulkhead_rejected`) and O(1)
weighted `SlidingWindowLimiter` (`sliding_limiter_new`, `sliding_limiter_check`, `Only: alloc`)
with zero unbounded heap growth.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)

## Limits
- Wasm size: <= 24 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Guard bounded downstream pools with `bulkhead_try_acquire` / `bulkhead_release` (`0 <= in_flight <= max_concurrent` proved by Z3).
- Pair `SlidingWindowLimiter` with `ext/http/middleware::{extract_rate_limit_key, rate_limit_response_429, apply_rate_limit_headers}` for per-key/per-IP HTTP `429 Too Many Requests` + `X-RateLimit-*` enforcement.

## Behavior

### `bulkhead_new(max_concurrent: int) -> Bulkhead`

Creates a concurrency-permit `Bulkhead` with `max_concurrent` clamped to `1..=100000` and zero
in-flight permits.

- Returns `1 <= result.max_concurrent <= 100000`

### `bulkhead_try_acquire(bh: Bulkhead) -> bool`

Attempts to acquire one concurrency permit without blocking: returns `true` and increments
`in_flight` when `in_flight < max_concurrent`, or increments `rejected` and returns `false` when
at capacity.

- Unchecked: `mutates bounded Bulkhead permit stats cell`

### `bulkhead_release(bh: Bulkhead) -> unit`

Releases one acquired permit, saturating at `0` so double-release never underflows.

- Unchecked: `mutates bounded Bulkhead permit stats cell`

### `bulkhead_in_flight(bh: Bulkhead) -> int`

Returns the current number of active in-flight permits (`>= 0`).

- Returns `result >= 0`
- Unchecked: `reads live Bulkhead stats buffer; verified in bulkhead_suite`

### `bulkhead_available(bh: Bulkhead) -> int`

Returns the remaining available permits (`0 <= result <= bh.max_concurrent`).

- Returns `result >= 0`
- Unchecked: `reads live Bulkhead stats buffer; verified in bulkhead_suite`

### `bulkhead_rejected(bh: Bulkhead) -> int`

Returns the total count of rejected acquire attempts (`>= 0`).

- Returns `result >= 0`
- Unchecked: `reads live Bulkhead stats buffer; verified in bulkhead_suite`

### `sliding_limiter_new(limit: int, window_ms: int, max_keys: int) -> SlidingWindowLimiter`

Allocates a bounded fixed-capacity `SlidingWindowLimiter` allowing at most `limit` requests
(`1..=1000000`) per `window_ms` (`100..=86400000`) across up to `max_keys` (`1..=1024`) tracked
key buckets.

- Returns `1 <= result.limit <= 1000000 and 100 <= result.window_ms <= 86400000 and 1 <= result.max_keys <= 1024`

### `sliding_limiter_check(lim: SlidingWindowLimiter, key: bytes, now_ms: int) -> RateLimitDecision`

Evaluates `key` at timestamp `now_ms >= 0` using weighted sliding-window interpolation across the
current and immediately preceding window. Returns `RateLimitDecision { allowed, limit, remaining,
reset_ms, retry_after_ms }`.

- Returns `result.limit >= 1 and result.remaining >= 0 and result.retry_after_ms >= 0`
