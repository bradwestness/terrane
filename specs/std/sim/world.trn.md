# std/sim/world

Discrete-event simulation World (`SimWorld`) built on `std/alloc/heap` and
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
- `MIN_CAP = 8`
- `PCT_MAX = 100`
- `ERR_CLOCK_REGRESSED = -1`
- `ERR_COUNT_MISMATCH = -2`

## Limits
- Wasm size: <= 5 KB
- Memory: <= 256 KB
- Fuel: <= 120,000
- Overflow: checked

## Functions

### `world_new(min_lat_ms: int, jitter_ms: int, drop_pct: int, dup_pct: int) -> SimWorld`

Allocates a fresh discrete-event simulation world starting at virtual time `0 ms`.

- Param `min_lat_ms`: Base one-way network latency in virtual milliseconds.
- Param `jitter_ms`: Upper bound on random latency jitter per packet.
- Param `drop_pct`: Percentage chance of dropping a sent packet (`0..=100`).
- Param `dup_pct`: Percentage chance of duplicating a delivered packet (`0..=100`).

#### Contracts
- Given `min_lat_ms >= 0 && jitter_ms >= 0 && 0 <= drop_pct <= PCT_MAX && 0 <= dup_pct <= PCT_MAX`
- Returns `result.q_count == 0 && result.now_ms == 0 && result.min_lat_ms >= 0 && result.jitter_ms >= 0 && len(result.q_keys) >= MIN_CAP && len(result.q_seqs) >= MIN_CAP && len(result.q_vals) >= MIN_CAP`

### `world_now(w: SimWorld) -> int`

Returns the current virtual simulation clock in milliseconds.

### `world_pending(w: SimWorld) -> int`

Returns the number of queued in-flight events.

### `world_scheduled(w: SimWorld) -> int`

Returns total events scheduled into the world's queue.

### `world_delivered(w: SimWorld) -> int`

Returns total events delivered by `world_step_or`.

### `world_inject_fault_pct(pct: int) -> bool`

Returns `true` with deterministic probability `pct / 100` (e.g. for simulated 503 or timeout fault injection).

#### Contracts
- Given `0 <= pct <= PCT_MAX`

### `world_schedule_at(w: SimWorld, at_ms: int, event_id: int) -> int`

Schedules `event_id` deterministically at `max(at_ms, now_ms)` (bypassing network drops/duplicates) and returns the new queue count.

#### Contracts
- Given `w.q_count >= 0 && w.now_ms >= 0 && w.min_lat_ms >= 0 && w.jitter_ms >= 0 && w.q_count <= len(w.q_keys) && w.q_count <= len(w.q_seqs) && w.q_count <= len(w.q_vals)`
- Returns `result == w.q_count && w.q_count >= 0 && w.now_ms >= 0 && w.min_lat_ms >= 0 && w.jitter_ms >= 0 && w.q_count <= len(w.q_keys) && w.q_count <= len(w.q_seqs) && w.q_count <= len(w.q_vals)`

### `world_send(w: SimWorld, event_id: int) -> int`

Sends `event_id` through the chaotic network (applying drop, latency jitter, and optional duplication); returns `0` if dropped, `1` if scheduled once, or `2` if duplicated.

#### Contracts
- Given `w.q_count >= 0 && w.now_ms >= 0 && w.min_lat_ms >= 0 && w.jitter_ms >= 0 && w.q_count <= len(w.q_keys) && w.q_count <= len(w.q_seqs) && w.q_count <= len(w.q_vals)`
- Returns `0 <= result <= 2 && w.q_count >= 0 && w.now_ms >= 0 && w.min_lat_ms >= 0 && w.jitter_ms >= 0 && w.q_count <= len(w.q_keys) && w.q_count <= len(w.q_seqs) && w.q_count <= len(w.q_vals)`

### `world_step_or(w: SimWorld, idle_val: int) -> int`

Pops the earliest queued event from `w`, advances `now_ms` monotonically, and returns its `event_id` (or `idle_val` if the queue is empty).

#### Contracts
- Given `w.q_count >= 0 && w.now_ms >= 0 && w.min_lat_ms >= 0 && w.jitter_ms >= 0 && w.q_count <= len(w.q_keys) && w.q_count <= len(w.q_seqs) && w.q_count <= len(w.q_vals)`
- Returns `w.q_count >= 0 && w.now_ms >= 0 && w.min_lat_ms >= 0 && w.jitter_ms >= 0 && w.q_count <= len(w.q_keys) && w.q_count <= len(w.q_seqs) && w.q_count <= len(w.q_vals)`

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

#### Property (30 runs, `ds`: buf len `0..=16`, elem `0..=100`)
- `len(sim_timer_order_demo(ds, ds))` == `len(ds)`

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
