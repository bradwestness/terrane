# std/core/fmt

Zero-allocation signed/unsigned decimal and 64-bit hexadecimal formatting into caller-owned `bytes` slices.

## Limits
- Wasm size: <= 2 KB
- Fuel: <= 10,000
- Overflow: checked

## Guidance
- Zero-allocation decimal and hexadecimal integer formatting directly into caller-owned byte buffers; use on hot paths instead of allocating temporary strings via `std/text/str::format_i64`.

## Behavior

### `i64_decimal_len(v_in: int) -> int`

Computes the exact ASCII character count required to format `v_in` in signed base-10 (`1..=20`).

- Returns `1 <= result <= 20`

| v_in | returns |
| --- | --- |
| 0 | 1 |
| 7 | 1 |
| 42 | 2 |
| -42 | 3 |
| 1000000 | 7 |

### `write_i64(dst: bytes, pos_in: int, v_in: int) -> int`

Formats `v_in` as signed ASCII decimal into `dst` starting at `pos_in` and returns the new write cursor.

- Given `0 <= pos_in <= len(dst)`
- Returns `pos_in <= result <= len(dst)`

### `u64_decimal_len(v_in: int) -> int`

Computes the exact ASCII character count required to format the unsigned 64-bit bit-pattern `v_in` in base 10 (`1..=20`).

- Returns `1 <= result <= 20`

| v_in | returns |
| --- | --- |
| 0 | 1 |
| 42 | 2 |
| 9223372036854775807 | 19 |
| -9223372036854775808 | 19 |
| -1 | 20 |

### `write_u64(dst: bytes, pos_in: int, v_in: int) -> int`

Formats the unsigned 64-bit bit-pattern `v_in` as ASCII decimal into `dst` starting at `pos_in`, clamped to `len(dst)`, and returns the new write cursor.

- Given `0 <= pos_in <= len(dst)`
- Returns `pos_in <= result <= len(dst)`

### `write_hex64(dst: bytes, pos_in: int, v_in: int) -> int`

Formats `v_in` as 16 lowercase ASCII hexadecimal digits into `dst` starting at `pos_in` and returns the new write cursor.

- Given `0 <= pos_in <= len(dst)`
- Returns `pos_in <= result <= len(dst)`
