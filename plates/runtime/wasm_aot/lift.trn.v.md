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

### `extract_core_wasm(wasm: bytes) -> bytes`

Unwraps a standalone WebAssembly Component (`\0asm\x0d\x00\x01\x00`) to its embedded Core Wasm 1.0
module, or returns `wasm` directly if it already has Core Wasm magic (or empty bytes on invalid input).

### `lift_wasm_harness(wasm: bytes) -> bytes`

Emits only the compact Terrane IR runtime harness (`AotRt`, WASI Preview 1 & `env` host shims,
linear memory/float runtime helpers, indirect call dispatcher, `main` CLI/JSON harness, and tiny
stub entrypoints for exported/table/`start` defined Wasm functions) for direct streaming native
code generation, returning `[0][harness_ir]` or `[1][error_message]`.

- Returns `len(result) >= 1`

### `lift_wasm_library(wasm: bytes, mod_ns: bytes) -> bytes`

Lifts binary Core Wasm or Component `wasm` into a reusable Terrane library module `(module <mod_ns> ...)` exposing `AotRt`, `open`, linear memory helpers (`mem_write`, `mem_read`, `mem_write_cstr`, `mem_read_cstr`, `mem_load32`, `mem_store32`, `trap_code`, `exit_code`), and one typed wrapper per exported Wasm function, returning `[0][ir_source_bytes]` on success or `[1][error_message]` on failure. Pure modules (zero imports) emit `(eff alloc)` only; WASI/env modules emit `(eff alloc io fs)`.

- Returns `len(result) >= 1`

### `lift_wasm_library_harness(wasm: bytes, mod_ns: bytes, wasm_path: bytes) -> bytes`

Emits a compact streaming-AOT Terrane library harness `(module <mod_ns> ...)` for large Wasm
libraries (`sqlite3.wasm`, etc.) containing `AotRt`, runtime helpers, WASI/env host shims,
indirect call dispatch, stub entrypoints for exported/table/`start` functions, a symbol-retention
helper embedding `"__WASM_STREAM_LIB__:<mod_ns>::|<wasm_path>|<hash16>"`, and typed library
exports, returning `[0][harness_ir]` or `[1][error_message]`.

- Returns `len(result) >= 1`

### `synthesize_wasm_spec(mod_ns: bytes, wasm: bytes) -> bytes`

Synthesizes the VerifiedMark `.trn.v.md` interface specification for a `## Wasm`-imported library module `# <mod_ns>` with minimal `## Permissions` (`alloc` for pure Wasm, `alloc, io, fs` for WASI/env imports) and `## Behavior` signatures for `AotRt` helpers plus every exported Wasm function (or empty bytes on invalid Wasm).
