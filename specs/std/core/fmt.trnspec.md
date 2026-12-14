# std/core/fmt

Zero-allocation signed decimal and 64-bit hexadecimal formatting into caller-owned `bytes` slices.

## Permissions
- Only: none

## Limits
- Wasm size: <= 2 KB
- Memory: <= 0 B
- Fuel: <= 10,000

## `i64_decimal_len(v_in: int) -> int`
- Returns `1 <= result <= 20`

### Examples
| v_in | returns |
| --- | --- |
| 0 | 1 |
| 7 | 1 |
| 42 | 2 |
| -42 | 3 |
| 1000000 | 7 |

## `write_i64(dst: bytes, pos_in: int, v_in: int) -> int`
- Given `0 <= pos_in <= len(dst)`
- Returns `pos_in <= result <= len(dst)`

## `write_hex64(dst: bytes, pos_in: int, v_in: int) -> int`
- Given `0 <= pos_in <= len(dst)`
- Returns `pos_in <= result <= len(dst)`
