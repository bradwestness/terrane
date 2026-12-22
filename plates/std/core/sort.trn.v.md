# std/core/sort

Pure, zero-allocation deterministic sorting and binary search over `buf` (`i64` slices):
in-place $O(N \log N)$ heapsort (`sort_i64`), $O(\log N)$ `lower_bound` and `binary_search`,
and Z3-proved monotonicity checking (`is_sorted`).

## Limits
- Wasm size: <= 4 KB
- Memory: <= 0 B
- Fuel: <= 50,000
- Overflow: checked

## Behavior

### `is_sorted(xs: buf) -> bool`

Returns `true` iff every adjacent pair in `xs` satisfies `xs[k] <= xs[k + 1]`.

- Returns `result == (len(xs) <= 1 or forall(k, 0, len(xs) - 1, load(xs, k) <= load(xs, k + 1)))`

| xs | returns |
| --- | --- |
| [] | true |
| [42] | true |
| [-5, 0, 0, 7, 99] | true |
| [1, 3, 2] | false |
| [2, 1] | false |

### `lower_bound(xs: buf, target: int) -> int`

Binary-searches a sorted `xs` for the smallest index `i` with `xs[i] >= target`, returning `len(xs)` if all elements are `< target`.

- Given `len(xs) <= 1073741824`
- Returns `0 <= result <= len(xs)`

| xs | target | returns |
| --- | --- | --- |
| [] | 5 | 0 |
| [1, 3, 3, 7, 9] | 0 | 0 |
| [1, 3, 3, 7, 9] | 3 | 1 |
| [1, 3, 3, 7, 9] | 4 | 3 |
| [1, 3, 3, 7, 9] | 9 | 4 |
| [1, 3, 3, 7, 9] | 10 | 5 |

### `binary_search(xs: buf, target: int) -> int`

Binary-searches a sorted `xs` for `target`, returning a matching index `0 <= i < len(xs)` or `-1` if absent.

- Given `len(xs) <= 1073741824`
- Returns `-1 <= result < len(xs) and (result >= 0 implies load(xs, result) == target)`

| xs | target | returns |
| --- | --- | --- |
| [] | 1 | -1 |
| [10] | 10 | 0 |
| [10] | 9 | -1 |
| [-10, -2, 0, 4, 15, 42] | -10 | 0 |
| [-10, -2, 0, 4, 15, 42] | 4 | 3 |
| [-10, -2, 0, 4, 15, 42] | 42 | 5 |
| [-10, -2, 0, 4, 15, 42] | 5 | -1 |

### `sort_i64(xs: buf) -> unit`

Sorts `xs` in ascending order in place using deterministic zero-allocation $O(N \log N)$ heapsort.

- Given `len(xs) <= 1073741824`
- Returns `len(xs) == old(len(xs)) and permutation(xs, old(xs))`

#### Case: sorts arbitrary elements
- `xs`: `[3, -1, 4, 1, 5]`
- `after xs`: `[-1, 1, 3, 4, 5]`

### `sort_and_verify(xs: buf) -> bool`

Sorts `xs` in place with `sort_i64`, checks every element is retrievable via `binary_search`, and returns `is_sorted(xs)`.

- Given `len(xs) <= 64`
- Returns `result implies (len(xs) <= 1 or forall(k, 0, len(xs) - 1, load(xs, k) <= load(xs, k + 1)))`

| xs | returns |
| --- | --- |
| [] | true |
| [7] | true |
| [5, 4, 3, 2, 1] | true |
| [3, -1, 4, 1, 5, -9, 2, 6, 5, 3] | true |

#### Fuzz (30 runs, `xs`: buf(0..=32, -1000..=1000))
- `sort_and_verify(xs)`
