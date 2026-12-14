# std/alloc/result

Hardened tagged sum types (`OptionI64` and `ResultI64`) with exhaustive `match` combinators and checked arithmetic.

## Permissions
- Only: `alloc`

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
| 100 | 0 | Err(1) |
| -9223372036854775808 | -1 | Err(2) |
| -15 | 3 | Ok(-5) |

## `checked_div_or_neg_err(a: int, b: int) -> int`

### Examples
| a | b | returns |
|---|---|---|
| 42 | 6 | 7 |
| 100 | 0 | -1 |
| -9223372036854775808 | -1 | -2 |
| -15 | 3 | -5 |
