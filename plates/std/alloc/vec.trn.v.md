# std/alloc/vec

Growable `VecI64` dynamic array backed by linear-memory `buf` with Z3-proved bounds.

## Limits
- Wasm size: <= 5 KB
- Fuel: <= 150,000
- Overflow: checked

## Invariants
- `VecI64`: `0 <= count <= len(data)`

## Behavior

### `vec_new(cap: int) -> VecI64`

Allocates an empty bump-arena `VecI64` with initial capacity `cap` (minimum backing capacity 4).

- Param `cap`: Requested initial element capacity (`>= 0`).
- Given `0 <= cap <= 16384`
- Returns `result.count == 0`

### `vec_new_heap(cap: int) -> VecI64`

Allocates an empty OS-heap-backed `VecI64` (`mem.alloc_buf`) with initial capacity `cap` (minimum backing capacity 4). Growth automatically frees superseded backing buffers via `mem.free_buf`, and `vec_drop` reclaims the final backing buffer to the OS.

- Param `cap`: Requested initial element capacity (`>= 0`).
- Given `0 <= cap <= 16384`
- Returns `result.count == 0`

### `vec_drop(v: VecI64) -> int`

Releases `v`'s OS-heap-backed buffer via `mem.free_buf` (safe no-op on bump-arena vectors) and resets `v` to empty, returning `1` if OS pages were reclaimed or `0` otherwise.

- Returns `v.count == 0 and (result == 0 or result == 1)`

### `vec_len(v: VecI64) -> int`

Returns the current number of stored elements in `v`.

### `vec_get(v: VecI64, idx: int) -> int`

Reads `v[idx]` with statically proved bounds.

- Given `0 <= idx < v.count`

### `vec_set(v: VecI64, idx: int, val_in: int) -> unit`

Writes `val_in` into `v[idx]` in place with statically proved bounds.

- Given `0 <= idx < v.count`

### `vec_push(v: VecI64, item: int) -> int`

Appends `item` to `v` (doubling backing capacity on demand) and returns the new length.

- Given `v.count < 8388608`
- Returns `result == v.count and v.count == old(v.count) + 1`

### `vec_pop(v: VecI64) -> int`

Pops and returns the last element of non-empty `v`.

- Given `v.count > 0`
- Returns `v.count == old(v.count) - 1`

### `vec_sum_demo(n: int) -> int`

Pushes `1..=n` into a growable `VecI64` (triggering capacity doubling) and returns the total sum.

- Given `0 <= n <= 1024`

| n | returns |
| --- | --- |
| 0 | 0 |
| 1 | 1 |
| 10 | 55 |
| 100 | 5050 |

#### Fuzz (30 runs, `n`: int(0..=64))
- `vec_sum_demo(n) == (n * (n + 1)) / 2`
