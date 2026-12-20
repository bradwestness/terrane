# runtime/wasm_aot/x64_stream

Direct streaming WebAssembly-to-x86-64 machine-code compiler targeting both Linux ELF64 and
Windows PE64 via `native/common/grow_code`. Compiles every defined Wasm function directly from
bytecode into growable native x86-64 machine code with direct `jmp`/`jcc`/`br_table` structured
control flow, stack-frame locals, native operand stack, parametric x86-64 REX/ModRM encoders,
and zero heap allocations per call.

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

### `compile_wasm_x64(ctx: native/common/state::EmitState, harness_src: bytes, wasm: bytes) -> bytes`

Appends streamed x86-64 machine code for all defined Wasm functions in `wasm` after the compiled
harness in `ctx`, patches exported/table/`start` harness stub tail-jumps and all Wasm call
relocations, and returns the final growable machine-code bytes (or empty bytes on failure).

- Returns `len(result) <= 65011712`
