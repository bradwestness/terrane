# runtime/wasm_aot

Pure-Terrane WebAssembly-to-Native Ahead-of-Time (AOT) lifter compiling Core WebAssembly 1.0,
WASI Preview 1, and WebAssembly Component binaries into verified, standalone Terrane IR modules
for native machine-code emission across Linux (`x86_64`, `aarch64`), macOS (`arm64`), and
Windows (`x86_64`) via `plates/native/*`.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `runtime/wasm` (allow: `alloc`)
- `native/common` (allow: `alloc`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 64 MB
- Fuel: <= 500,000,000
- Max fn params: <= 12
- Max fn branches: <= 80
- Max loop depth: <= 4
- Max fn lines: <= 150
- Max file lines: <= 600
