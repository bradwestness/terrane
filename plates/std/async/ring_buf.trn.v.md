# std/async/ring_buf

Fixed-capacity zero-reallocation SPSC ring buffer (`SpscRingI64`) with explicit backpressure,
half-close draining, cooperative `async.sleep_ms` push backoff, and Z3-proved circular index
bounds safety.

## Invariants
- `SpscRingI64`: `1 <= cap <= 8192 and 0 <= head < cap and 0 <= tail < cap and 0 <= count <= cap and len(data) >= cap`

## Behavior

### `ring_new(cap: int) -> SpscRingI64`

Allocates an empty bounded `SpscRingI64` holding up to `cap` items (`1..=8192`) with zero subsequent allocations.

- Given `1 <= cap <= 8192`
- Returns `result.cap == cap and result.count == 0 and result.closed == false`

### `ring_len(r: SpscRingI64) -> int`

Returns the number of unread elements currently buffered in `r`.

- Returns `0 <= result <= r.cap`

### `ring_free(r: SpscRingI64) -> int`

Returns the number of free slots remaining before backpressure engages.

- Returns `0 <= result <= r.cap and result == r.cap - r.count`

### `ring_is_full(r: SpscRingI64) -> bool`

Returns `true` iff `r` has zero free slots (`r.count == r.cap`).

### `ring_is_empty(r: SpscRingI64) -> bool`

Returns `true` iff `r` contains zero buffered elements (`r.count == 0`).

### `ring_close(r: SpscRingI64) -> unit`

Half-closes `r` so future pushes fail while buffered elements remain readable until drained.

- Returns `r.closed == true`

### `ring_try_push(r: SpscRingI64, val_in: int) -> bool`

Attempts to enqueue `val_in` into `r`, returning `false` without allocating when `r` is full or closed.

### `ring_try_pop_or(r: SpscRingI64, default_val: int) -> int`

Pops the oldest buffered element in FIFO order, or returns `default_val` if empty.

### `ring_push_with_backoff(r: SpscRingI64, val_in: int, max_retries: int, wait_ms: int) -> bool`

Attempts to push `val_in`, retrying up to `max_retries` times with `wait_ms` virtual sleep backoff while open and full.

- Given `1 <= max_retries <= 16 and 0 <= wait_ms <= 10000`

### `ring_drain_into(r: SpscRingI64, out: buf) -> int`

Drains up to `len(out)` buffered elements in FIFO order into `out`, returning the exact count drained.

- Returns `0 <= result <= len(out)`

### `ring_roundtrip_demo(cap: int, items: int) -> int`

Exercises fill, backpressure rejection, FIFO wraparound pop, half-close draining, and batch drain across `items` values in a ring of capacity `cap`, returning the exact sum of popped items or `-1` on any order violation.

- Given `1 <= cap <= 64 and 0 <= items <= 128`

| cap | items | returns |
| --- | --- | --- |
| 4 | 0 | 0 |
| 4 | 4 | 6 |
| 4 | 10 | 45 |
| 8 | 20 | 190 |

#### Fuzz (20 runs, `cap`: int(1..=16), `items`: int(0..=32))
- `ring_roundtrip_demo(cap, items) == (items * (items - 1)) / 2`
