# std/math/decimal

Exact base-10 fixed-point `Decimal` arithmetic (`mantissa * 10^(-scale)`, `0 <= scale <= 18`) with
Z3-verified invariants, checked overflow detection, exact multi-limb multiplication and division,
all five IEEE/financial rounding modes (including banker's rounding `ROUND_HALF_EVEN`), plus
exact `parse_f64` and `format_f64` string conversions.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/math` (allow: `alloc`)

## Limits
- Wasm size: <= 24 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked

## Constants
- `MAX_SCALE = 18`
- `ROUND_HALF_EVEN = 0`
- `ROUND_HALF_UP = 1`
- `ROUND_TRUNC = 2`
- `ROUND_FLOOR = 3`
- `ROUND_CEIL = 4`

## Invariants
- `Decimal`: `scale >= 0 and scale <= 18`

## Guidance
- Exact base-10 fixed/decimal arithmetic (`Only: alloc`); always prefer over binary `f64` for currency, ledger, tax, and financial calculations.

## Behavior

### `dec_invalid() -> Decimal`
Returns an invalid `Decimal` sentinel (`ok = false`).

### `dec_zero() -> Decimal`
Returns exact decimal `0` (`ok = true, mantissa = 0, scale = 0`).

### `dec_new(mantissa: int, scale: int) -> Decimal`
Constructs a `Decimal` from `mantissa * 10^(-scale)`; returns `dec_invalid()` if `scale < 0`, `scale > 18`, or `mantissa == i64::MIN`.

### `dec_from_i64(n: int) -> Decimal`
Constructs an exact integer `Decimal` with `scale = 0` (returns `dec_invalid()` for `i64::MIN`).

### `dec_parse(s: bytes) -> Decimal`
Parses a UTF-8 decimal string (optional leading `+`/`-`, ASCII digits, optional `.fraction`, optional surrounding whitespace) into an exact `Decimal`; returns `dec_invalid()` on syntax error, `scale > 18`, or overflow.

### `dec_format(d: Decimal) -> bytes`
Formats a valid `Decimal` to exact canonical decimal text (e.g. `12345` scale 2 -> `"123.45"`, `-5` scale 2 -> `"-0.05"`), or `""` when `!d.ok`.

### `dec_normalize(d: Decimal) -> Decimal`
Strips trailing fractional zeros (`0.00` -> `0`, `12.300` -> `12.3`) while preserving exact value.

### `dec_rescale(d: Decimal, new_scale: int, mode: int) -> Decimal`
Rescales `d` to `new_scale` (`0..18`), multiplying by `10^(new_scale - d.scale)` (checked) or rounding with `mode` (`ROUND_HALF_EVEN`, `ROUND_HALF_UP`, `ROUND_TRUNC`, `ROUND_FLOOR`, `ROUND_CEIL`).

### `dec_add(a: Decimal, b: Decimal) -> Decimal`
Exact checked decimal addition; aligns scales and returns `dec_invalid()` on overflow.

### `dec_sub(a: Decimal, b: Decimal) -> Decimal`
Exact checked decimal subtraction; aligns scales and returns `dec_invalid()` on overflow.

### `dec_mul(a: Decimal, b: Decimal) -> Decimal`
Exact multi-limb base-`10^9` decimal multiplication with banker's rounding when `a.scale + b.scale > 18` or when fractional digits must be reduced to fit `i64`; returns `dec_invalid()` on integer overflow.

### `dec_div(a: Decimal, b: Decimal, out_scale: int, mode: int) -> Decimal`
Exact decimal division computing `a / b` rounded to `out_scale` (`0..18`) using `mode`; rejects division by zero (`b.mantissa == 0`) or overflow by returning `dec_invalid()`.

### `dec_cmp(a: Decimal, b: Decimal) -> int`
Compares two valid `Decimal` values, returning `-1` (`a < b`), `0` (`a == b`), or `1` (`a > b`).

- Returns `result >= -1 and result <= 1`

### `dec_eq(a: Decimal, b: Decimal) -> bool`
Returns `true` iff both `a` and `b` are valid and numerically equal (regardless of trailing zeros).

### `dec_lt(a: Decimal, b: Decimal) -> bool`
Returns `true` iff both `a` and `b` are valid and `a < b`.

### `dec_le(a: Decimal, b: Decimal) -> bool`
Returns `true` iff both `a` and `b` are valid and `a <= b`.

### `dec_gt(a: Decimal, b: Decimal) -> bool`
Returns `true` iff both `a` and `b` are valid and `a > b`.

### `dec_ge(a: Decimal, b: Decimal) -> bool`
Returns `true` iff both `a` and `b` are valid and `a >= b`.

### `dec_abs(d: Decimal) -> Decimal`
Returns `|d|` preserving validity and scale.

### `dec_neg(d: Decimal) -> Decimal`
Returns `-d` preserving validity and scale.

### `dec_is_zero(d: Decimal) -> bool`
Returns `true` iff `d.ok` and `d.mantissa == 0`.

### `dec_is_neg(d: Decimal) -> bool`
Returns `true` iff `d.ok` and `d.mantissa < 0`.

### `dec_to_f64(d: Decimal) -> f64`
Converts a `Decimal` to IEEE-754 `f64` (returns `NaN` if `!d.ok`).

### `dec_from_f64(x: f64, scale: int) -> Decimal`
Converts a finite `f64` to a `Decimal` rounded to `scale` (`0..18`) decimal places; returns `dec_invalid()` for `NaN`, `Inf`, out-of-range `scale`, or overflow.

### `parse_f64(s: bytes) -> f64`
Parses a UTF-8 decimal or scientific-notation string (e.g. `"-3.14"`, `"1.5e-4"`, `"inf"`, `"-inf"`, `"NaN"`) into an exact 0-ULP IEEE-754 `f64`, returning `NaN` on invalid input.

### `format_f64(x: f64, decimals: int) -> bytes`
Formats `x` to fixed decimal places (`0 <= decimals <= 15`) with nearest rounding, returning `"NaN"`, `"inf"`, or `"-inf"` for non-finite values.
