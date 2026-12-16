# ring_math

Pure integer arithmetic primitives with zero side effects and zero linear-memory allocation.

## Permissions
- Only: `pure`

## Limits
- Wasm size: <= 1 KB
- Memory: <= 0 B
- Fuel: <= 500

## Behavior

### `clamp_add(a: int, b: int, max: int) -> int`

Adds two non-negative integers `a` and `b` and clamps the sum to `max` without overflow.

- Param `a`: First non-negative addend (`0..=max`).
- Param `b`: Second non-negative addend (`0..=max`).
- Param `max`: Positive inclusive upper bound.

- Given `0 <= a <= max`
- Given `0 <= b <= max`
- Given `max > 0`
- Returns `0 <= result <= max`

| a | b | max | returns |
| --- | --- | --- | --- |
| 7 | 8 | 10 | 10 |
| 3 | 4 | 10 | 7 |

#### Fuzz (50 runs, `n`: int(0..=100))
- `clamp_add(n, n, 100) == if n + n > 100 { 100 } else { n + n }`

### `abs_i64(x: int) -> int`

Returns the non-negative absolute value of a 64-bit integer.

- Param `x`: Signed 64-bit integer input.

- Returns `result >= 0 and (result == x or result == -x)`

| x | returns |
| --- | --- |
| -42 | 42 |
| 0 | 0 |

#### Fuzz (50 runs, `x`: int(-1000..=1000))
- `abs_i64(x) == if x < 0 { -x } else { x }`

### `safe_div(num: int, den: int) -> int`

Performs Euclidean/truncating integer division guaranteed free of divide-by-zero traps by Z3.

- Param `num`: Signed integer dividend.
- Param `den`: Strictly positive divisor (`den > 0`).

- Given `den > 0`
- Returns `result * den + num % den == num`

| num | den | returns |
| --- | --- | --- |
| 17 | 5 | 3 |
