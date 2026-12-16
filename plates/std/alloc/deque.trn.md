# std/alloc/deque

Growable circular ring-buffer double-ended queue (`DequeI64`) with $O(1)$ amortized
`push_back`, `push_front`, `pop_front_or`, `pop_back_or`, `peek_front_or`, and Z3-proved
checked arithmetic and bounds safety.

## Limits
- Wasm size: <= 4 KB
- Fuel: <= 100,000
- Overflow: checked

## Invariants
- `DequeI64`: `8 <= cap <= 8388608 and len(data) >= cap and 0 <= head < cap and 0 <= count <= cap`

## Behavior

### `deque_new(min_cap: int) -> DequeI64`

Allocates an empty `DequeI64` with capacity at least `min_cap` (minimum 8).

- Given `0 <= min_cap <= 8192`
- Returns `result.cap <= 16384 and result.head == 0 and result.count == 0`

### `deque_len(d: DequeI64) -> int`

Returns the number of elements currently stored in `d`.

- Returns `result == d.count`

### `deque_push_back(d: DequeI64, value: int) -> int`

Appends `value` to the back of `d` (doubling capacity while preserving logical order when full) and returns the new length.

- Given `d.cap <= 4194304`
- Returns `result == d.count and d.cap <= old(d.cap) * 2`

### `deque_push_front(d: DequeI64, value: int) -> int`

Prepends `value` to the front of `d` (doubling capacity while preserving logical order when full) and returns the new length.

- Given `d.cap <= 4194304`
- Returns `result == d.count and d.cap <= old(d.cap) * 2`

### `deque_pop_front_or(d: DequeI64, fallback: int) -> int`

Removes and returns the front element of `d`, or returns `fallback` if empty.

### `deque_pop_back_or(d: DequeI64, fallback: int) -> int`

Removes and returns the back element of `d`, or returns `fallback` if empty.

### `deque_peek_front_or(d: DequeI64, fallback: int) -> int`

Returns the front element of `d` without removing it, or `fallback` if empty.

### `deque_roundtrip_demo(n: int) -> int`

Pushes `0..n` alternating front/back (triggering wrap-around and dynamic growth), pops them all, and returns the exact sum `n * (n - 1) / 2`.

- Given `0 <= n <= 128`

| n | returns |
| --- | --- |
| 0 | 0 |
| 1 | 0 |
| 5 | 10 |
| 20 | 190 |
| 50 | 1225 |

#### Fuzz (25 runs, `n`: int(0..=64))
- `deque_roundtrip_demo(n) * 2 == n * (n - 1)`
