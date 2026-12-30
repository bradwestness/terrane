# ext/weir/dedup

Bounded, Z3-verified TTL inbound idempotency & deduplication guard (`WeirDedup`, `Only: alloc`)
using dual 64-bit FNV-1a fingerprints (128-bit collision resistance) in fixed-capacity flat arrays
with zero heap growth across unbounded event streams.

## Constants
- `DEDUP_MAX_CAP = 4096`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 16 KB
- Memory: <= 2 MB
- Fuel: <= 5,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Behavior

### `dedup_new(cap: int, ttl_ms: int) -> WeirDedup`

Allocates a fixed-capacity `WeirDedup` ring table (`cap` clamped to `16..=4096`, `ttl_ms` clamped
to `100..=86400000`).

- Returns `result.cap >= 16 and result.cap <= 4096 and result.ttl_ms >= 100 and result.ttl_ms <= 86400000 and result.dropped == 0 and result.accepted == 0`

### `dedup_check_and_mark(dd: WeirDedup, key: bytes, now_ms: int) -> bool`

Checks whether `key` was already accepted within `dd.ttl_ms` of `now_ms`. Empty keys always pass
(`true`). Returns `false` and increments `dd.dropped` when `key` is an active duplicate; otherwise
records `(key, now_ms + dd.ttl_ms)`, increments `dd.accepted`, and returns `true`.

- When `len(key) == 0`, returns `result == true`
- Unchecked: `mutates bounded TTL fingerprint table; covered by ext/weir unit tests`

### `dedup_dropped_count(dd: WeirDedup) -> int`

Returns the cumulative count of duplicate keys rejected by `dd`.

- Returns `(dd.dropped >= 0 implies result == dd.dropped) and (dd.dropped < 0 implies result == 0)`

### `dedup_accepted_count(dd: WeirDedup) -> int`

Returns the cumulative count of unique keys accepted by `dd`.

- Returns `(dd.accepted >= 0 implies result == dd.accepted) and (dd.accepted < 0 implies result == 0)`
