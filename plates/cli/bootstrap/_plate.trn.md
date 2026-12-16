# cli/bootstrap

Self-hosted 3-stage, 2-tier fixed-point compiler bootstrapper (`terrane bootstrap [--check]`)
driving all 11 compiler passes (`sexpr_lexer` through `spec_verify`) and 1-step `plates/cli`
recompilation via `(host wasm.exec ...)` and confined `std/fs/file` I/O.

## Permissions
- Only: `alloc, fs, wasm`

## Limits
- Wasm size: <= 256 KB
- Memory: <= 32 MB
- Fuel: <= 50,000,000
