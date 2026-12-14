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
- Fuel: <= 50,000

## `run_sim(samples: int) -> int`
- Given `0 <= samples <= 256`
- Returns `result == samples`

### Examples
| samples | returns |
| --- | --- |
| 0 | 0 |
| 12 | 12 |
| 50 | 50 |
