# native/llvm/runtime

Tree-shaken C-libc declarations, arena/descriptor runtime definitions, host capability wrappers,
and C `main` entrypoint wrapper emitted by the self-hosted LLVM IR backend (`native/llvm/emit`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/compress` (allow: `alloc`)
- `native/common` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 8 MB
- Fuel: <= 50,000,000
- Overflow: checked

## Behavior

### `emit_ro_globals(ctx: native/common/state::EmitState, b: std/alloc/str_buf::StrBuf) -> unit`

Emits interned read-only string literal globals and `{len, ptr}` descriptors into `b`.

### `emit_core_runtime(ctx: native/common/state::EmitState, need_assume: bool, b: std/alloc/str_buf::StrBuf) -> unit`

Emits the LLVM IR module header, math intrinsic declarations, tree-shaken libc externs, arena
allocator, and descriptor copy helpers into `b`.

### `emit_host_io_runtime(ctx: native/common/state::EmitState, b: std/alloc/str_buf::StrBuf) -> unit`

Emits tree-shaken `io.*` and C-string conversion helpers into `b`.

### `emit_host_fs_sys_runtime(ctx: native/common/state::EmitState, b: std/alloc/str_buf::StrBuf) -> unit`

Emits tree-shaken `fs.*`, `clock.*`, `rng.*`, `mem.*`, and `sys.*` runtime helpers into `b`.

### `emit_c_main_wrapper(b: std/alloc/str_buf::StrBuf, main_ret_ptr: bool, main_has_arg: bool) -> unit`

Emits the C `main(int argc, char **argv)` wrapper bridging CLI args to `@trn_fn_main`.
