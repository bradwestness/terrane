# terrane_native

Standalone zero-Rust native executable Plate for the `terrane` CLI toolchain, compiled directly
to Apple Silicon ARM64 Mach-O, static Linux x86-64/ARM64 ELF64, or Windows x86-64 PE64 via
`terrane build plates/terrane_native --native`.
Composes `cli/argv/router`, `compiler/{sexpr_lexer,sexpr_parser,ir_checker,smt_vcgen,wasm_emit,spec_parser}`,
`native/{arm64_macho,x86_64_elf,arm64_elf,x86_64_pe}`, and direct-kernel / Win32 IAT OS capabilities (`io.*`, `fs.*`, `smt.z3`, `net.tcp_*`, `db.*`).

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
