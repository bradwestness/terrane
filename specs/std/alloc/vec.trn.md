# std/alloc/vec

Growable `VecI64` dynamic array backed by linear-memory `buf` with Z3-proved bounds.

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 3 KB
- Memory: <= 256 KB
- Fuel: <= 150,000
- Overflow: checked

## Functions

### `vec_new(cap: int) -> VecI64`

Allocates an empty `VecI64` with initial capacity `cap` (minimum backing capacity 4).

- Param `cap`: Requested initial element capacity (`>= 0`).

#### Contracts
- Given `0 <= cap <= 16384`
- Returns `result.count == 0 && len(result.data) >= 0`

### `vec_len(v: VecI64) -> int`

Returns the current number of stored elements in `v`.

### `vec_get(v: VecI64, idx: int) -> int`

Reads `v[idx]` with statically proved bounds.

#### Contracts
- Given `0 <= idx < v.count && v.count <= len(v.data)`

### `vec_set(v: VecI64, idx: int, val_in: int) -> unit`

Writes `val_in` into `v[idx]` in place with statically proved bounds.

#### Contracts
- Given `0 <= idx < v.count && v.count <= len(v.data)`

### `vec_push(v: VecI64, item: int) -> int`

Appends `item` to `v` (doubling backing capacity on demand) and returns the new length.

#### Contracts
- Given `0 <= v.count <= len(v.data) && v.count < 8388608`
- Returns `result == v.count`

### `vec_pop(v: VecI64) -> int`

Pops and returns the last element of non-empty `v`.

#### Contracts
- Given `v.count > 0 && v.count <= len(v.data)`

### `vec_sum_demo(n: int) -> int`

Pushes `1..=n` into a growable `VecI64` (triggering capacity doubling) and returns the total sum.

#### Contracts
- Given `0 <= n <= 1024`

#### Examples
| n | returns |
| --- | --- |
| 0 | 0 |
| 1 | 1 |
| 10 | 55 |
| 100 | 5050 |

#### Property (30 runs, `n` in `0..=64`)
- `vec_sum_demo(n)` == `(n * (n + 1)) / 2`
