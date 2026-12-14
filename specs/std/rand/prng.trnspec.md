# std/rand/prng

Seeded deterministic PRNG primitives with Z3-proved range guarantees.

## Permissions
- Only: `rng`

## Limits
- Wasm size: <= 1 KB
- Memory: <= 0 B
- Fuel: <= 1,000

## `next_i64() -> int`

## `next_bounded(upper: int) -> int`
- Given `upper > 0`
- Returns `0 <= result < upper`

## `next_range(lo: int, hi: int) -> int`
- Given `lo < hi`
- Returns `lo <= result < hi`
