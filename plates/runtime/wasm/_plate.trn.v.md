# runtime/wasm

Pure-Terrane WebAssembly 1.0 + WASI Preview 1 interpreter and host-import runtime.

Decodes standard binary `.wasm` modules, enforces Z3-verified bounds-checked linear memory
(`memory.grow`, `memory.copy`, `memory.fill`) and deterministic fuel/memory ceilings, and
dispatches both `wasi_snapshot_preview1` and Terrane `env` host imports without any external
WebAssembly runtime.

## Permissions
- Only: `alloc, io, fs`

## Limits
- Wasm size: <= 256 KB
- Memory: <= 64 MB
- Fuel: <= 500,000,000
- Max fn params: <= 12
- Max fn branches: <= 80
- Max loop depth: <= 4
- Max fn lines: <= 150
- Max file lines: <= 600
