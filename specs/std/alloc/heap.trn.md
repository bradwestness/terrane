# std/alloc/heap

Deterministic binary min-heap priority queue (`MinHeapI64`) with automatic growth,
FIFO sequence tie-breaking on equal priority keys (ideal for DST event queues), and Z3-proved
memory safety.

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 4 KB
- Memory: <= 256 KB
- Fuel: <= 50,000

## Functions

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
