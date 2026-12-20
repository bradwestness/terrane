# runtime/wasm_aot/a64_stream

Direct streaming WebAssembly-to-AArch64 machine-code compiler targeting both Linux ARM64 ELF64
and Apple Silicon ARM64 Mach-O via `native/common/grow_code`. Compiles every defined Wasm
function directly from bytecode into growable native AArch64 machine code with direct ±128 MiB
`b`/`bl`/`cbz` structured control flow, stack-frame locals, native 16-byte-aligned operand stack,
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

### `compile_wasm_a64(ctx: native/common/state::EmitState, harness_src: bytes, wasm: bytes) -> bytes`

Appends streamed AArch64 machine code for all defined Wasm functions in `wasm` after the compiled
harness in `ctx`, patches exported/table/`start` harness stub tail-jumps and all Wasm call
relocations, and returns the final growable machine-code bytes (or empty bytes on failure).

- Returns `len(result) <= 65011712`
