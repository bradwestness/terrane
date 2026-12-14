# std/alloc/vec

Growable `VecI64` dynamic array backed by linear-memory `buf` with Z3-proved bounds.

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 3 KB
- Memory: <= 256 KB
- Fuel: <= 50,000

## Functions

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
