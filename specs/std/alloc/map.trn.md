# std/alloc/map

Open-addressed linear-probing `MapI64` hash map with automatic power-of-two rehashing,
tombstone deletion, and Z3-proved memory safety.

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 4 KB
- Memory: <= 256 KB
- Fuel: <= 300,000
- Overflow: bv64

## Functions

### `map_new(min_cap: int) -> MapI64`

Allocates an empty `MapI64` with power-of-two capacity at least `min_cap` (minimum 8).

- Param `min_cap`: Minimum slot capacity (`0..=8192`).

#### Contracts
- Given `0 <= min_cap <= 8192`
- Returns `result.cap > 0 && len(result.keys) >= result.cap && len(result.vals) >= result.cap && len(result.states) >= result.cap`

### `map_insert(m: MapI64, key: int, val_in: int) -> bool`

Inserts or updates `(key, val_in)` in `m` (auto-rehashing at >= 50% load) and returns `true` if a new key was inserted.

#### Contracts
- Given `m.cap > 0 && len(m.keys) >= m.cap && len(m.vals) >= m.cap && len(m.states) >= m.cap`

### `map_get_or(m: MapI64, key: int, default_val: int) -> int`

Looks up `key` in `m`, returning its stored value or `default_val` if absent.

#### Contracts
- Given `m.cap > 0 && len(m.keys) >= m.cap && len(m.vals) >= m.cap && len(m.states) >= m.cap`

### `map_remove(m: MapI64, key: int) -> bool`

Removes `key` from `m` using a tombstone marker, returning `true` if the key was present.

#### Contracts
- Given `m.cap > 0 && len(m.keys) >= m.cap && len(m.vals) >= m.cap && len(m.states) >= m.cap`

### `map_roundtrip_demo(n: int) -> int`

Exercises insert, overwrite, rehash, and tombstone deletion across `n` keys in `MapI64` and returns a checksum of surviving values.

#### Contracts
- Given `0 <= n <= 256`

#### Examples
| n | returns |
| --- | --- |
| 0 | 0 |
| 5 | 90 |
| 20 | 1000 |
