# std/math/tests/math_suite

Native test suite verifying `std/math/float` (all 23 `f64` intrinsics, IEEE-754 `NaN`/`Inf`
semantics, and double-precision transcendentals) and `std/math/decimal` (exact base-10 arithmetic,
128-bit multi-limb multiply/divide, banker's rounding, overflow/div-by-zero rejection, and
`parse_f64`/`format_f64`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/math` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 512 KB
- Fuel: <= 750,000
- Overflow: checked

## Tests

### `test_f64_intrinsics_and_nan() -> bool`

Verifies hardware `f64` arithmetic, rounding (`ffloor`, `fceil`, `ftrunc`, `fnearest`), conversions, bit casts, and IEEE-754 `NaN`/`Inf` comparison rules.

### `test_f64_transcendentals() -> bool`

Verifies `exp`, `ln`, `log2`, `log10`, `pow`, `sin`, `cos`, `tan`, `atan`, `atan2`, and `hypot` against known mathematical identities within `1e-12`.

### `test_decimal_exact_and_rounding() -> bool`

Verifies exact `0.1 + 0.2 == 0.3`, `dec_parse`/`dec_format`/`dec_normalize`, all five rounding modes (including banker's rounding `2.5 -> 2`, `3.5 -> 4`), multi-limb `dec_mul`, exact `dec_div`, and checked overflow/div-by-zero rejection.

### `test_f64_parse_and_format() -> bool`

Verifies `parse_f64` (decimal, scientific notation, `inf`, `-inf`, `NaN`) and `format_f64` round-tripping.

### `decimal_invoice_total(subtotal_s: bytes, tax_rate_s: bytes) -> bytes`

Computes exact financial invoice total `subtotal * (1 + tax_rate)` rounded to 2 decimal places via banker's rounding (`ROUND_HALF_EVEN`).

| subtotal_s | tax_rate_s | returns |
| --- | --- | --- |
| "19.99" | "0.0825" | "21.64" |
| "100.00" | "0.075" | "107.50" |
| "123456789.12" | "0.05" | "129629628.58" |
