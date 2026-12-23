# std/core/tests/simd_suite

Native & Wasm SIMD128 test suite exercising all 8 `std/core/simd` operations across 0-length,
scalar-tail, exact-vector, and multi-vector sizes.

## Permissions
- Only: `alloc`

## Dependencies
- `std` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Fuel: <= 500,000
- Overflow: checked

## Tests

### `test_simd_bytes_and_find() -> bool`

Tests `std/core/simd::xor_bytes` and `std/core/simd::find_u8` across 0, 1, 15, 16, 17, 32, and 37 bytes.

### `test_simd_i64_and_f64_vectors() -> bool`

Tests `add_i64`, `sub_i64`, `sum_i64`, `add_f64`, `mul_f64`, and `dot_f64` across multi-vector and odd-tail buffers.
