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
- Overflow: checked

## Functions

### `next_i64() -> int`

Draws the next raw deterministic 64-bit pseudorandom integer from the host `rng` capability.

#### Examples
| seed | returns |
| --- | --- |
| SEED_A | 6255019084209693600 |
| SEED_B | 5479390726109150447 |

### `next_bounded(upper: int) -> int`

Draws a deterministic integer uniformly reduced into `[0, upper)`.

#### Contracts
- Given `upper > 0`
- Returns `0 <= result < upper`

#### Examples
| upper | seed | returns |
| --- | --- | --- |
| 10 | SEED_A | 0 |
| 100 | SEED_B | 47 |

### `next_range(lo: int, hi: int) -> int`

Draws a deterministic integer in the half-open interval `[lo, hi)`.

#### Contracts
- Given `lo < hi && hi - lo <= 9223372036854775807`
- Returns `lo <= result < hi`

#### Examples
| lo | hi | seed | returns |
| --- | --- | --- | --- |
| -5 | 5 | SEED_A | -5 |
| -5 | 5 | SEED_B | 2 |
