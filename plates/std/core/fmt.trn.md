# std/core/fmt

Zero-allocation signed decimal and 64-bit hexadecimal formatting into caller-owned `bytes` slices.

## Permissions
- Only: none

## Limits
- Wasm size: <= 2 KB
- Memory: <= 0 B
- Fuel: <= 10,000
- Overflow: checked

## Functions

### `i64_decimal_len(v_in: int) -> int`

Computes the exact ASCII character count required to format `v_in` in signed base-10 (`1..=20`).

#### Contracts
- Returns `1 <= result <= 20`

#### Examples
| v_in | returns |
| --- | --- |
| 0 | 1 |
| 7 | 1 |
| 42 | 2 |
| -42 | 3 |
| 1000000 | 7 |

### `write_i64(dst: bytes, pos_in: int, v_in: int) -> int`

Formats `v_in` as signed ASCII decimal into `dst` starting at `pos_in` and returns the new write cursor.

#### Contracts
- Given `0 <= pos_in <= len(dst)`
- Returns `pos_in <= result <= len(dst)`

### `write_hex64(dst: bytes, pos_in: int, v_in: int) -> int`

Formats `v_in` as 16 lowercase ASCII hexadecimal digits into `dst` starting at `pos_in` and returns the new write cursor.

#### Contracts
- Given `0 <= pos_in <= len(dst)`
- Returns `pos_in <= result <= len(dst)`
