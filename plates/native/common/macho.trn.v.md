# native/common/macho

Self-hosted Apple Silicon ARM64 Mach-O 64-bit executable packager with inline SHA-256
`LC_CODE_SIGNATURE` ad-hoc `CS_CodeDirectory` signing via `std/alloc/sha256` (zero external
linker or `codesign` required).

## Permissions
- Only: `alloc`

## Dependencies
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 4 MB
- Fuel: <= 50,000,000
- Overflow: checked

## Behavior

### `pack_macho_arm64(code: bytes, rodata: bytes) -> bytes`

Packs ARM64 machine `code` (placed at file offset `0x1000`, `vmaddr = 0x100001000`) and
16-byte-aligned `rodata` immediately following `code` into a standalone 16 KB page-aligned,
ad-hoc SHA-256 signed Mach-O 64-bit executable for `aarch64-apple-darwin`.
Returns empty bytes if `code` is empty or `code + rodata` exceeds `65273856` bytes.

- Given `len(code) <= 65011712 and len(rodata) <= 1048576`
- Returns `len(result) >= 0`

| code | rodata | returns |
| --- | --- | --- |
| "" | "" | "" |

### `pack_macho_arm64_opts(code: bytes, rodata: bytes, need_pthreads: bool) -> bytes`

Packs ARM64 machine `code` and `rodata` into a Mach-O 64-bit executable. When `need_pthreads`
is `true`, adds a 16 KB `__DATA` (`__got`) segment and `LC_DYLD_INFO_ONLY` bind table binding
`_pthread_create` (`__DATA+0`) and `_pthread_join` (`__DATA+8`) from `/usr/lib/libSystem.B.dylib`.

- Given `len(code) <= 65011712 and len(rodata) <= 1048576`
- Returns `len(result) >= 0`

### `pack_macho_arm64_syms(code: bytes, rodata: bytes, need_pthreads: bool, sym_off: int) -> bytes`

Packs ARM64 machine `code` and `rodata` into a self-signed Mach-O 64-bit executable. When
`sym_off >= 0` points to a valid `"1TMYSNRT"` symbol table in `rodata`, emits `LC_SYMTAB`
(`nlist_64` entries + string table) inside `__LINKEDIT` covered by `LC_CODE_SIGNATURE` so
`nm`, `otool`, Instruments, and `lldb` resolve all Terrane functions.

- Given `len(code) <= 65011712 and len(rodata) <= 1048576`
- Returns `len(result) >= 0`

| code | rodata | need_pthreads | sym_off | returns |
| --- | --- | --- | --- | --- |
| "" | "" | false | -1 | "" |

#### Fuzz (2 runs, `code`: bytes(1..=16), `rodata`: bytes(0..=16))
- `len(pack_macho_arm64_syms(code, rodata, false, -1)) > 16384`

### `pack_macho_arm64_object(code: bytes, rodata: bytes, bl_bridge_off: int, platform: int) -> bytes`

Packs ARM64 machine `code` and 16-byte-aligned `rodata` into a relocatable 64-bit Mach-O
`MH_OBJECT` (`pave_app.o`) with 4096-byte-aligned `(__TEXT, __text)` section (preserving
link-time-invariant `ADRP+ADD` page deltas), `LC_BUILD_VERSION` (`platform`: `1`=macOS,
`2`=iOS device, `7`=iOS Simulator), `LC_SYMTAB` exporting `_pave_ios_main` and importing
`_pave_ios_darwin_syscall`, and one `ARM64_RELOC_BRANCH26` relocation at `bl_bridge_off`.

- Given `len(code) <= 65011712 and len(rodata) <= 1048576 and bl_bridge_off >= 0 and (platform == 1 or platform == 2 or platform == 7)`
- Returns `len(result) >= 0`

| code | rodata | bl_bridge_off | platform | returns |
| --- | --- | --- | --- | --- |
| "" | "" | 0 | 2 | "" |

#### Fuzz (2 runs, `code`: bytes(4..=16), `rodata`: bytes(0..=8))
- `len(pack_macho_arm64_object(code, rodata, 0, 2)) >= 300`

### `pack_bsd_ar_archive(member_name: bytes, obj_bytes: bytes, sym_name: bytes) -> bytes`

Wraps a Mach-O `MH_OBJECT` in a standard BSD `ar` static library (`"!<arch>\n"`) containing a
valid `__.SYMDEF SORTED` ranlib symbol index pointing at `sym_name` followed by the 2-byte-aligned
object member `member_name`.

- Given `len(member_name) <= 16 and len(obj_bytes) <= 67108864 and len(sym_name) <= 64`
- Returns `len(result) >= 0`

| member_name | obj_bytes | sym_name | returns |
| --- | --- | --- | --- |
| "pave_app.o" | "" | "_pave_ios_main" | "" |

#### Fuzz (2 runs, `obj_bytes`: bytes(4..=16))
- `len(pack_bsd_ar_archive("pave_app.o", obj_bytes, "_pave_ios_main")) >= 160`

### `patch_macho_ar_platform(ar_bytes: bytes, platform: int) -> bytes`

Returns a copy of a BSD `ar` archive produced by `pack_bsd_ar_archive` with its embedded
`MH_OBJECT` `LC_BUILD_VERSION.platform` patched to `platform` (`1`=macOS, `2`=iOS,
`7`=iOS Simulator), enabling zero-recompile dual-slice `XCFramework` generation.

- Given `len(ar_bytes) <= 67108864 and (platform == 1 or platform == 2 or platform == 7)`
- Returns `len(result) == len(ar_bytes)`

| ar_bytes | platform | returns |
| --- | --- | --- |
| "" | 7 | "" |
| "!<arch>\n" | 7 | "!<arch>\n" |
