# native/common/elf64

Self-hosted static Linux ELF64 executable packager supporting both x86-64 (`EM_X86_64`) and
ARM64 (`EM_AARCH64`) with zero libc and zero dynamic linker.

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
Returns empty bytes if `code` is empty or `code + rodata` exceeds `67371008` bytes.

- Given `len(code) <= 67108864 and len(rodata) <= 524288`
- Returns `len(result) >= 0`

| code | rodata | returns |
| --- | --- | --- |
| "" | "" | "" |

### `pack_elf64_arm64(code: bytes, rodata: bytes) -> bytes`

Packs ARM64 machine `code` (placed at 4 KB page-aligned file offset `0x1000`, `vaddr = 0x401000`
so `ADRP + ADD` page deltas match code offsets directly) and 16-byte-aligned `rodata` immediately
following `code` into a standalone static ELF64 executable (`ET_EXEC`, `EM_AARCH64`, single
`PT_LOAD` `PF_R | PF_X` segment at `0x400000`, `p_align = 0x10000`).
Returns empty bytes if `code` is empty or `code + rodata` exceeds `67371008` bytes.

- Given `len(code) <= 67108864 and len(rodata) <= 524288`
- Returns `len(result) >= 0`

| code | rodata | returns |
| --- | --- | --- |
| "" | "" | "" |
