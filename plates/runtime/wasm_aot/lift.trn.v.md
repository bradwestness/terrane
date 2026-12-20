# runtime/wasm_aot/lift

Ahead-of-Time (AOT) WebAssembly-to-Terrane-IR lifter. Decodes Core Wasm 1.0 (`\0asm\x01\x00\x00\x00`)
or standalone WebAssembly Component (`\0asm\x0d\x00\x01\x00`) binaries via `runtime/wasm/decode`,
promotes Wasm locals (`<= 64`) to native scalar variables, lowers straight-line leaf functions
onto static virtual registers with zero stack-buffer allocations, and lowers structured control
flow into flat basic-block Terrane IR (loop depth `<= 1`) with bounds-checked linear memory,
native `call`/`call_indirect`, IEEE-754 `f32`/`f64`, and on-demand WASI Preview 1 + Terrane `env`
host shims (up to `4096` functions), ready for direct native machine-code emission on all 4 host
targets.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `runtime/wasm` (allow: `alloc`)

## Limits
- Wasm size: <= 128 KB
- Fuel: <= 500,000,000
- Overflow: checked

## Behavior

### `lift_wasm_to_ir(wasm: bytes) -> bytes`

Lifts binary Core Wasm or Component `wasm` into a self-contained Terrane IR source module
returning `[0][ir_source_bytes]` on success or `[1][error_message]` on invalid/unsupported input.
The emitted module exposes a standalone `main` entry point supporting both direct guest arguments
and internal `terrane run --aot` flags (`--__aot_fn`, `--__aot_args`, `--__aot_fs_root`,
`--__aot_fs_ro`, `--__aot_json`).

- Returns `len(result) >= 1`
