# std/core/simd

Pure, zero-allocation, Z3-bounds-verified 128-bit SIMD vector operations lowering to WebAssembly
SIMD128 (`0xFD` `v128` instructions), x86-64 SSE2, ARM64 NEON, and LLVM 18+ `<16 x i8>` /
`<2 x i64>` / `<2 x double>` vector IR.

## Permissions
- Only: `pure`

## Limits
- Wasm size: <= 4 KB
- Memory: <= 0 B
- Fuel: <= 50,000
- Overflow: checked

## Guidance
- 128-bit SIMD byte scanning and memchr/equality accelerators (`Only: pure`); automatically lowers to Wasm SIMD128 and native vector instructions.

## Behavior

### `xor_bytes(dst: bytes, a: bytes, b: bytes, n: int) -> unit`

Computes `dst[i] = a[i] ^ b[i]` for `0 <= i < n` using 128-bit (`v128.xor`) 16-byte vector lanes
with a scalar byte tail.

- Given `0 <= n and n <= len(dst) and n <= len(a) and n <= len(b)`
- Returns `len(dst) == old(len(dst))`

#### Case: xors 20 bytes across 16-byte vector lane and 4-byte tail
- `dst`: `"00000000000000000000"`
- `a`: `"AAAAAAAAAAAAAAAAAAAA"`
- `b`: `b"\x01\x02\x03\x04\x05\x06\x07\x08\x09\x0a\x0b\x0c\x0d\x0e\x0f\x10\x01\x02\x03\x04"`
- `n`: `20`
- `after dst`: `"@CBEDGFIHKJMLONQ@CBE"`

### `find_u8(data: bytes, start: int, n: int, needle: int) -> int`

Finds the first byte offset `i` in `[start, start + n)` where `data[i] == (needle & 0xFF)`, or `-1`
if absent, scanning 16 bytes per iteration via `i8x16.splat` + `i8x16.eq` + `i8x16.bitmask` + `ctz`.

- Given `0 <= start and 0 <= n and start + n <= len(data)`
- Returns `result == -1 or (start <= result < start + n)`

| data | start | n | needle | returns |
| --- | --- | --- | --- | --- |
| "0123456789abcdefXYZ" | 0 | 19 | 88 | 16 |
| "0123456789abcdefXYZ" | 0 | 19 | 97 | 10 |
| "0123456789abcdefXYZ" | 5 | 10 | 88 | -1 |
| "0123456789abcdefXYZ" | 12 | 7 | 90 | 18 |
| "" | 0 | 0 | 65 | -1 |

### `add_i64(dst: buf, a: buf, b: buf, n: int) -> unit`

Computes wrapping 64-bit `dst[i] = a[i] + b[i]` for `0 <= i < n` using 2-lane `i64x2.add`.

- Given `0 <= n and n <= len(dst) and n <= len(a) and n <= len(b)`
- Returns `len(dst) == old(len(dst))`

#### Case: adds 5 i64 lanes (2 vectors plus scalar tail)
- `dst`: `[0, 0, 0, 0, 0]`
- `a`: `[10, -20, 300, 4000, 50000]`
- `b`: `[1, 2, -3, 4, 5]`
- `n`: `5`
- `after dst`: `[11, -18, 297, 4004, 50005]`

### `sub_i64(dst: buf, a: buf, b: buf, n: int) -> unit`

Computes wrapping 64-bit `dst[i] = a[i] - b[i]` for `0 <= i < n` using 2-lane `i64x2.sub`.

- Given `0 <= n and n <= len(dst) and n <= len(a) and n <= len(b)`
- Returns `len(dst) == old(len(dst))`

#### Case: subtracts 5 i64 lanes (2 vectors plus scalar tail)
- `dst`: `[0, 0, 0, 0, 0]`
- `a`: `[10, -20, 300, 4000, 50000]`
- `b`: `[1, 2, -3, 4, 5]`
- `n`: `5`
- `after dst`: `[9, -22, 303, 3996, 49995]`

### `sum_i64(a: buf, n: int) -> int`

Computes the wrapping 64-bit sum of `a[0..n)` using 2-lane `i64x2.add` accumulation.

- Given `0 <= n and n <= len(a)`

| a | n | returns |
| --- | --- | --- |
| [] | 0 | 0 |
| [42] | 1 | 42 |
| [10, -20, 300, 4000, 50000] | 5 | 54290 |

### `add_f64(dst: buf, a: buf, b: buf, n: int) -> unit`

Computes element-wise IEEE-754 `f64` addition over 64-bit bit-encoded buffer lanes using `f64x2.add`.

- Given `0 <= n and n <= len(dst) and n <= len(a) and n <= len(b)`
- Returns `len(dst) == old(len(dst))`

#### Case: adds 3 IEEE-754 f64 bit-encoded lanes (1.5+2.0=3.5, 4.0+0.5=4.5, -2.0+5.0=3.0)
- `dst`: `[0, 0, 0]`
- `a`: `[4609434218613702656, 4616189618054758400, -4611686018427387904]`
- `b`: `[4611686018427387904, 4602678819172646912, 4617315517961601024]`
- `n`: `3`
- `after dst`: `[4615063718147915776, 4616752568008179712, 4613937818241073152]`

### `mul_f64(dst: buf, a: buf, b: buf, n: int) -> unit`

Computes element-wise IEEE-754 `f64` multiplication over 64-bit bit-encoded buffer lanes using `f64x2.mul`.

- Given `0 <= n and n <= len(dst) and n <= len(a) and n <= len(b)`
- Returns `len(dst) == old(len(dst))`

#### Case: multiplies 3 IEEE-754 f64 bit-encoded lanes (1.5*2.0=3.0, 4.0*0.5=2.0, -2.0*5.0=-10.0)
- `dst`: `[0, 0, 0]`
- `a`: `[4609434218613702656, 4616189618054758400, -4611686018427387904]`
- `b`: `[4611686018427387904, 4602678819172646912, 4617315517961601024]`
- `n`: `3`
- `after dst`: `[4613937818241073152, 4611686018427387904, -4601552919265804288]`

### `dot_f64(a: buf, b: buf, n: int) -> f64`

Computes the deterministic 2-lane `f64x2` dot product of bit-encoded `f64` buffers `a[0..n)` and
`b[0..n)` (`(acc_even + acc_odd) + tail`), bit-exact across Wasm SIMD128, SSE2, NEON, and LLVM IR.

- Given `0 <= n and n <= len(a) and n <= len(b)`
- Returns `len(a) == old(len(a)) and len(b) == old(len(b))`

### `dot_f64_bits(a: buf, b: buf, n: int) -> int`

Returns the exact IEEE-754 64-bit bit pattern of `dot_f64(a, b, n)` for deterministic integer
comparison and testing.

- Given `0 <= n and n <= len(a) and n <= len(b)`

| a | b | n | returns |
| --- | --- | --- | --- |
| [] | [] | 0 | 0 |
| [4609434218613702656, 4616189618054758400, 4613937818241073152] | [4611686018427387904, 4602678819172646912, 4617315517961601024] | 3 | 4626322717216342016 |
