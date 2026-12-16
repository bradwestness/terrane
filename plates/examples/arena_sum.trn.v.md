# arena_sum

Allocates a linear-memory arena buffer of `n` elements, fills `1..=n`, and returns the total sum.

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 1 KB
- Memory: <= 8 KB
- Fuel: <= 60,000

## Behavior

### `fill_and_sum(n: int) -> int`

Allocates an `n`-element arena buffer, populates `1..=n`, and returns their arithmetic sum.

- Param `n`: Number of elements to allocate and sum (`0..=1024`).

- Given `0 <= n <= 1024`
- Returns `result >= 0`

| n | returns |
| --- | --- |
| 0 | 0 |
| 10 | 55 |

#### Fuzz (25 runs, `n`: int(0..=1024))
- `fill_and_sum(n) == n * (n + 1) / 2`
