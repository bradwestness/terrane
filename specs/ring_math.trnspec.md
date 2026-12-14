# ring_math

Pure integer arithmetic primitives with zero side effects and zero linear-memory allocation.

## Permissions
- Only: none

## Limits
- Wasm size: <= 1 KB
- Memory: <= 0 B
- Fuel: <= 500

## `clamp_add(a: int, b: int, max: int) -> int`
- Given `0 <= a <= max`
- Given `0 <= b <= max`
- Given `max > 0`
- Returns `0 <= result <= max`

### Examples
| a | b | max | returns |
| --- | --- | --- | --- |
| 7 | 8 | 10 | 10 |
| 3 | 4 | 10 | 7 |

### Fuzz (50 runs, `n` in `0..=100`)
- `clamp_add(n, n, 100)` == `if n + n > 100 { 100 } else { n + n }`

## `abs_i64(x: int) -> int`
- Returns `result >= 0 && (result == x || result == -x)`

### Examples
| x | returns |
| --- | --- |
| -42 | 42 |
| 0 | 0 |

### Fuzz (50 runs, `x` from -1000 to 1000)
- `abs_i64(x)` == `if x < 0 { -x } else { x }`

## `safe_div(num: int, den: int) -> int`
- Given `den > 0`
- Returns `result * den + num % den == num`

### Examples
| num | den | returns |
| --- | --- | --- |
| 17 | 5 | 3 |
