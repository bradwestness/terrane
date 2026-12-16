# std/alloc/set

Open-addressed linear-probing `SetI64` hash set with automatic power-of-two rehashing,
tombstone deletion, and Z3-proved memory safety.

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 4 KB
- Memory: <= 256 KB
- Fuel: <= 300,000
- Overflow: bv64

## Functions

### `set_new(min_cap: int) -> SetI64`

Allocates an empty `SetI64` with power-of-two capacity at least `min_cap` (minimum 8).

#### Contracts
- Given `0 <= min_cap <= 8192`
- Returns `result.cap > 0 && len(result.keys) >= result.cap && len(result.states) >= result.cap`

### `set_insert(s: SetI64, key: int) -> bool`

Inserts `key` into `s` (auto-rehashing at >= 50% load) and returns `true` if `key` was newly added.

#### Contracts
- Given `s.cap > 0 && len(s.keys) >= s.cap && len(s.states) >= s.cap`

### `set_contains(s: SetI64, key: int) -> bool`

Returns `true` if `key` is present in `s`.

#### Contracts
- Given `s.cap > 0 && len(s.keys) >= s.cap && len(s.states) >= s.cap`

### `set_remove(s: SetI64, key: int) -> bool`

Removes `key` from `s` using a tombstone marker and returns `true` if `key` was present.

#### Contracts
- Given `s.cap > 0 && len(s.keys) >= s.cap && len(s.states) >= s.cap`

### `set_len(s: SetI64) -> int`

Returns the number of distinct elements currently in `s`.

#### Contracts
- Returns `result == s.count`

### `set_roundtrip_demo(n: int) -> int`

Inserts `0..n` twice (verifying deduplication), removes even keys, and returns the count of surviving odd keys (`n / 2`).

#### Contracts
- Given `0 <= n <= 256`

#### Examples
| n | returns |
| --- | --- |
| 0 | 0 |
| 1 | 0 |
| 6 | 3 |
| 25 | 12 |
| 64 | 32 |

#### Property (25 runs, `n` in `0..=64`)
- `set_roundtrip_demo(n)` == `n / 2`
