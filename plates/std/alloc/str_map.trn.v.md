# std/alloc/str_map

Collision-safe byte-slice / string-keyed arena hash map (`StrMapI64`) mapping arbitrary-length
`bytes` keys to `i64` values. Combines `std/core/hash::fnv1a64`, `std/core/cursor::slices_eq`,
a packed growable key arena, tombstone deletion, and automatic power-of-two rehashing.

## Dependencies
- `std/core` (allow: `pure`)

## Limits
- Fuel: <= 300,000
- Overflow: bv

## Invariants
- `StrMapI64`: `cap > 0 and len(offs) >= cap and len(lens) >= cap and len(hashes) >= cap and len(vals) >= cap and len(states) >= cap and 0 <= arena_len <= len(arena)`

## Guidance
- Arena-backed string-to-`i64` hash map for short-lived lookups; for long-lived caches that must outlive `(arena_scope ...)`, prefer `std/alloc/heap_map` or `std/alloc/clock_cache`.

## Behavior

### `str_map_new(min_cap: int) -> StrMapI64`

Allocates an empty `StrMapI64` with power-of-two slot capacity >= `min_cap` (minimum 8).

- Given `0 <= min_cap <= 4096`

### `str_map_insert(m: StrMapI64, key: bytes, val_in: int) -> bool`

Inserts or updates `(key, val_in)` in `m` (auto-growing the key arena and rehashing at >= 50% load) and returns `true` if a new key was inserted.

### `str_map_get_or(m: StrMapI64, key: bytes, default_val: int) -> int`

Looks up `key` in `m` using hash + exact byte-slice comparison, returning its stored value or `default_val` if absent.

### `str_map_contains(m: StrMapI64, key: bytes) -> bool`

Returns `true` if `key` is currently present in `m`.

### `str_map_remove(m: StrMapI64, key: bytes) -> bool`

Removes `key` from `m` via tombstone marker and returns `true` if present.

### `str_map_len(m: StrMapI64) -> int`

Returns the number of live entries in `m`.

- Returns `result == m.count`

### `str_map_lookup_demo(k1: bytes, v1: int, k2: bytes, v2: int, query: bytes) -> int`

Inserts `(k1, v1)` and `(k2, v2)` into a `StrMapI64` (overwriting `v1` if `k1 == k2`) and looks up `query` (returning `-1` if absent).

- Given `len(k1) <= 256 and len(k2) <= 256 and len(query) <= 256`

| k1 | v1 | k2 | v2 | query | returns |
| --- | --- | --- | --- | --- | --- |
| "check" | 1 | "prove" | 2 | "check" | 1 |
| "check" | 1 | "prove" | 2 | "prove" | 2 |
| "check" | 1 | "check" | 9 | "check" | 9 |
| "check" | 1 | "prove" | 2 | "emit" | -1 |
| "" | 7 | "x" | 8 | "" | 7 |

#### Fuzz (25 runs, `k`: ascii(0..=24), `v`: int(0..=1000))
- `str_map_lookup_demo(k, v, k, v + 1, k) == v + 1`
