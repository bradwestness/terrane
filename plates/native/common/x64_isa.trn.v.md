# native/common/x64_isa

OS-agnostic x86-64 IR code generator shared by `native/x86_64_elf` and `native/x86_64_pe`.
Emits core runtime helpers (`alloc_zero`, `copy_bytes`, in-memory `db.*`), compiles all
Terrane module functions, and resolves internal call and RIP-relative rodata relocations.

## Permissions
- Only: `alloc`

## Dependencies
- `std/alloc` (allow: `alloc`)
- `native/common` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 16 MB
- Fuel: <= 150,000,000
- Overflow: checked

## Behavior

### `x64_emit2(ctx: native/common/state::EmitState, b0: int, b1: int) -> unit`

Appends 2 bytes to `ctx.code`.

### `x64_emit3(ctx: native/common/state::EmitState, b0: int, b1: int, b2: int) -> unit`

Appends 3 bytes to `ctx.code`.

### `x64_emit4(ctx: native/common/state::EmitState, b0: int, b1: int, b2: int, b3: int) -> unit`

Appends 4 bytes to `ctx.code`.

### `x64_emit_jcc32(ctx: native/common/state::EmitState, op2: int) -> int`

Emits a 6-byte `0F <op2> <rel32>` conditional jump placeholder and returns the `rel32` displacement offset.

### `x64_emit_jmp32(ctx: native/common/state::EmitState) -> int`

Emits a 5-byte `E9 <rel32>` unconditional jump placeholder and returns the `rel32` displacement offset.

### `x64_patch_rel32(ctx: native/common/state::EmitState, disp_off: int, target_off: int) -> unit`

Patches a 32-bit PC-relative displacement at `disp_off` targeting `target_off`.

### `x64_call_rt(ctx: native/common/state::EmitState, slot: int) -> unit`

Emits a `call rel32` instruction targeting the runtime helper offset stored in `ctx.st[slot]`.

- Given `0 <= slot < 192`

### `x64_emit_epilogue(ctx: native/common/state::EmitState) -> unit`

Emits the standard x86-64 function epilogue (`mov rsp, rbp; pop rbp; ret`).

### `x64_emit_rt_core(ctx: native/common/state::EmitState) -> unit`

Emits OS-independent x86-64 runtime helpers (`__rt_alloc_zero` with per-thread high-water-mark lazy zeroing of virgin OS-zeroed pages via `[arena_end - 8]` and `arena_end - 16` OOM ceiling, `__rt_copy_bytes`, and in-memory `db.*` KV helpers) and records their code offsets in `ctx.st`.

### `x64_compile_fns_and_patch(ctx: native/common/state::EmitState, src: bytes, ast: buf) -> unit`

Compiles all collected Terrane module functions to x86-64 machine code and patches all function-call and RIP-relative rodata relocations.

### `x64_repatch_ro_relocs(code: bytes, ctx: native/common/state::EmitState) -> bool`

Re-patches all recorded RIP-relative rodata relocations from `ctx` inside `code` using `align16(len(code))` as the final rodata base offset.

- Given `len(code) <= 67108864`
