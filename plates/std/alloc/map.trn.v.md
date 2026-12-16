# std/alloc/map

Open-addressed linear-probing `MapI64` hash map with automatic power-of-two rehashing,
tombstone deletion, and Z3-proved memory safety.

## Limits
- Wasm size: <= 4 KB
- Fuel: <= 300,000
- Overflow: bv64

## Invariants
- `MapI64`: `cap > 0 and len(keys) >= cap and len(vals) >= cap and len(states) >= cap`

## Behavior

### `map_new(min_cap: int) -> MapI64`

Allocates an empty `MapI64` with power-of-two capacity at least `min_cap` (minimum 8).

- Param `min_cap`: Minimum slot capacity (`0..=8192`).
- Given `0 <= min_cap <= 8192`

### `map_insert(m: MapI64, key: int, val_in: int) -> bool`

Inserts or updates `(key, val_in)` in `m` (auto-rehashing at >= 50% load) and returns `true` if a new key was inserted.

### `map_get_or(m: MapI64, key: int, default_val: int) -> int`

Looks up `key` in `m`, returning its stored value or `default_val` if absent.

### `map_remove(m: MapI64, key: int) -> bool`

Removes `key` from `m` using a tombstone marker, returning `true` if the key was present.

### `map_roundtrip_demo(n: int) -> int`

Exercises insert, overwrite, rehash, and tombstone deletion across `n` keys in `MapI64` and returns a checksum of surviving values.

- Given `0 <= n <= 256`

| n | returns |
| --- | --- |
| 0 | 0 |
| 5 | 90 |
| 20 | 1000 |
