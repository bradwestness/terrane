# runtime/wasm_aot/x64_stream

Direct streaming WebAssembly-to-x86-64 machine-code compiler targeting both Linux ELF64 and
Windows PE64 via `native/common/grow_code`. Compiles every defined Wasm function directly from
bytecode into growable native x86-64 machine code with pinned linear-memory registers
(`rbx = rt`, `r12 = mem_base`, `r13 = mem_len`), inline bounds-checked native loads/stores,
compile-time virtual operand stack (`VStack`, including direct `xmm0` FP accumulator tracking
`VK_FACC` to avoid GPR round-trips across chained FP expressions), register-pinned hot locals
(`r8..r11` in leaf functions including floating-point loops), baseline SSE2 hardware IEEE-754
`f32`/`f64` lowering for all 70 WebAssembly 1.0 + saturating truncation opcodes (zero software
float calls), direct `jmp`/`jcc`/`br_table` structured control flow, parametric x86-64
REX/ModRM/SIB encoders, and zero heap allocations per call.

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

### `x64_enc_rex(w: int, r: int, x: int, b: int) -> int`

Encodes an x86-64 `REX` prefix byte (`0x40 | (w << 3) | (r << 2) | (x << 1) | b`).

| w | r | x | b | returns |
| --- | --- | --- | --- | --- |
| 1 | 0 | 0 | 0 | 0x48 |
| 1 | 0 | 0 | 1 | 0x49 |
| 1 | 1 | 0 | 0 | 0x4c |
| 0 | 0 | 0 | 1 | 0x41 |
| 0 | 1 | 0 | 1 | 0x45 |

### `x64_enc_modrm(md: int, reg: int, rm: int) -> int`

Encodes an x86-64 `ModR/M` byte (`((md & 3) << 6) | ((reg & 7) << 3) | (rm & 7)`).

| md | reg | rm | returns |
| --- | --- | --- | --- |
| 3 | 1 | 0 | 0xc8 |
| 3 | 0 | 1 | 0xc1 |
| 3 | 4 | 5 | 0xe5 |
| 2 | 0 | 5 | 0x85 |
| 2 | 7 | 5 | 0xbd |

### `x64_enc_sib(scale: int, index: int, base: int) -> int`

Encodes an x86-64 `SIB` byte (`((scale & 3) << 6) | ((index & 7) << 3) | (base & 7)`).

| scale | index | base | returns |
| --- | --- | --- | --- |
| 0 | 6 | 4 | 0x34 |
| 0 | 4 | 4 | 0x24 |
| 3 | 1 | 4 | 0xcc |

### `x64_mem_width(op: int) -> int`

Returns the byte access width (`1`, `2`, `4`, or `8`) for a Wasm load/store opcode (`40..62`).

| op | returns |
| --- | --- |
| 40 | 4 |
| 41 | 8 |
| 44 | 1 |
| 46 | 2 |
| 52 | 4 |
| 54 | 4 |
| 55 | 8 |
| 58 | 1 |
| 59 | 2 |
| 62 | 4 |

### `compile_wasm_x64(ctx: native/common/state::EmitState, harness_src: bytes, wasm: bytes) -> bytes`

Appends streamed x86-64 machine code for all defined Wasm functions in `wasm` after the compiled
harness in `ctx`, patches exported/table/`start` harness stub tail-jumps and all Wasm call
relocations, and returns the final growable machine-code bytes (or empty bytes on failure).

- Returns `len(result) <= 65011712`

### `compile_wasm_x64_prefixed(ctx: native/common/state::EmitState, harness_src: bytes, prev_code: bytes, wasm: bytes, sym_prefix: bytes) -> bytes`

Appends streamed x86-64 machine code for `wasm` onto `prev_code` (or `ctx.code` when `prev_code`
is empty), resolving runtime helpers and harness stub functions with namespace prefix `sym_prefix`
(e.g., `"ext/sqlite/wasm/sqlite3::"` for `## Wasm` library imports, or `""` for standalone binaries).

- Returns `len(result) <= 65011712`
