# std/alloc/result

Hardened tagged sum types (`OptionI64` and `ResultI64`) with exhaustive `match` combinators and checked arithmetic.

## Permissions
- Only: `alloc`

## Constants
- `I64_MIN = -9223372036854775808`
- `ERR_DIV_ZERO = 1`
- `ERR_OVERFLOW = 2`

## Limits
- Wasm size: <= 2 KB
- Memory: <= 4 KB
- Fuel: <= 20,000

## `checked_div(a: int, b: int) -> ResultI64`
- Returns: `b == 0 => is(result, Err)`

### Examples
| a | b | returns |
| --- | --- | --- |
| 42 | 6 | Ok(7) |
| 100 | 0 | Err(ERR_DIV_ZERO) |
| I64_MIN | -1 | Err(ERR_OVERFLOW) |
| -15 | 3 | Ok(-5) |

## `checked_div_or_neg_err(a: int, b: int) -> int`

### Examples
| a | b | returns |
|---|---|---|
| 42 | 6 | 7 |
| 100 | 0 | -1 |
| I64_MIN | -1 | -2 |
| -15 | 3 | -5 |
