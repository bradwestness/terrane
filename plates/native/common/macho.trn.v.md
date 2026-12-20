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

- Given `len(code) <= 65011712 and len(rodata) <= 262144`
- Returns `len(result) >= 0`

| code | rodata | returns |
| --- | --- | --- |
| "" | "" | "" |

### `pack_macho_arm64_opts(code: bytes, rodata: bytes, need_pthreads: bool) -> bytes`

Packs ARM64 machine `code` and `rodata` into a Mach-O 64-bit executable. When `need_pthreads`
is `true`, adds a 16 KB `__DATA` (`__got`) segment and `LC_DYLD_INFO_ONLY` bind table binding
`_pthread_create` (`__DATA+0`) and `_pthread_join` (`__DATA+8`) from `/usr/lib/libSystem.B.dylib`.

- Given `len(code) <= 65011712 and len(rodata) <= 262144`
- Returns `len(result) >= 0`
