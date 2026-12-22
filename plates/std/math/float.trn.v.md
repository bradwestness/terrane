# std/math/float

Pure, zero-allocation IEEE-754 binary64 (`f64`) math constants, classification helpers, hardware
intrinsics wrappers, and double-precision transcendentals (`exp`, `ln`, `log2`, `log10`, `pow`,
`sin`, `cos`, `tan`, `atan`, `atan2`, `hypot`).

## Permissions
- Only: `pure`

## Limits
- Wasm size: <= 16 KB
- Memory: <= 0 B
- Fuel: <= 200,000
- Overflow: checked

## Behavior

### `pi() -> f64`
Returns the mathematical constant pi (`3.141592653589793`).

### `tau() -> f64`
Returns `2 * pi` (`6.283185307179586`).

### `euler_e() -> f64`
Returns Euler's number `e` (`2.718281828459045`).

### `ln2() -> f64`
Returns `ln(2)` (`0.6931471805599453`).

### `ln10() -> f64`
Returns `ln(10)` (`2.302585092994046`).

### `sqrt2() -> f64`
Returns `sqrt(2)` (`1.4142135623730951`).

### `frac_pi_2() -> f64`
Returns `pi / 2` (`1.5707963267948966`).

### `frac_pi_4() -> f64`
Returns `pi / 4` (`0.7853981633974483`).

### `nan() -> f64`
Returns a quiet IEEE-754 `NaN`.

### `inf() -> f64`
Returns positive IEEE-754 infinity (`+Inf`).

### `neg_inf() -> f64`
Returns negative IEEE-754 infinity (`-Inf`).

### `to_bits(x: f64) -> int`
Reinterprets the 64-bit IEEE-754 representation of `x` as an `i64`.

### `from_bits(bits: int) -> f64`
Reinterprets a 64-bit IEEE-754 bit pattern as an `f64`.

### `from_i64(n: int) -> f64`
Converts signed 64-bit integer `n` to `f64`.

### `to_i64(x: f64) -> int`
Truncates `x` toward zero to signed `i64`.

### `is_nan(x: f64) -> bool`
Returns `true` iff `x` is IEEE-754 `NaN`.

### `is_inf(x: f64) -> bool`
Returns `true` iff `x` is `+Inf` or `-Inf`.

### `is_finite(x: f64) -> bool`
Returns `true` iff `x` is neither `NaN` nor infinite.

### `abs(x: f64) -> f64`
Returns the absolute value `|x|`.

### `neg(x: f64) -> f64`
Returns `-x` with IEEE-754 sign bit flipped.

### `sqrt(x: f64) -> f64`
Returns the hardware IEEE-754 square root of `x`.

### `floor(x: f64) -> f64`
Returns the largest integer value `<= x`.

### `ceil(x: f64) -> f64`
Returns the smallest integer value `>= x`.

### `trunc(x: f64) -> f64`
Returns the integer part of `x`, truncated toward zero.

### `round(x: f64) -> f64`
Returns `x` rounded to the nearest integer (ties to even, IEEE-754 `fnearest`).

### `min(a: f64, b: f64) -> f64`
Returns the minimum of `a` and `b`.

### `max(a: f64, b: f64) -> f64`
Returns the maximum of `a` and `b`.

### `clamp(x: f64, lo: f64, hi: f64) -> f64`
Clamps `x` into `[lo, hi]`.

### `signum(x: f64) -> f64`
Returns `1.0` for positive/non-negative finite values, `-1.0` for negative values, or `NaN` for `NaN`.

### `copysign(mag: f64, sgn: f64) -> f64`
Returns a float with the magnitude of `mag` and the sign bit of `sgn`.

### `lerp(a: f64, b: f64, t: f64) -> f64`
Computes linear interpolation `a + (b - a) * t`.

### `hypot(x: f64, y: f64) -> f64`
Computes `sqrt(x^2 + y^2)` without intermediate overflow or underflow.

### `approx_eq(a: f64, b: f64, eps: f64) -> bool`
Returns `true` iff `|a - b| <= eps` (and neither operand is `NaN`).

### `ldexp2(x: f64, k: int) -> f64`
Computes `x * 2^k` by exact IEEE-754 binary exponent scaling.

### `exp(x: f64) -> f64`
Computes `e^x` to double precision via `ln(2)` range reduction and a 12-term Horner polynomial.

### `ln(x: f64) -> f64`
Computes the natural logarithm `ln(x)` via IEEE-754 exponent/mantissa extraction and hyperbolic series.

### `log2(x: f64) -> f64`
Computes base-2 logarithm `log2(x)`.

### `log10(x: f64) -> f64`
Computes base-10 logarithm `log10(x)`.

### `pow(base: f64, exp_v: f64) -> f64`
Computes `base ^ exp_v`, using exact binary exponentiation for small integer exponents and `exp(exp_v * ln(base))` otherwise.

### `sin(x: f64) -> f64`
Computes `sin(x)` (radians) via `pi/2` quadrant reduction and minimax/Taylor polynomials.

### `cos(x: f64) -> f64`
Computes `cos(x)` (radians) via `pi/2` quadrant reduction and minimax/Taylor polynomials.

### `tan(x: f64) -> f64`
Computes `tan(x) = sin(x) / cos(x)`.

### `atan(x: f64) -> f64`
Computes the principal arctangent `atan(x)` in `[-pi/2, pi/2]`.

### `atan2(y: f64, x: f64) -> f64`
Computes the 4-quadrant arctangent `atan2(y, x)` in `[-pi, pi]`.
