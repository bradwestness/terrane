# native/common/elf64

Self-hosted Linux ELF64 executable packager supporting both x86-64 (`EM_X86_64`) and ARM64
(`EM_AARCH64`): zero-libc static binaries by default (`pack_elf64_x86_64`, `pack_elf64_arm64`),
plus minimal dynamic `PT_INTERP` + `DT_NEEDED "libc.so.6"` binaries (`pack_elf64_x86_64_dyn`,
`pack_elf64_arm64_dyn`) when capability-gated `ffi` is enabled.

## Permissions
- Only: `alloc`

## Dependencies
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 24 KB
- Memory: <= 4 MB
- Fuel: <= 50,000,000
- Overflow: checked

## Behavior

### `pack_elf64_x86_64(code: bytes, rodata: bytes) -> bytes`

Packs x86-64 machine `code` (placed at file offset `0x78`, `vaddr = 0x400078`) and
16-byte-aligned `rodata` immediately following `code` into a standalone static ELF64 executable
(`ET_EXEC`, `EM_X86_64`, single `PT_LOAD` `PF_R | PF_X` segment at `0x400000`).
Returns empty bytes if `code` is empty or `code + rodata` exceeds `67371008` bytes.

- Given `len(code) <= 67108864 and len(rodata) <= 1048576`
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

- Given `len(code) <= 67108864 and len(rodata) <= 1048576`
- Returns `len(result) >= 0`

| code | rodata | returns |
| --- | --- | --- |
| "" | "" | "" |

### `pack_elf64_x86_64_dyn(code: bytes, rodata: bytes) -> bytes`

Packs x86-64 machine `code` (at file offset `0x1000`, `vaddr = 0x401000`) and `rodata` into a
minimal dynamic Linux ELF64 executable (`PT_INTERP = /lib64/ld-linux-x86-64.so.2`,
`DT_NEEDED = libc.so.6`) with a RW data segment holding `.dynamic` at `data_off` and `.got`
(`dlopen`, `dlsym`, `dlclose`) at `data_off + 0x100` for capability-gated `ffi`.

- Given `len(code) <= 67108864 and len(rodata) <= 1048576`
- Returns `len(result) >= 0`

| code | rodata | returns |
| --- | --- | --- |
| "" | "" | "" |

#### Fuzz (2 runs, `code`: bytes(1..=16), `rodata`: bytes(0..=16))
- `len(pack_elf64_x86_64_dyn(code, rodata)) > 4096`

### `pack_elf64_arm64_dyn(code: bytes, rodata: bytes) -> bytes`

Packs ARM64 machine `code` (at file offset `0x1000`, `vaddr = 0x401000`) and `rodata` into a
minimal dynamic Linux ARM64 ELF64 executable (`PT_INTERP = /lib/ld-linux-aarch64.so.1`,
`DT_NEEDED = libc.so.6`, `p_align = 0x10000`) with `.dynamic` at `data_off` and `.got`
(`dlopen`, `dlsym`, `dlclose`) at `data_off + 0x100` for capability-gated `ffi`.

- Given `len(code) <= 67108864 and len(rodata) <= 1048576`
- Returns `len(result) >= 0`

| code | rodata | returns |
| --- | --- | --- |
| "" | "" | "" |

#### Fuzz (2 runs, `code`: bytes(1..=16), `rodata`: bytes(0..=16))
- `len(pack_elf64_arm64_dyn(code, rodata)) > 4096`

### `pack_elf64_x86_64_syms(code: bytes, rodata: bytes, sym_off: int) -> bytes`

Packs static Linux x86-64 ELF64 executable with standard non-alloc `.text`, `.rodata`, `.shstrtab`,
`.strtab`, and `.symtab` ELF section headers populated from the embedded `"1TMYSNRT"` symbol table
at `rodata[sym_off..]` when `sym_off >= 0` (falling back to sectionless ELF64 when `sym_off < 0`).

- Given `len(code) <= 67108864 and len(rodata) <= 1048576`
- Returns `len(result) >= 0`

| code | rodata | sym_off | returns |
| --- | --- | --- | --- |
| "" | "" | -1 | "" |

#### Fuzz (2 runs, `code`: bytes(1..=16), `rodata`: bytes(0..=16))
- `len(pack_elf64_x86_64_syms(code, rodata, -1)) > 120`

### `pack_elf64_arm64_syms(code: bytes, rodata: bytes, sym_off: int) -> bytes`

Packs static Linux ARM64 ELF64 executable with standard ELF64 `.symtab`/`.strtab` sections when `sym_off >= 0`.

- Given `len(code) <= 67108864 and len(rodata) <= 1048576`
- Returns `len(result) >= 0`

| code | rodata | sym_off | returns |
| --- | --- | --- | --- |
| "" | "" | -1 | "" |

#### Fuzz (2 runs, `code`: bytes(1..=16), `rodata`: bytes(0..=16))
- `len(pack_elf64_arm64_syms(code, rodata, -1)) > 4096`

### `pack_elf64_x86_64_dyn_syms(code: bytes, rodata: bytes, sym_off: int) -> bytes`

Packs dynamic Linux x86-64 ELF64 FFI executable with standard ELF64 `.symtab`/`.strtab` sections when `sym_off >= 0`.

- Given `len(code) <= 67108864 and len(rodata) <= 1048576`
- Returns `len(result) >= 0`

| code | rodata | sym_off | returns |
| --- | --- | --- | --- |
| "" | "" | -1 | "" |

#### Fuzz (2 runs, `code`: bytes(1..=16), `rodata`: bytes(0..=16))
- `len(pack_elf64_x86_64_dyn_syms(code, rodata, -1)) > 4096`

### `pack_elf64_arm64_dyn_syms(code: bytes, rodata: bytes, sym_off: int) -> bytes`

Packs dynamic Linux ARM64 ELF64 FFI executable with standard ELF64 `.symtab`/`.strtab` sections when `sym_off >= 0`.

- Given `len(code) <= 67108864 and len(rodata) <= 1048576`
- Returns `len(result) >= 0`

| code | rodata | sym_off | returns |
| --- | --- | --- | --- |
| "" | "" | -1 | "" |

#### Fuzz (2 runs, `code`: bytes(1..=16), `rodata`: bytes(0..=16))
- `len(pack_elf64_arm64_dyn_syms(code, rodata, -1)) > 4096`

### `pack_elf64_x86_64_debug(code: bytes, rodata: bytes, sym_off: int, line_off: int) -> bytes`

Packs static Linux x86-64 ELF64 executable with `.symtab`/`.strtab` and DWARF v4
(`.debug_abbrev`, `.debug_info`, `.debug_line`) non-alloc sections when `sym_off >= 0` and
`line_off >= 0`.

- Given `len(code) <= 67108864 and len(rodata) <= 1048576`
- Returns `len(result) >= 0`

| code | rodata | sym_off | line_off | returns |
| --- | --- | --- | --- | --- |
| "" | "" | -1 | -1 | "" |

#### Fuzz (2 runs, `code`: bytes(1..=16), `rodata`: bytes(0..=16))
- `len(pack_elf64_x86_64_debug(code, rodata, -1, -1)) > 120`

### `pack_elf64_arm64_debug(code: bytes, rodata: bytes, sym_off: int, line_off: int) -> bytes`

Packs static Linux ARM64 ELF64 executable with `.symtab`/`.strtab` and DWARF v4 debug sections.

- Given `len(code) <= 67108864 and len(rodata) <= 1048576`
- Returns `len(result) >= 0`

| code | rodata | sym_off | line_off | returns |
| --- | --- | --- | --- | --- |
| "" | "" | -1 | -1 | "" |

#### Fuzz (2 runs, `code`: bytes(1..=16), `rodata`: bytes(0..=16))
- `len(pack_elf64_arm64_debug(code, rodata, -1, -1)) > 4096`

### `pack_elf64_x86_64_dyn_debug(code: bytes, rodata: bytes, sym_off: int, line_off: int) -> bytes`

Packs dynamic Linux x86-64 ELF64 FFI executable with `.symtab`/`.strtab` and DWARF v4 debug sections.

- Given `len(code) <= 67108864 and len(rodata) <= 1048576`
- Returns `len(result) >= 0`

| code | rodata | sym_off | line_off | returns |
| --- | --- | --- | --- | --- |
| "" | "" | -1 | -1 | "" |

#### Fuzz (2 runs, `code`: bytes(1..=16), `rodata`: bytes(0..=16))
- `len(pack_elf64_x86_64_dyn_debug(code, rodata, -1, -1)) > 4096`

### `pack_elf64_arm64_dyn_debug(code: bytes, rodata: bytes, sym_off: int, line_off: int) -> bytes`

Packs dynamic Linux ARM64 ELF64 FFI executable with `.symtab`/`.strtab` and DWARF v4 debug sections.

- Given `len(code) <= 67108864 and len(rodata) <= 1048576`
- Returns `len(result) >= 0`

| code | rodata | sym_off | line_off | returns |
| --- | --- | --- | --- | --- |
| "" | "" | -1 | -1 | "" |

#### Fuzz (2 runs, `code`: bytes(1..=16), `rodata`: bytes(0..=16))
- `len(pack_elf64_arm64_dyn_debug(code, rodata, -1, -1)) > 4096`

### `pack_elf64_so_x86_64(code: bytes, rodata: bytes) -> bytes`

Packs position-independent Linux/Android x86-64 machine `code` (at file offset `0x1000`) and
`rodata` into a 16 KB page-aligned ELF64 `ET_DYN` shared library (`libpave_app.so`) exporting
`Java_dev_terrane_pave_PaveNative_runCore` with zero `DT_NEEDED` dependencies, zero `DT_TEXTREL`,
and non-executable `PT_GNU_STACK`.

- Given `len(code) <= 67108864 and len(rodata) <= 1048576`
- Returns `len(result) >= 0`

| code | rodata | returns |
| --- | --- | --- |
| "" | "" | "" |

#### Fuzz (2 runs, `code`: bytes(1..=16), `rodata`: bytes(0..=16))
- `len(pack_elf64_so_x86_64(code, rodata)) > 16384`

### `pack_elf64_so_arm64(code: bytes, rodata: bytes) -> bytes`

Packs position-independent Linux/Android ARM64 machine `code` (at file offset `0x1000`) and
`rodata` into a 16 KB page-aligned ELF64 `ET_DYN` shared library (`libpave_app.so`) exporting
`Java_dev_terrane_pave_PaveNative_runCore` with zero `DT_NEEDED` dependencies, zero `DT_TEXTREL`,
and non-executable `PT_GNU_STACK`.

- Given `len(code) <= 67108864 and len(rodata) <= 1048576`
- Returns `len(result) >= 0`

| code | rodata | returns |
| --- | --- | --- |
| "" | "" | "" |

#### Fuzz (2 runs, `code`: bytes(1..=16), `rodata`: bytes(0..=16))
- `len(pack_elf64_so_arm64(code, rodata)) > 16384`
