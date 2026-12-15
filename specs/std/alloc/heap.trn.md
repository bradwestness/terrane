# std/alloc/heap

Deterministic binary min-heap priority queue (`MinHeapI64`) with automatic growth,
FIFO sequence tie-breaking on equal priority keys (ideal for DST event queues), and Z3-proved
memory safety.

## Permissions
- Only: `alloc`

## Constants
- `MIN_CAP = 4`

## Limits
- Wasm size: <= 4 KB
- Memory: <= 256 KB
- Fuel: <= 750,000
- Overflow: checked

## Functions

### `heap_new(cap: int) -> MinHeapI64`

Allocates an empty `MinHeapI64` with initial capacity at least `MIN_CAP` (4).

#### Contracts
- Given `0 <= cap <= 8192`
- Returns `result.count == 0 && len(result.keys) >= MIN_CAP && len(result.seqs) >= MIN_CAP && len(result.vals) >= MIN_CAP`

### `heap_len(h: MinHeapI64) -> int`

Returns the current number of entries stored in `h`.

### `heap_peek_key(h: MinHeapI64) -> int`

Returns the minimum key in non-empty `h`.

#### Contracts
- Given `h.count > 0 && h.count <= len(h.keys)`

### `heap_peek_val(h: MinHeapI64) -> int`

Returns the value associated with the minimum entry in non-empty `h`.

#### Contracts
- Given `h.count > 0 && h.count <= len(h.vals)`

### `grow_i64_buf(old: buf, used: int, min_cap: int) -> buf`

Allocates a larger `buf` of length `>= min_cap` and copies the first `used` elements from `old`.

#### Contracts
- Given `0 <= used <= len(old) && used <= min_cap <= 8388608`
- Returns `len(result) >= min_cap`

### `sift_up(ks: buf, ss: buf, vs: buf, start_idx: int) -> unit`

Restores the min-heap invariant upward from `start_idx` across parallel `(keys, seqs, vals)` buffers.

#### Contracts
- Given `start_idx >= 0 && start_idx < len(ks) && start_idx < len(ss) && start_idx < len(vs)`

### `sift_down(ks: buf, ss: buf, vs: buf, count: int) -> unit`

Restores the min-heap invariant downward from index `0` across `count` live entries in parallel `(keys, seqs, vals)` buffers.

#### Contracts
- Given `count > 0 && count <= len(ks) && count <= len(ss) && count <= len(vs)`

### `heap_push(h: MinHeapI64, key: int, val_in: int) -> int`

Pushes `(key, val_in)` into `h` with a monotonic FIFO tie-breaking sequence number and returns the new entry count.

#### Contracts
- Given `h.count >= 0 && h.count < 8388608 && h.count <= len(h.keys) && h.count <= len(h.seqs) && h.count <= len(h.vals)`
- Returns `result == h.count && h.count >= 0 && h.count <= len(h.keys) && h.count <= len(h.seqs) && h.count <= len(h.vals)`

### `heap_pop_val(h: MinHeapI64) -> int`

Pops the minimum entry from non-empty `h` and returns its associated value.

#### Contracts
- Given `h.count > 0 && h.count <= len(h.keys) && h.count <= len(h.seqs) && h.count <= len(h.vals)`
- Returns `h.count >= 0 && h.count <= len(h.keys) && h.count <= len(h.seqs) && h.count <= len(h.vals)`

### `heap_drain_order(keys: buf, vals: buf) -> buf`

Inserts all `(keys[i], vals[i])` pairs into a `MinHeapI64` and drains their values in ascending key order with deterministic FIFO tie-breaking.

#### Contracts
- Given `len(keys) == len(vals)`
- Returns `len(result) == len(keys)`

#### Examples
| keys | vals | returns |
| --- | --- | --- |
| [] | [] | [] |
| [42] | [7] | [7] |
| [30, 10, 20] | [1, 2, 3] | [2, 3, 1] |
| [30, 10, 20, 10, 10] | [1, 2, 3, 4, 5] | [2, 4, 5, 3, 1] |
| [5, 4, 3, 2, 1, 0, -1, -2] | [10, 20, 30, 40, 50, 60, 70, 80] | [80, 70, 60, 50, 40, 30, 20, 10] |

#### Property (30 runs, `xs`: buf len `0..=16`, elem `-100..=100`)
- `len(heap_drain_order(xs, xs))` == `len(xs)`

### `heap_sort_check_demo(n: int) -> int`

Pushes `n..=1` into a `MinHeapI64`, verifies monotonic non-decreasing pop order, and returns the sum of drained elements.

#### Contracts
- Given `0 <= n <= 256`

#### Examples
| n | returns |
| --- | --- |
| 0 | 0 |
| 1 | 1 |
| 10 | 55 |
| 24 | 300 |

#### Fuzz (20 runs, `n` in `0..=24`)
- `heap_sort_check_demo(n)` == `(n * (n + 1)) / 2`
