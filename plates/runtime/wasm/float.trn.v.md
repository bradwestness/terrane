# runtime/wasm/float

Pure, bit-exact IEEE-754 binary32 (`f32`) and binary64 (`f64`) software floating-point arithmetic,
comparisons, rounding (`ceil`, `floor`, `trunc`, `nearest`), square root, `min`/`max`/`copysign`,
and integer/float conversions (including `0xfc 0..7` saturating truncations) under exact 64-bit
two's-complement bit-vector semantics (`Overflow: bv`).

All `f32` values are stored as their zero-extended 32-bit IEEE-754 bit patterns (`0..=4294967295`),
and all `f64` values are stored as their 64-bit IEEE-754 bit patterns in `i64`.

## Limits
- Wasm size: <= 48 KB
- Fuel: <= 500,000
- Overflow: bv

## Behavior

### `f32_to_f64(a: int) -> int`

Promotes an IEEE-754 binary32 bit pattern (`f32`) to an exact IEEE-754 binary64 bit pattern (`f64`).

| a | returns |
| --- | --- |
| 0 | 0 |
| 1065353216 | 4607182418800017408 |
| 3212836864 | -4616189618054758400 |
| 1069547520 | 4609434218613702656 |
| 2139095040 | 9218868437227405312 |

### `f64_to_f32(a: int) -> int`

Demotes an IEEE-754 binary64 bit pattern (`f64`) to an IEEE-754 binary32 bit pattern (`f32`)
using round-to-nearest ties-to-even.

| a | returns |
| --- | --- |
| 0 | 0 |
| 4607182418800017408 | 1065353216 |
| -4616189618054758400 | 3212836864 |
| 4609434218613702656 | 1069547520 |
| 9218868437227405312 | 2139095040 |

### `f64_add(a: int, b: int) -> int`

IEEE-754 binary64 addition (`a + b`) with round-to-nearest ties-to-even.

| a | b | returns |
| --- | --- | --- |
| 4609434218613702656 | 4612248968380809216 | 4615626668101337088 |
| 4607182418800017408 | -4616189618054758400 | 0 |
| 0 | 4614256656552045848 | 4614256656552045848 |

### `f64_mul(a: int, b: int) -> int`

IEEE-754 binary64 multiplication (`a * b`) with round-to-nearest ties-to-even.

| a | b | returns |
| --- | --- | --- |
| 4613937818241073152 | 4616189618054758400 | 4622945017495814144 |
| -4611686018427387904 | 4613937818241073152 | -4604930618986332160 |
| 0 | 4613937818241073152 | 0 |

### `f64_div(a: int, b: int) -> int`

IEEE-754 binary64 division (`a / b`) with round-to-nearest ties-to-even.

| a | b | returns |
| --- | --- | --- |
| 4621819117588971520 | 4616189618054758400 | 4612811918334230528 |
| 4607182418800017408 | 0 | 9218868437227405312 |

### `f64_sqrt(a: int) -> int`

IEEE-754 binary64 square root (`sqrt(a)`) with round-to-nearest ties-to-even.

| a | returns |
| --- | --- |
| 4621256167635550208 | 4613937818241073152 |
| 4611686018427387904 | 4609047870845172685 |
| 0 | 0 |

### `eval_f32_unop(op: int, a: int) -> int`

Evaluates unary `f32` Wasm opcodes (`0x8b..0x91`: `abs`, `neg`, `ceil`, `floor`, `trunc`, `nearest`, `sqrt`).

| op | a | returns |
| --- | --- | --- |
| 139 | 3212836864 | 1065353216 |
| 140 | 1065353216 | 3212836864 |
| 145 | 1091567616 | 1077936128 |

### `eval_f64_unop(op: int, a: int) -> int`

Evaluates unary `f64` Wasm opcodes (`0x99..0x9f`: `abs`, `neg`, `ceil`, `floor`, `trunc`, `nearest`, `sqrt`).

| op | a | returns |
| --- | --- | --- |
| 153 | -4616189618054758400 | 4607182418800017408 |
| 154 | 4607182418800017408 | -4616189618054758400 |
| 159 | 4621256167635550208 | 4613937818241073152 |

### `eval_f32_binop(op: int, a: int, b: int) -> int`

Evaluates binary `f32` comparison (`0x5b..0x60`) and arithmetic (`0x92..0x98`) Wasm opcodes.

| op | a | b | returns |
| --- | --- | --- | --- |
| 91 | 0 | 2147483648 | 1 |
| 146 | 1069547520 | 1074790400 | 1081081856 |
| 148 | 1077936128 | 1082130432 | 1094713344 |

### `eval_f64_binop(op: int, a: int, b: int) -> int`

Evaluates binary `f64` comparison (`0x61..0x66`) and arithmetic (`0xa0..0xa6`) Wasm opcodes.

| op | a | b | returns |
| --- | --- | --- | --- |
| 97 | 0 | -9223372036854775808 | 1 |
| 160 | 4609434218613702656 | 4612248968380809216 | 4615626668101337088 |
| 162 | 4613937818241073152 | 4616189618054758400 | 4622945017495814144 |

### `eval_float_conv(op: int, a: int, err: buf) -> int`

Evaluates Wasm float/int conversion and reinterpretation opcodes (`0xa8..0xbf`). Sets `err[0] = 4`
on trapping `trunc` of NaN or out-of-range inputs.

- Given `len(err) >= 1`

### `eval_trunc_sat(sub_op: int, a: int) -> int`

Evaluates Wasm `0xfc 0..7` saturating float-to-int truncation opcodes (`i32/i64.trunc_sat_f32/f64_{s,u}`).

| sub_op | a | returns |
| --- | --- | --- |
| 0 | 2143289344 | 0 |
| 0 | 1082654720 | 4 |
| 6 | 4622945017495814144 | 12 |
