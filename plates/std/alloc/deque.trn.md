# std/alloc/deque

Growable circular ring-buffer double-ended queue (`DequeI64`) with $O(1)$ amortized
`push_back`, `push_front`, `pop_front_or`, `pop_back_or`, `peek_front_or`, and Z3-proved
checked arithmetic and bounds safety.

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 4 KB
- Memory: <= 256 KB
- Fuel: <= 100,000
- Overflow: checked

## Functions

### `deque_new(min_cap: int) -> DequeI64`

Allocates an empty `DequeI64` with capacity at least `min_cap` (minimum 8).

#### Contracts
- Given `0 <= min_cap <= 8192`
- Returns `result.cap >= 8 && result.cap <= 16384 && len(result.data) >= result.cap && result.head == 0 && result.count == 0`

### `deque_len(d: DequeI64) -> int`

Returns the number of elements currently stored in `d`.

#### Contracts
- Given `0 <= d.count <= d.cap`
- Returns `result == d.count`

### `deque_push_back(d: DequeI64, value: int) -> int`

Appends `value` to the back of `d` (doubling capacity while preserving logical order when full) and returns the new length.

#### Contracts
- Given `8 <= d.cap <= 4194304 && len(d.data) >= d.cap && 0 <= d.head < d.cap && 0 <= d.count <= d.cap`
- Returns `result == d.count && 0 <= d.count <= d.cap && 0 <= d.head < d.cap && len(d.data) >= d.cap`

### `deque_push_front(d: DequeI64, value: int) -> int`

Prepends `value` to the front of `d` (doubling capacity while preserving logical order when full) and returns the new length.

#### Contracts
- Given `8 <= d.cap <= 4194304 && len(d.data) >= d.cap && 0 <= d.head < d.cap && 0 <= d.count <= d.cap`
- Returns `result == d.count && 0 <= d.count <= d.cap && 0 <= d.head < d.cap && len(d.data) >= d.cap`

### `deque_pop_front_or(d: DequeI64, fallback: int) -> int`

Removes and returns the front element of `d`, or returns `fallback` if empty.

#### Contracts
- Given `8 <= d.cap <= 8388608 && len(d.data) >= d.cap && 0 <= d.head < d.cap && 0 <= d.count <= d.cap`
- Returns `0 <= d.count <= d.cap && 0 <= d.head < d.cap`

### `deque_pop_back_or(d: DequeI64, fallback: int) -> int`

Removes and returns the back element of `d`, or returns `fallback` if empty.

#### Contracts
- Given `8 <= d.cap <= 8388608 && len(d.data) >= d.cap && 0 <= d.head < d.cap && 0 <= d.count <= d.cap`
- Returns `0 <= d.count <= d.cap && 0 <= d.head < d.cap`

### `deque_peek_front_or(d: DequeI64, fallback: int) -> int`

Returns the front element of `d` without removing it, or `fallback` if empty.

#### Contracts
- Given `8 <= d.cap <= 8388608 && len(d.data) >= d.cap && 0 <= d.head < d.cap && 0 <= d.count <= d.cap`

### `deque_roundtrip_demo(n: int) -> int`

Pushes `0..n` alternating front/back (triggering wrap-around and dynamic growth), pops them all, and returns the exact sum `n * (n - 1) / 2`.

#### Contracts
- Given `0 <= n <= 128`

#### Examples
| n | returns |
| --- | --- |
| 0 | 0 |
| 1 | 0 |
| 5 | 10 |
| 20 | 190 |
| 50 | 1225 |

#### Property (25 runs, `n` in `0..=64`)
- `deque_roundtrip_demo(n) * 2` == `n * (n - 1)`
