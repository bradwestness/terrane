# native

Standalone zero-Rust native AOT binary compiler backend for Terrane, emitting directly
executable self-signed Apple Silicon ARM64 Mach-O (`native/macho`) and static Linux x86-64
ELF64 (`native/elf64`) binaries from verified Terrane IR (`native/emit`).

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 96 KB
- Memory: <= 16 MB
- Fuel: <= 200,000,000
- Max fn params: <= 12
- Max fn branches: <= 80
- Max loop depth: <= 4
- Max fn lines: <= 250
- Max file lines: <= 800
