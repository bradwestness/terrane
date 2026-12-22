# native

Standalone zero-Rust native AOT binary compiler meta-plate bundling shared compiler state,
container packagers (`macho`, `elf64`, `pe64`), and OS-agnostic ISA codegen (`a64_isa`,
`x64_isa`) under `native/common` alongside isolated per-target backend Plates:
- `native/arm64_macho` (`aarch64-apple-darwin` self-signed Mach-O)
- `native/x86_64_elf` (`x86_64-unknown-linux-gnu` static ELF64)
- `native/arm64_elf` (`aarch64-unknown-linux-gnu` static ELF64)
- `native/x86_64_pe` (`x86_64-pc-windows-msvc` PE32+ with `kernel32.dll`/`ws2_32.dll` IAT)
- `native/llvm` (optional Z3-annotated opaque-pointer LLVM IR `.ll` backend for `-O3` SIMD)

## Permissions
- Only: `alloc`

## Includes
- `native/common`
- `native/arm64_macho`
- `native/x86_64_elf`
- `native/arm64_elf`
- `native/x86_64_pe`
- `native/llvm`

## Limits
- Wasm size: <= 112 KB
- Memory: <= 16 MB
- Fuel: <= 200,000,000
- Max fn params: <= 12
- Max fn branches: <= 80
- Max loop depth: <= 4
- Max fn lines: <= 250
- Max file lines: <= 800
