# polyglot

Polyglot Terrane example importing real Rust-compiled `.wasm` libraries (`text_kit.wasm` — pure
`Only: alloc`, and `wasi_kv.wasm` — WASI Preview 1 sandboxed filesystem) directly via `## Wasm`
and compiling them ahead-of-time into a single self-contained native binary with zero runtime
interpreter or shared-library dependencies.

## Permissions
- Only: `alloc, io, fs`

## Dependencies
- `std` (allow: `alloc, io, fs`)

## Wasm
- `text_kit` <- `wasm/text_kit.wasm` (blake3: `9f35a7b7f62d66026dc65271b40a08e4511ad72087baa94c4e01c1aa976489fc`)
- `wasi_kv` <- `wasm/wasi_kv.wasm` (blake3: `eb6bb851008dbeb5a7ac3592a5104ef890b960a98599932fb930ac359312e7e8`)

## Entrypoint
- `main`

## Limits
- Wasm size: <= 64 KB
- Memory: <= 2 MB
- Fuel: <= 50,000,000
- Overflow: checked
