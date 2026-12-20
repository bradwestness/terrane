# runtime/wasm/ops

Pure WebAssembly 1.0 `i32` and `i64` arithmetic, bitwise, comparison, shift, rotate, bit-count,
division/remainder, and sign-extension primitives under exact 64-bit two's-complement bit-vector
semantics (`Overflow: bv`).

All `i32` values are represented canonically in `i64` as zero-extended unsigned 32-bit values in
`0..=4294967295`.

## Limits
- Wasm size: <= 16 KB
- Fuel: <= 100,000
- Overflow: bv

## Behavior

### `mask32(v: int) -> int`

Truncates `v` to its low 32 bits (`v & 0xffffffff`).

| v | returns |
| --- | --- |
| 0 | 0 |
| -1 | 4294967295 |
| 4294967296 | 0 |
| 42 | 42 |

### `sext32(v: int) -> int`

Sign-extends the low 32 bits of `v` to a signed 64-bit integer.

| v | returns |
| --- | --- |
| 0 | 0 |
| 2147483647 | 2147483647 |
| 2147483648 | -2147483648 |
| 4294967295 | -1 |

### `i32_extend8_s(v: int) -> int`

Sign-extends the low 8 bits of `v` as a 32-bit Wasm value (zero-extended in `i64`).

| v | returns |
| --- | --- |
| 127 | 127 |
| 128 | 4294967168 |
| 255 | 4294967295 |

### `i32_extend16_s(v: int) -> int`

Sign-extends the low 16 bits of `v` as a 32-bit Wasm value (zero-extended in `i64`).

| v | returns |
| --- | --- |
| 32767 | 32767 |
| 32768 | 4294934528 |
| 65535 | 4294967295 |

### `i64_extend8_s(v: int) -> int`

Sign-extends the low 8 bits of `v` to a signed 64-bit integer.

| v | returns |
| --- | --- |
| 127 | 127 |
| 128 | -128 |
| 255 | -1 |

### `i64_extend16_s(v: int) -> int`

Sign-extends the low 16 bits of `v` to a signed 64-bit integer.

| v | returns |
| --- | --- |
| 32767 | 32767 |
| 32768 | -32768 |
| 65535 | -1 |

### `i32_clz(v: int) -> int`

Counts leading zero bits in the low 32 bits of `v` (`0..=32`).

| v | returns |
| --- | --- |
| 0 | 32 |
| 1 | 31 |
| 2147483648 | 0 |
| 255 | 24 |

### `i32_ctz(v: int) -> int`

Counts trailing zero bits in the low 32 bits of `v` (`0..=32`).

| v | returns |
| --- | --- |
| 0 | 32 |
| 1 | 0 |
| 8 | 3 |
| 2147483648 | 31 |

### `i32_popcnt(v: int) -> int`

Counts set 1-bits in the low 32 bits of `v` (`0..=32`).

| v | returns |
| --- | --- |
| 0 | 0 |
| 7 | 3 |
| 4294967295 | 32 |
| 2863311530 | 16 |

### `i64_clz(v: int) -> int`

Counts leading zero bits in 64-bit `v` (`0..=64`).

| v | returns |
| --- | --- |
| 0 | 64 |
| 1 | 63 |
| -1 | 0 |
| 256 | 55 |

### `i64_ctz(v: int) -> int`

Counts trailing zero bits in 64-bit `v` (`0..=64`).

| v | returns |
| --- | --- |
| 0 | 64 |
| 1 | 0 |
| 16 | 4 |
| -9223372036854775808 | 63 |

### `i64_popcnt(v: int) -> int`

Counts set 1-bits in 64-bit `v` (`0..=64`).

| v | returns |
| --- | --- |
| 0 | 0 |
| 15 | 4 |
| -1 | 64 |

### `u64_lt(a: int, b: int) -> bool`

Unsigned 64-bit less-than comparison (`(u64)a < (u64)b`).

| a | b | returns |
| --- | --- | --- |
| 0 | 1 | true |
| 1 | 0 | false |
| 1 | -1 | true |
| -1 | 1 | false |
| -2 | -1 | true |

### `u64_div(a: int, b: int) -> int`

Unsigned 64-bit integer quotient (`(u64)a / (u64)b`) for non-zero `b`.

- Given `b != 0`

| a | b | returns |
| --- | --- | --- |
| 100 | 7 | 14 |
| -1 | 2 | 9223372036854775807 |
| -1 | -1 | 1 |
| 0 | 5 | 0 |

### `u64_rem(a: int, b: int) -> int`

Unsigned 64-bit integer remainder (`(u64)a % (u64)b`) for non-zero `b`.

- Given `b != 0`

| a | b | returns |
| --- | --- | --- |
| 100 | 7 | 2 |
| -1 | 2 | 1 |
| -1 | 10 | 5 |

### `eval_i32_unop(op: int, a: int) -> int`

Evaluates unary `i32` Wasm opcodes (`0x45` `eqz`, `0x67` `clz`, `0x68` `ctz`, `0x69` `popcnt`, `0xc0` `extend8_s`, `0xc1` `extend16_s`).

| op | a | returns |
| --- | --- | --- |
| 69 | 0 | 1 |
| 69 | 5 | 0 |
| 103 | 1 | 31 |
| 104 | 8 | 3 |
| 105 | 7 | 3 |
| 192 | 255 | 4294967295 |

### `eval_i64_unop(op: int, a: int) -> int`

Evaluates unary `i64` Wasm opcodes (`0x50` `eqz`, `0x79` `clz`, `0x7a` `ctz`, `0x7b` `popcnt`, `0xc2` `extend8_s`, `0xc3` `extend16_s`, `0xc4` `extend32_s`).

| op | a | returns |
| --- | --- | --- |
| 80 | 0 | 1 |
| 80 | -5 | 0 |
| 121 | 1 | 63 |
| 122 | 16 | 4 |
| 123 | -1 | 64 |
| 196 | 4294967295 | -1 |

### `eval_i32_binop(op: int, a: int, b: int, err: buf) -> int`

Evaluates binary `i32` comparison, arithmetic, bitwise, shift, and rotate opcodes (`0x46..0x4f`, `0x6a..0x78`). Writes trap code `3` (div-by-zero) or `4` (int overflow) to `err[0]` on trapping division.

- Given `len(err) >= 1`

### `eval_i64_binop(op: int, a: int, b: int, err: buf) -> int`

Evaluates binary `i64` comparison, arithmetic, bitwise, shift, and rotate opcodes (`0x51..0x5a`, `0x7c..0x8a`). Writes trap code `3` (div-by-zero) or `4` (int overflow) to `err[0]` on trapping division.

- Given `len(err) >= 1`
