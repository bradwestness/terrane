# cli/plate/wasm_synth

Compile-time WebAssembly library importer for Plates declaring `## Wasm` in `_plate.trn.v.md`.
Verifies optional `blake3:` content pins, synthesizes capability-attenuated virtual `.trn.v.md`
specifications (`Only: alloc` for pure `.wasm`, `Only: alloc, io, fs` for WASI/env imports), and
lifts Core Wasm 1.0 or standalone Component binaries via `runtime/wasm_aot/lift::lift_wasm_library`
into native AOT `<plate>/wasm/<alias>` Terrane modules.

## Dependencies
- `std` (allow: `alloc, fs`)
- `runtime/wasm` (allow: `alloc`)
- `runtime/wasm_aot` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `manifest_has_wasm(mbuf: buf) -> bool`

Returns `true` iff parsed `_plate.trn.v.md` buffer `mbuf` declares at least one `## Wasm` library
import (`REC_WASM = 47`).

### `wasm_ns_for_alias(cur_name: bytes, alias: bytes) -> bytes`

Builds the virtual library module namespace `<cur_name>/wasm/<alias>`, or empty bytes if either
input is empty.

| cur_name | alias | returns |
| --- | --- | --- |
| "polyglot" | "text_score" | "polyglot/wasm/text_score" |
| "ext/sqlite" | "sqlite3" | "ext/sqlite/wasm/sqlite3" |
| "" | "a" | "" |
| "app" | "" | "" |

### `wasm_has_imports(wasm: bytes) -> bool`

Returns `true` iff `wasm` (Core Wasm 1.0 or standalone Component) declares one or more imported
functions (requiring WASI Preview 1 or `env` host shims).

### `synthesize_wasm_spec_file(ns: bytes, wasm_path: bytes, expected_hash: bytes) -> bytes`

Reads `wasm_path`, verifies `expected_hash` against its BLAKE3-256 hex digest when non-empty, and
synthesizes the virtual `.trn.v.md` spec for `# <ns>`. Returns `[0, spec_bytes...]` on success or
`[1, utf8_error...]` on missing file, hash mismatch, or invalid Wasm binary.

- Returns `len(result) >= 1`

### `synthesize_wasm_module_file(ns: bytes, wasm_path: bytes, expected_hash: bytes) -> bytes`

Reads `wasm_path`, verifies `expected_hash` against its BLAKE3-256 hex digest when non-empty, and
lifts the Wasm binary into a native AOT Terrane library module `(module <ns> ...)` via
`runtime/wasm_aot/lift::lift_wasm_library`. Returns `[0, ir_bytes...]` on success or
`[1, utf8_error...]` on failure.

- Returns `len(result) >= 1`
