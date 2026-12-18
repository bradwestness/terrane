# native/emit

Self-hosted dual-target native AOT compiler emitting directly executable Apple Silicon ARM64
Mach-O (`emit_native_macho_arm64`) and static Linux x86-64 ELF64 (`emit_native_elf64_x86_64`)
binaries directly from Terrane `.trn` S-expression source (zero Rust, zero C compiler, zero
external linker, zero `codesign`).

Supports module `const` declarations, multi-function calls (up to 6 parameters, including
recursion), `let`/`let_mut`/`set`, `add`/`sub`/`mul`/`div`/`rem`/`neg`/`bnot`/`band`/`bor`/
`bxor`/`shl`/`shr`/`shr_s`/`shr_u`, `eq`/`ne`/`lt`/`le`/`gt`/`ge`, `and`/`or`/`not`, `select`,
`if`/`elif`/`else`, `while`/`break`/`continue`, `do`, `ret`, kernel `SYS_mmap` 16 MiB bump-arena
allocation (`alloc`, `alloc_bytes`, `len`, `load`, `store`, `load_u8`, `store_u8`, `copy_bytes`,
zero-copy `subslice_bytes`/`subslice_buf`, `arena_scope`), first-class string literal `bytes`
expressions, dynamic `(host io.write_bytes <expr>)`, and `(host io.write_i64 <expr>)`.

## Permissions
- Only: `alloc`

## Dependencies
- `std/alloc` (allow: `alloc`)
- `compiler` (allow: `alloc`)
- `native` (allow: `alloc`)

## Limits
- Wasm size: <= 96 KB
- Memory: <= 16 MB
- Fuel: <= 200,000,000
- Overflow: checked

## Invariants
- `EmitState`: `len(st) == 32 and len(code) == 60000 and len(ro) == 32768 and len(fn_tbl) == 384 and len(const_tbl) == 192 and len(loc_tbl) == 128 and len(call_relocs) == 1024 and len(ro_relocs) == 1024 and len(brk_patches) == 256 and len(cont_patches) == 256`

## Behavior

### `emit_native_macho_arm64(source: bytes) -> bytes`

Compiles a Terrane `.trn` module with a zero-arg `main` entrypoint into a standalone self-signed
Apple Silicon ARM64 Mach-O executable. Returns `[0][macho_bytes]` on success or `[1][utf8_error]`
on parse/compile failure.

- Given `len(source) <= 65536`
- Returns `len(result) >= 1`

| source | returns |
| --- | --- |
| "" | "\x01native_emit: missing (module ...)" |

### `emit_native_elf64_x86_64(source: bytes) -> bytes`

Compiles a Terrane `.trn` module with a zero-arg `main` entrypoint into a standalone static
Linux x86-64 ELF64 executable. Returns `[0][elf64_bytes]` on success or `[1][utf8_error]`
on parse/compile failure.

- Given `len(source) <= 65536`
- Returns `len(result) >= 1`

| source | returns |
| --- | --- |
| "" | "\x01native_emit: missing (module ...)" |
