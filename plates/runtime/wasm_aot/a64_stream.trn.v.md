# runtime/wasm_aot/a64_stream

Direct streaming WebAssembly-to-AArch64 machine-code compiler targeting both Linux ARM64 ELF64
and Apple Silicon ARM64 Mach-O via `native/common/grow_code`. Compiles every defined Wasm
function directly from bytecode into growable native AArch64 machine code with pinned
callee-saved linear-memory and hot-local registers (`x19 = rt`, `x20 = mem_base`, `x21 = mem_len`,
`x22..x25 = l0..l3`), inline bounds-checked native loads/stores, compile-time virtual operand
stack (`VStack`, including direct `s0`/`d0` FP accumulator tracking `AVS_FACC` to avoid GPR
round-trips across chained FP expressions), immediate-operand ALU fast paths, native ARM64 FP
(`s`/`d`) hardware IEEE-754 `f32`/`f64` lowering for all 70 WebAssembly 1.0 + saturating
truncation opcodes (zero software float calls), direct ±128 MiB `b`/`bl`/`cbz` structured
control flow, parametric AArch64 ISA bit-encoders, and zero heap allocations per call.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `runtime/wasm` (allow: `alloc`)
- `native/common` (allow: `alloc`)

## Limits
- Wasm size: <= 128 KB
- Fuel: <= 500,000,000
- Overflow: checked

## Behavior

### `a64_enc_mul(sf: int, o0: int, rm: int, ra: int, rn: int, rd: int) -> int`

Encodes an AArch64 3-source multiply-add/sub instruction (`MADD`/`MSUB`/`MUL`).

| sf | o0 | rm | ra | rn | rd | returns |
| --- | --- | --- | --- | --- | --- | --- |
| 0 | 0 | 1 | 31 | 0 | 0 | 0x1b017c00 |
| 1 | 0 | 1 | 31 | 0 | 0 | 0x9b017c00 |
| 0 | 1 | 1 | 0 | 2 | 0 | 0x1b018040 |
| 1 | 1 | 1 | 0 | 2 | 0 | 0x9b018040 |

### `a64_enc_dp2(sf: int, opc_base: int, rm: int, rn: int, rd: int) -> int`

Encodes an AArch64 2-source data-processing register instruction (`ADD`, `SUB`, `AND`, `ORR`,
`EOR`, `SUBS`, `UDIV`, `SDIV`, `LSLV`, `LSRV`, `ASRV`, `RORV`).

| sf | opc_base | rm | rn | rd | returns |
| --- | --- | --- | --- | --- | --- |
| 1 | 0x0b000000 | 1 | 0 | 0 | 0x8b010000 |
| 0 | 0x4b000000 | 1 | 0 | 0 | 0x4b010000 |
| 1 | 0x1ac00c00 | 1 | 0 | 2 | 0x9ac10c02 |
| 0 | 0x6b000000 | 10 | 11 | 31 | 0x6b0a017f |
| 0 | 0x2a000000 | 1 | 31 | 1 | 0x2a0103e1 |
| 1 | 0x4b000000 | 1 | 31 | 1 | 0xcb0103e1 |

### `a64_enc_cset(rd: int, cond: int) -> int`

Encodes `CSET xRd, cond` (`CSINC xRd, xzr, xzr, invert(cond)`).

| rd | cond | returns |
| --- | --- | --- |
| 0 | 0 | 0x9a9f17e0 |
| 0 | 1 | 0x9a9f07e0 |
| 0 | 11 | 0x9a9fa7e0 |
| 0 | 3 | 0x9a9f27e0 |
| 0 | 12 | 0x9a9fd7e0 |
| 0 | 8 | 0x9a9f97e0 |
| 10 | 1 | 0x9a9f07ea |

### `a64_enc_cbz(sf: int, is_nz: int, imm_insns: int, rt: int) -> int`

Encodes `CBZ` (`is_nz = 0`) or `CBNZ` (`is_nz = 1`) with signed instruction offset `imm_insns`.

| sf | is_nz | imm_insns | rt | returns |
| --- | --- | --- | --- | --- |
| 0 | 0 | 2 | 1 | 0x34000041 |
| 0 | 1 | 2 | 0 | 0x35000040 |
| 1 | 0 | 5 | 9 | 0xb40000a9 |
| 1 | 1 | 2 | 10 | 0xb500004a |

### `a64_enc_ldst_uoff(is_load: int, imm_words: int, rn: int, rt: int) -> int`

Encodes 64-bit unsigned-offset `LDR` (`is_load = 1`) or `STR` (`is_load = 0`) `Xt, [Xn, #imm_words*8]`.

| is_load | imm_words | rn | rt | returns |
| --- | --- | --- | --- | --- |
| 1 | 0 | 31 | 0 | 0xf94003e0 |
| 0 | 1 | 31 | 9 | 0xf90007e9 |
| 1 | 12 | 9 | 9 | 0xf9403129 |
| 0 | 12 | 9 | 10 | 0xf900312a |

### `a64_enc_ldur_unscaled(is_load: int, simm9: int, rn: int, rt: int) -> int`

Encodes 64-bit unscaled `LDUR` (`is_load = 1`) or `STUR` (`is_load = 0`) `Xt, [Xn, #simm9]`.

| is_load | simm9 | rn | rt | returns |
| --- | --- | --- | --- | --- |
| 1 | -8 | 29 | 9 | 0xf85f83a9 |
| 0 | -8 | 29 | 0 | 0xf81f83a0 |

### `a64_enc_csel(sf: int, rm: int, cond: int, rn: int, rd: int) -> int`

Encodes `CSEL Rd, Rn, Rm, cond`.

| sf | rm | cond | rn | rd | returns |
| --- | --- | --- | --- | --- | --- |
| 1 | 1 | 1 | 0 | 0 | 0x9a811000 |

### `a64_enc_ldst_reg(size: int, opc: int, rm: int, rn: int, rt: int) -> int`

Encodes an AArch64 register-offset load/store instruction (`LDR`/`LDRB`/`LDRH`/`LDRSB`/`LDRSH`/`LDRSW`/`STR`/`STRB`/`STRH` `Rt, [Xn, Xm]`).

| size | opc | rm | rn | rt | returns |
| --- | --- | --- | --- | --- | --- |
| 0 | 0 | 1 | 20 | 2 | 0x38216a82 |
| 0 | 1 | 1 | 20 | 0 | 0x38616a80 |
| 0 | 2 | 1 | 20 | 0 | 0x38a16a80 |
| 0 | 3 | 1 | 20 | 0 | 0x38e16a80 |
| 1 | 0 | 1 | 20 | 2 | 0x78216a82 |
| 1 | 1 | 1 | 20 | 0 | 0x78616a80 |
| 1 | 2 | 1 | 20 | 0 | 0x78a16a80 |
| 1 | 3 | 1 | 20 | 0 | 0x78e16a80 |
| 2 | 0 | 1 | 20 | 2 | 0xb8216a82 |
| 2 | 1 | 1 | 20 | 0 | 0xb8616a80 |
| 2 | 2 | 1 | 20 | 0 | 0xb8a16a80 |
| 3 | 0 | 1 | 20 | 2 | 0xf8216a82 |
| 3 | 1 | 1 | 20 | 0 | 0xf8616a80 |

### `a64_enc_bcond(imm_insns: int, cond: int) -> int`

Encodes an AArch64 conditional branch `B.<cond> #(imm_insns * 4)`.

| imm_insns | cond | returns |
| --- | --- | --- |
| 2 | 9 | 0x54000049 |
| 11 | 9 | 0x54000169 |

### `a64_enc_addsub_imm(sf: int, op: int, s: int, imm12: int, rn: int, rd: int) -> int`

Encodes an AArch64 immediate `ADD`/`SUB`/`SUBS` (`CMP`) instruction.

| sf | op | s | imm12 | rn | rd | returns |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | 0 | 0 | 1 | 1 | 9 | 0x91000429 |
| 1 | 0 | 0 | 8 | 1 | 9 | 0x91002029 |
| 0 | 1 | 1 | 0 | 0 | 31 | 0x7100001f |
| 1 | 1 | 1 | 0 | 0 | 31 | 0xf100001f |

### `compile_wasm_a64(ctx: native/common/state::EmitState, harness_src: bytes, wasm: bytes) -> bytes`

Appends streamed AArch64 machine code for all defined Wasm functions in `wasm` after the compiled
harness in `ctx`, patches exported/table/`start` harness stub tail-jumps and all Wasm call
relocations, and returns the final growable machine-code bytes (or empty bytes on failure).

- Returns `len(result) <= 65011712`

### `compile_wasm_a64_prefixed(ctx: native/common/state::EmitState, harness_src: bytes, prev_code: bytes, wasm: bytes, sym_prefix: bytes) -> bytes`

Appends streamed AArch64 machine code for `wasm` onto `prev_code` (or `ctx.code` when `prev_code`
is empty), resolving runtime helpers and harness stub functions with namespace prefix `sym_prefix`
(e.g., `"ext/sqlite/wasm/sqlite3::"` for `## Wasm` library imports, or `""` for standalone binaries).

- Returns `len(result) <= 65011712`
