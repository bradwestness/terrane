# std/rand/prng

Seeded deterministic PRNG primitives with Z3-proved range guarantees.

## Permissions
- Only: `rng`

## Constants
- `SEED_A = 42`
- `SEED_B = 99`

## Limits
- Wasm size: <= 1 KB
- Memory: <= 0 B
- Fuel: <= 1,000

## `next_i64() -> int`

### Examples
| seed | returns |
| --- | --- |
| SEED_A | 6255019084209693600 |
| SEED_B | 5479390726109150447 |

## `next_bounded(upper: int) -> int`
- Given `upper > 0`
- Returns `0 <= result < upper`

### Examples
| upper | seed | returns |
| --- | --- | --- |
| 10 | SEED_A | 0 |
| 100 | SEED_B | 47 |

## `next_range(lo: int, hi: int) -> int`
- Given `lo < hi`
- Returns `lo <= result < hi`

### Examples
| lo | hi | seed | returns |
| --- | --- | --- | --- |
| -5 | 5 | SEED_A | -5 |
| -5 | 5 | SEED_B | 2 |
