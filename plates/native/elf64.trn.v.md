# native/elf64

Self-hosted static Linux x86-64 ELF64 executable packager (zero libc, zero dynamic linker,
direct Linux `syscall` ABI).

## Permissions
- Only: `alloc`

## Dependencies
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 16 KB
- Memory: <= 2 MB
- Fuel: <= 20,000,000
- Overflow: checked

## Behavior

### `pack_elf64_x86_64(code: bytes, rodata: bytes) -> bytes`

Packs x86-64 machine `code` (placed at file offset `0x78`, `vaddr = 0x400078`) and
16-byte-aligned `rodata` immediately following `code` into a standalone static ELF64 executable
(`ET_EXEC`, `EM_X86_64`, single `PT_LOAD` `PF_R | PF_X` segment at `0x400000`).
Returns empty bytes if `code` is empty or `code + rodata` exceeds `3407872` bytes.

- Given `len(code) <= 3145728 and len(rodata) <= 262144`
- Returns `len(result) >= 0`

| code | rodata | returns |
| --- | --- | --- |
| "" | "" | "" |
