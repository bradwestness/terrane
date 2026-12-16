# std/alloc/set

Open-addressed linear-probing `SetI64` hash set with automatic power-of-two rehashing,
tombstone deletion, and Z3-proved memory safety.

## Limits
- Wasm size: <= 4 KB
- Fuel: <= 300,000
- Overflow: bv64

## Invariants
- `SetI64`: `cap > 0 and len(keys) >= cap and len(states) >= cap`

## Behavior

### `set_new(min_cap: int) -> SetI64`

Allocates an empty `SetI64` with power-of-two capacity at least `min_cap` (minimum 8).

- Given `0 <= min_cap <= 8192`

### `set_insert(s: SetI64, key: int) -> bool`

Inserts `key` into `s` (auto-rehashing at >= 50% load) and returns `true` if `key` was newly added.

### `set_contains(s: SetI64, key: int) -> bool`

Returns `true` if `key` is present in `s`.

### `set_remove(s: SetI64, key: int) -> bool`

Removes `key` from `s` using a tombstone marker and returns `true` if `key` was present.

### `set_len(s: SetI64) -> int`

Returns the number of distinct elements currently in `s`.

- Returns `result == s.count`

### `set_roundtrip_demo(n: int) -> int`

Inserts `0..n` twice (verifying deduplication), removes even keys, and returns the count of surviving odd keys (`n / 2`).

- Given `0 <= n <= 256`

| n | returns |
| --- | --- |
| 0 | 0 |
| 1 | 0 |
| 6 | 3 |
| 25 | 12 |
| 64 | 32 |

#### Fuzz (25 runs, `n`: int(0..=64))
- `set_roundtrip_demo(n) == n / 2`
