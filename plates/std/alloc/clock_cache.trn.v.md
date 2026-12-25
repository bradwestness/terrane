# std/alloc/clock_cache

Fixed-capacity bounded-arena CLOCK (second-chance LRU) cache (`ClockCache`) with $O(1)$
open-addressed hash indexing, zero-allocation in-place tombstone compaction, and Z3-proved
capacity and bounds safety.

## Limits
- Wasm size: <= 6 KB
- Fuel: <= 500,000
- Overflow: bv

## Invariants
- `ClockCache`: `1 <= cap <= 4096 and 0 <= count <= cap and 0 <= hand < cap and 4 <= hash_cap <= 16384 and len(keys) >= cap and len(vals) >= cap and len(used) >= cap and len(refs) >= cap and len(h_slots) >= hash_cap`

## Guidance
- Bounded CLOCK-eviction cache safe to hold at worker scope outside `(arena_scope ...)` without unbounded memory growth.

## Behavior

### `clock_cache_new(cap: int) -> ClockCache`

Allocates an empty fixed-capacity `ClockCache` holding at most `cap` entries (`1..=4096`) with zero subsequent heap allocations.

- Given `1 <= cap <= 4096`
- Returns `result.cap == cap and result.count == 0`

### `clock_cache_len(c: ClockCache) -> int`

Returns the current number of live entries stored in `c`.

- Returns `0 <= result <= c.cap`

### `clock_cache_contains(c: ClockCache, key: int) -> bool`

Checks whether `key` is currently cached in `c` without updating its reference bit.

### `clock_cache_get_or(c: ClockCache, key: int, default_val: int) -> int`

Looks up `key` in `c`, setting its CLOCK second-chance reference bit on hit and returning `default_val` on miss.

- Returns `c.cap == old(c.cap)`

### `clock_cache_put(c: ClockCache, key: int, val_in: int) -> int`

Inserts or updates `(key, val_in)` in `c`, evicting a cold entry via CLOCK sweep when full. Returns `0` on in-place update, `1` on insert into a free slot, or `2` on eviction + insert.

- Returns `0 <= result <= 2 and c.cap == old(c.cap)`

### `clock_cache_remove(c: ClockCache, key: int) -> bool`

Removes `key` from `c` if present, returning `true` iff an entry was removed.

### `clock_cache_demo(cap: int, ops: int) -> int`

Exercises fill, hot-key second-chance retention, cold-key CLOCK eviction, in-place compaction, and deletion across `ops` operations in a cache of capacity `cap`, returning the number of surviving entries (`<= cap`).

- Given `2 <= cap <= 64 and 0 <= ops <= 200`
- Returns `0 <= result <= cap`

| cap | ops | returns |
| --- | --- | --- |
| 4 | 0 | 0 |
| 4 | 4 | 4 |
| 4 | 20 | 4 |
| 8 | 64 | 8 |

#### Fuzz (20 runs, `cap`: int(2..=16), `ops`: int(0..=64))
- `clock_cache_demo(cap, ops) <= cap`
