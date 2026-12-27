# native/common/a64_isa

OS-agnostic ARM64 (AArch64) IR code generator shared by `native/arm64_macho` and
`native/arm64_elf`. Emits core runtime helpers (`alloc_zero`, `copy_bytes`, in-memory `db.*`),
compiles all Terrane module functions, and resolves internal call and `ADRP+ADD` rodata relocations.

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

### `a64_insn(ctx: native/common/state::EmitState, w: int) -> unit`

Appends one 32-bit little-endian AArch64 instruction word `w` to `ctx.code`.

### `a64_patch_b(ctx: native/common/state::EmitState, insn_off: int, target_off: int) -> unit`

Patches an unconditional AArch64 `b` instruction at `insn_off` to jump to `target_off`.

### `a64_patch_bl(ctx: native/common/state::EmitState, insn_off: int, target_off: int) -> unit`

Patches an AArch64 `bl` call instruction at `insn_off` to target `target_off`.

### `a64_call_rt(ctx: native/common/state::EmitState, slot: int) -> unit`

Emits a `bl` call to the runtime helper offset stored in `ctx.st[slot]`.

- Given `0 <= slot < 160`

### `a64_emit_epilogue(ctx: native/common/state::EmitState) -> unit`

Emits the standard AArch64 function epilogue (`mov sp, x29; ldp x29, x30, [sp], #16; ret`).

### `a64_emit_rt_core(ctx: native/common/state::EmitState) -> unit`

Emits OS-independent AArch64 runtime helpers (`__rt_alloc_zero` with per-thread high-water-mark lazy zeroing of virgin OS-zeroed pages via `[x28 - 8]` and `x28 - 16` OOM ceiling, `__rt_copy_bytes`, and in-memory `db.*` KV helpers) and records their code offsets in `ctx.st`.

### `a64_compile_fns_and_patch(ctx: native/common/state::EmitState, src: bytes, ast: buf) -> unit`

Compiles all collected Terrane module functions to AArch64 machine code and patches all function-call and `ADRP+ADD` rodata relocations.

### `a64_repatch_ro_relocs(code: bytes, ctx: native/common/state::EmitState) -> bool`

Re-patches all recorded `ADRP+ADD` rodata relocations from `ctx` inside `code` using `align16(len(code))` as the final rodata base offset.

- Given `len(code) <= 67108864`
