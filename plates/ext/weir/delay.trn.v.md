# ext/weir/delay

Pure (`Only: alloc`), Z3-verified flow-semantics batteries for Weir pipelines:
- **`WeirDelayQueue`**: Bounded material-delay & scheduled-retry queue (`1..=128` slots) holding
  in-flight events until `deliver_at_ms <= now_ms` with earliest-due extraction (`delay_pop_due`).
- **`KeyRateLimiter`**: Bounded per-key token-bucket valve limiter (`256` slots, dual 64-bit key
  fingerprint, zero unbounded arena growth) preventing noisy tenants from starving sibling traffic
  sharing the same valve.

## Constants
- `DELAY_MAX_CAP = 128`
- `LIMITER_SLOTS = 256`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 40 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Behavior

### `delay_new(cap: int) -> WeirDelayQueue`
Creates an empty bounded `WeirDelayQueue` with capacity clamped to `1..=128`.
- Returns `1 <= result.cap <= 128 and result.count == 0`

### `delay_schedule(q: WeirDelayQueue, signal_id: bytes, key: bytes, payload: bytes, amount: int, deliver_at_ms: int, attempt: int) -> int`
Schedules a delayed event for delivery at `deliver_at_ms`, returning its monotonic ID (`>= 1`) or
`0` if `q` is at capacity.
- Returns `result >= 0`
- Unchecked: `mutates bounded delay queue slot arrays and string arena; covered by weir_v1_2_suite`

### `delay_pending(q: WeirDelayQueue) -> int`
Returns the current number of scheduled items waiting in `q` (`>= 0`).
- Returns `(q.count >= 0 implies result == q.count) and (q.count < 0 implies result == 0)`

### `delay_next_due_ms(q: WeirDelayQueue) -> int`
Returns the earliest `deliver_at_ms` across all active items in `q`, or `-1` when empty.
- Returns `result >= -1`
- Unchecked: `scans active delay queue slots; covered by weir_v1_2_suite`

### `delay_pop_due(q: WeirDelayQueue, now_ms: int) -> DelayItem`
Removes and returns the earliest scheduled item with `deliver_at_ms <= now_ms` (`result.id >= 1`),
or an empty `DelayItem` (`result.id == 0`) if none is due yet.
- Returns `result.id >= 0`
- Unchecked: `pops earliest due item from bounded delay queue; covered by weir_v1_2_suite`

### `limiter_new(burst: int, refill_per_sec: int) -> KeyRateLimiter`
Creates a bounded `256`-slot per-key token-bucket rate limiter with `burst` clamped to
`1..=100000` and `refill_per_sec` clamped to `1..=100000`.
- Returns `1 <= result.burst <= 100000 and 1 <= result.refill_per_sec <= 100000 and result.allowed_total == 0 and result.rejected_total == 0`

### `limiter_allow(lim: KeyRateLimiter, key: bytes, cost: int, now_ms: int) -> bool`
Refills tokens for `key` elapsed since its last check up to `lim.burst`, and consumes
`clamp(cost, 1, 100000)` tokens if available (`true`) or rejects (`false`) while tracking
`allowed_total` / `rejected_total`.
- Unchecked: `mutates bounded 256-slot token bucket table; covered by weir_v1_2_suite`

### `limiter_allowed_total(lim: KeyRateLimiter) -> int`
Returns cumulative allowed requests recorded by `lim` (`>= 0`).
- Returns `(lim.allowed_total >= 0 implies result == lim.allowed_total) and (lim.allowed_total < 0 implies result == 0)`

### `limiter_rejected_total(lim: KeyRateLimiter) -> int`
Returns cumulative rejected requests recorded by `lim` (`>= 0`).
- Returns `(lim.rejected_total >= 0 implies result == lim.rejected_total) and (lim.rejected_total < 0 implies result == 0)`
