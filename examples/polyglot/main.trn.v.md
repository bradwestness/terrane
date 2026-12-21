# polyglot/main

CLI entrypoint composing pure lifted Rust `text_kit.wasm` (`polyglot/text`) with the WASI Preview 1
sandboxed filesystem library `wasi_kv.wasm` (`polyglot/wasm/wasi_kv`).

## Permissions
- Only: `alloc, io, fs`

## Dependencies
- `std` (allow: `alloc, io, fs`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 2 MB
- Fuel: <= 50,000,000
- Overflow: checked

## Behavior

### `run_kv_sandbox_demo(dir: bytes) -> bytes`

Exercises the lifted Rust WASI Preview 1 `wasi_kv.wasm` library against sandboxed directory `dir`:
writes and reads back a key, verifies read-only mode rejects writes (`EPERM = 69`), verifies
`../escape` path traversal is rejected (`ENOTCAPABLE = 76`), and deletes the key cleanly.

### `main(args: string) -> int`

CLI entrypoint supporting `slug <text>`, `dist <a> <b>`, `kv-demo <dir>`, or default showcase.
