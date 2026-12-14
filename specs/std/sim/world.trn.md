# std/sim/world

Terrane-native discrete-event simulation World (`SimWorld`) built on `std/alloc/heap` and
`std/rand/prng`. Drives virtual time monotonically, injects seeded network latency jitter,
packet drops, and duplicate deliveries, and replays bit-for-bit from a single seed.

## Permissions
- Only: `alloc, rng`

## Dependencies
- `std/alloc` (allow: `alloc`)
- `std/rand` (allow: `rng`)

## Topology
```mermaid
flowchart LR
    world["std/sim/world"] -->|alloc| std_alloc["std/alloc"]
    world -->|rng| std_rand["std/rand"]
```

## Constants
- `ERR_CLOCK_REGRESSED = -1`
- `ERR_COUNT_MISMATCH = -2`

## Limits
- Wasm size: <= 5 KB
- Memory: <= 256 KB
- Fuel: <= 50,000

## Functions

### `sim_timer_order_demo(delays: buf, ids: buf) -> buf`

Schedules timer events at `delays[i]` with identifiers `ids[i]` in a `SimWorld` and returns the drained delivery order (monotonic by virtual time, FIFO on ties).

#### Contracts
- Given `len(delays) == len(ids)`
- Returns `len(result) == len(delays)`

#### Examples
| delays | ids | returns |
| --- | --- | --- |
| [] | [] | [] |
| [25] | [7] | [7] |
| [30, 10, 20, 10] | [1, 2, 3, 4] | [2, 4, 3, 1] |
| [50, 0, 50, 0] | [10, 20, 30, 40] | [20, 40, 10, 30] |

### `sim_delivery_summary(n_msgs: int, min_lat: int, jitter: int, drop_pct: int, dup_pct: int) -> int`

Sends `n_msgs` messages through a fault-injecting `SimWorld` network channel, verifies monotonic virtual time, and returns total delivered packets (or a negative error code on invariant violation).

#### Contracts
- Given `0 <= n_msgs <= 32`
- Given `0 <= min_lat <= 1000`
- Given `0 <= jitter <= 1000`
- Given `0 <= drop_pct <= 100`
- Given `0 <= dup_pct <= 100`
- Returns `result >= ERR_COUNT_MISMATCH`

#### Examples
| n_msgs | min_lat | jitter | drop_pct | dup_pct | seed | returns |
| --- | --- | --- | --- | --- | --- | --- |
| 0 | 10 | 5 | 20 | 20 | 1 | 0 |
| 8 | 10 | 0 | 0 | 0 | 1 | 8 |
| 8 | 10 | 50 | 100 | 0 | 1 | 0 |
| 6 | 5 | 20 | 0 | 100 | 1 | 12 |

#### Simulate (30 seeds, seed_start: 100)
- `sim_delivery_summary(10, 5, 25, 0, 0)` == `10`
- `sim_delivery_summary(10, 5, 25, 25, 25)` >= `0`
- `sim_delivery_summary(10, 5, 25, 100, 100)` == `0`
