# cli/doc

Self-hosted Rustdoc-style static HTML/CSS API documentation generator (`terrane doc`),
composing `std/fs/file`, `compiler/spec_parser`, `compiler/plate_linker`, and `compiler/doc_emit`
directly inside a single verified WebAssembly module.

## Permissions
- Only: `alloc, fs`

## Limits
- Wasm size: <= 128 KB
- Memory: <= 4 MB
- Fuel: <= 5,000,000
