# native/llvm/emit

Self-hosted Terrane-to-LLVM-IR (`.ll`) compiler emitting portable, self-contained opaque-pointer
(`ptr`) LLVM IR annotated with Z3-proved optimization invariants:
- `nsw` on signed `add`, `sub`, `mul`, and `neg` in checked-overflow functions (omitted for `Overflow: bv` hash/bit-vector stdlib helpers)
- `inbounds` on `getelementptr` for Z3-bounds-checked `buf`/`bytes` element accesses, struct fields, and enum payloads
- `noalias nonnull align 8` on exclusive `mut`/`mv` pointer parameters and arena allocations, and `readonly nonnull align 8` on immutable `ref` pointer parameters (plus `dereferenceable(16)` on `buf`/`bytes` descriptors)
- `!invariant.load` on immutable `{ i64 len, ptr data }` descriptor fields and `@llvm.assume` on non-negative buffer lengths so LLVM's LICM and LoopVectorize hoist base pointers and emit SIMD instructions at `-O3`

## Permissions
- Only: `alloc`

## Dependencies
- `std/alloc` (allow: `alloc`)
- `native/common` (allow: `alloc`)
- `native/llvm` (allow: `alloc`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 16 MB
- Fuel: <= 200,000,000
- Overflow: checked

## Invariants
- `LlvmState`: `len(meta) == 32 and len(loc_meta) == 1024 and len(fn_ret_ptr) == 4096 and len(allocas) == 65536 and len(body) == 1048576`

## Behavior

### `emit_llvm_ir(source: bytes) -> bytes`

Compiles a Terrane `.trn` module with a `main` entrypoint into self-contained LLVM textual IR
(`.ll`). Returns `[0][llvm_ir_bytes]` on success or `[1][utf8_error]` on parse/compile failure.

- Given `len(source) <= 8388607`
- Returns `len(result) >= 1`

| source | returns |
| --- | --- |
| "" | "\x01native_emit: missing (module ...)" |
