# terrane_native

Standalone zero-Rust native executable Plate for the `terrane` CLI toolchain, compiled directly
to Apple Silicon ARM64 Mach-O or static Linux x86-64 ELF64 via `terrane build plates/terrane_native --native`.
Composes `cli/argv/router`, `compiler/{sexpr_lexer,sexpr_parser,ir_checker,smt_vcgen,wasm_emit,spec_parser}`,
`native/emit`, and direct-kernel OS syscalls (`io.args`, `io.write_bytes`, `io.write_err`, `fs.*`, `smt.z3`).

## Permissions
- Only: `alloc, io, fs, smt`

## Entrypoint
- `terrane_native/main::main`

## Limits
- Wasm size: <= 1024 KB
- Memory: <= 64 MB
- Fuel: <= 500,000,000
- Max fn params: <= 12
- Max fn branches: <= 80
- Max loop depth: <= 4
- Max fn lines: <= 150
- Max file lines: <= 600
