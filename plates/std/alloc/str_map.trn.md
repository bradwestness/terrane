# std/alloc/str_map

Collision-safe byte-slice / string-keyed arena hash map (`StrMapI64`) mapping arbitrary-length
`bytes` keys to `i64` values. Combines `std/core/hash::fnv1a64`, `std/core/cursor::slices_eq`,
a packed growable key arena, tombstone deletion, and automatic power-of-two rehashing.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: none)

## Limits
- Wasm size: <= 6 KB
- Memory: <= 256 KB
- Fuel: <= 300,000
- Overflow: bv64

## Functions

### `str_map_new(min_cap: int) -> StrMapI64`

Allocates an empty `StrMapI64` with power-of-two slot capacity >= `min_cap` (minimum 8).

#### Contracts
- Given `0 <= min_cap <= 4096`
- Returns `result.cap > 0 && len(result.offs) >= result.cap && len(result.lens) >= result.cap && len(result.hashes) >= result.cap && len(result.vals) >= result.cap && len(result.states) >= result.cap && 0 <= result.arena_len <= len(result.arena)`

### `str_map_insert(m: StrMapI64, key: bytes, val_in: int) -> bool`

Inserts or updates `(key, val_in)` in `m` (auto-growing the key arena and rehashing at >= 50% load) and returns `true` if a new key was inserted.

#### Contracts
- Given `m.cap > 0 && len(m.offs) >= m.cap && len(m.lens) >= m.cap && len(m.hashes) >= m.cap && len(m.vals) >= m.cap && len(m.states) >= m.cap && 0 <= m.arena_len <= len(m.arena)`
- Returns `m.cap > 0 && len(m.offs) >= m.cap && len(m.lens) >= m.cap && len(m.hashes) >= m.cap && len(m.vals) >= m.cap && len(m.states) >= m.cap && 0 <= m.arena_len <= len(m.arena)`

### `str_map_get_or(m: StrMapI64, key: bytes, default_val: int) -> int`

Looks up `key` in `m` using hash + exact byte-slice comparison, returning its stored value or `default_val` if absent.

#### Contracts
- Given `m.cap > 0 && len(m.offs) >= m.cap && len(m.lens) >= m.cap && len(m.hashes) >= m.cap && len(m.vals) >= m.cap && len(m.states) >= m.cap`

### `str_map_contains(m: StrMapI64, key: bytes) -> bool`

Returns `true` if `key` is currently present in `m`.

#### Contracts
- Given `m.cap > 0 && len(m.offs) >= m.cap && len(m.lens) >= m.cap && len(m.hashes) >= m.cap && len(m.vals) >= m.cap && len(m.states) >= m.cap`

### `str_map_remove(m: StrMapI64, key: bytes) -> bool`

Removes `key` from `m` via tombstone marker and returns `true` if present.

#### Contracts
- Given `m.cap > 0 && len(m.offs) >= m.cap && len(m.lens) >= m.cap && len(m.hashes) >= m.cap && len(m.vals) >= m.cap && len(m.states) >= m.cap`

### `str_map_len(m: StrMapI64) -> int`

Returns the number of live entries in `m`.

#### Contracts
- Returns `result == m.count`

### `str_map_lookup_demo(k1: bytes, v1: int, k2: bytes, v2: int, query: bytes) -> int`

Inserts `(k1, v1)` and `(k2, v2)` into a `StrMapI64` (overwriting `v1` if `k1 == k2`) and looks up `query` (returning `-1` if absent).

#### Contracts
- Given `len(k1) <= 256 && len(k2) <= 256 && len(query) <= 256`

#### Examples
| k1 | v1 | k2 | v2 | query | returns |
| --- | --- | --- | --- | --- | --- |
| "check" | 1 | "prove" | 2 | "check" | 1 |
| "check" | 1 | "prove" | 2 | "prove" | 2 |
| "check" | 1 | "check" | 9 | "check" | 9 |
| "check" | 1 | "prove" | 2 | "emit" | -1 |
| "" | 7 | "x" | 8 | "" | 7 |

#### Property (25 runs, `k`: ascii len `0..=24`, `v` in `0..=1000`)
- `str_map_lookup_demo(k, v, k, v + 1, k)` == `v + 1`
