# std/alloc/map

Open-addressed linear-probing `MapI64` hash map with automatic power-of-two rehashing,
tombstone deletion, and Z3-proved memory safety.

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 4 KB
- Memory: <= 256 KB
- Fuel: <= 50,000

## Functions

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
