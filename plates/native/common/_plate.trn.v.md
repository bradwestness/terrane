# native/common

Shared target-independent compiler state, AST helpers, symbol/relocation tables, binary
container packagers (`macho`, `elf64`), and OS-agnostic ISA codegen engines (`a64_isa`, `x64_isa`)
for Terrane's isolated per-target native backends.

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
