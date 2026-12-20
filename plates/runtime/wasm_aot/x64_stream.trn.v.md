# runtime/wasm_aot/x64_stream

Direct streaming WebAssembly-to-x86-64 machine-code compiler targeting both Linux ELF64 and
Windows PE64 via `native/common/grow_code`. Compiles every defined Wasm function directly from
bytecode into growable native x86-64 machine code with direct `jmp`/`jcc`/`br_table` structured
control flow, stack-frame locals, native operand stack, and zero heap allocations per call.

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

### `compile_wasm_x64(ctx: native/common/state::EmitState, harness_src: bytes, wasm: bytes) -> bytes`

Appends streamed x86-64 machine code for all defined Wasm functions in `wasm` after the compiled
harness in `ctx`, patches exported/table/`start` harness stub tail-jumps and all Wasm call
relocations, and returns the final growable machine-code bytes (or empty bytes on failure).

- Returns `len(result) <= 65011712`
