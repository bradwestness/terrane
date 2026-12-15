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
- Overflow: checked

## Functions

### `some(v: int) -> OptionI64`

Wraps `v` in `OptionI64::Some(v)`.

#### Contracts
- Returns `is(result, Some)`

### `none() -> OptionI64`

Constructs an empty `OptionI64::None`.

#### Contracts
- Returns `is(result, None)`

### `option_is_some(opt: OptionI64) -> bool`

Returns `true` if `opt` is `Some(_)`.

#### Contracts
- Returns `result == is(opt, Some)`

### `option_unwrap_or(opt: OptionI64, fallback: int) -> int`

Unwraps `Some(v)` to `v`, or returns `fallback` when `opt` is `None`.

### `ok(v: int) -> ResultI64`

Wraps `v` in `ResultI64::Ok(v)`.

#### Contracts
- Returns `is(result, Ok)`

### `err(code: int) -> ResultI64`

Wraps `code` in `ResultI64::Err(code)`.

#### Contracts
- Returns `is(result, Err)`

### `result_is_ok(res: ResultI64) -> bool`

Returns `true` if `res` is `Ok(_)`.

#### Contracts
- Returns `result == is(res, Ok)`

### `result_unwrap_or(res: ResultI64, fallback: int) -> int`

Unwraps `Ok(v)` to `v`, or returns `fallback` when `res` is `Err(_)`.

### `result_err_or(res: ResultI64, fallback: int) -> int`

Extracts `Err(code)` as `code`, or returns `fallback` when `res` is `Ok(_)`.

### `checked_div(a: int, b: int) -> ResultI64`

Performs checked signed 64-bit division, returning `Ok(a / b)` or `Err(ERR_DIV_ZERO)` / `Err(ERR_OVERFLOW)` without trapping.

#### Contracts
- Returns: `b == 0 => is(result, Err)`

#### Examples
| a | b | returns |
| --- | --- | --- |
| 42 | 6 | Ok(7) |
| 100 | 0 | Err(ERR_DIV_ZERO) |
| I64_MIN | -1 | Err(ERR_OVERFLOW) |
| -15 | 3 | Ok(-5) |

#### Property (40 runs, `a` in `-1000..=1000`, `b` in `1..=100`)
- `result_is_ok(checked_div(a, b))` == `true`

### `checked_div_or_neg_err(a: int, b: int) -> int`

Calls `checked_div(a, b)` and unwraps `Ok(v)` to `v` or maps `Err(code)` to `-code`.

#### Examples
| a | b | returns |
|---|---|---|
| 42 | 6 | 7 |
| 100 | 0 | -1 |
| I64_MIN | -1 | -2 |
| -15 | 3 | -5 |
