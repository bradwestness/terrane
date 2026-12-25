# native/arm64_elf

Isolated static Linux ARM64 ELF64 (`aarch64-unknown-linux-gnu`) native AOT backend Plate.
Compiles Terrane `.trn` S-expression modules directly into standalone static AArch64 ELF64
executables with zero Rust, zero C compiler, zero libc, and zero external linker.

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 120 KB
- Memory: <= 16 MB
- Fuel: <= 200,000,000
- Max fn params: <= 12
- Max fn branches: <= 80
- Max loop depth: <= 4
- Max fn lines: <= 250
- Max file lines: <= 800
