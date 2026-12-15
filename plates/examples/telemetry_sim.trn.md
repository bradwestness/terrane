# examples/telemetry_sim

Real-world side-effectful DST demo importing the `std` meta-plate (`std/alloc/vec`,
`std/alloc/map`, `std/time/clock`, `std/rand/prng`, and `std/io/console`) in one line.

## Permissions
- Only: `alloc, io, clock, rng`

## Dependencies
- `std` (allow: `alloc, io, clock, rng`)

## Limits
- Wasm size: <= 6 KB
- Memory: <= 64 KB
- Fuel: <= 120,000

## Functions

### `run_sim(samples: int) -> int`

Draws `samples` deterministic telemetry readings, buckets them into a hash map, logs a summary report to `stdout`, and returns the total sample count.

- Param `samples`: Number of simulated samples to record (`0..=256`).

#### Contracts
- Given `0 <= samples <= 256`
- Returns `result == samples`

#### Examples
| samples | returns |
| --- | --- |
| 0 | 0 |
| 12 | 12 |
| 50 | 50 |

#### Case: deterministic seed 42 telemetry log
- `samples`: `5`
- `seed`: `42`
- `returns`: `5`
- `stdout`:
```text
--- telemetry_sim ---
samples=5
bucket_0=1
bucket_1=0
bucket_2=3
bucket_3=1
elapsed_ms=10

```
