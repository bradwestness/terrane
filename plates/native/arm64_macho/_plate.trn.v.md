# native/arm64_macho

Isolated Apple Silicon ARM64 Mach-O (`aarch64-apple-darwin`) native AOT backend Plate.
Compiles Terrane `.trn` S-expression modules directly into standalone ad-hoc SHA-256 signed
ARM64 Mach-O executables with zero Rust, zero C compiler, zero external linker, and zero `codesign`.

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
