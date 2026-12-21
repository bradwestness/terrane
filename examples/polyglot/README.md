# Polyglot WebAssembly Libraries (`examples/polyglot`)

Demonstrates Terrane's compile-time `## Wasm` library import system: any Plate can declare `.wasm`
libraries (compiled from Rust, C, Zig, Go, or any other language targeting Core Wasm 1.0 or WASI
Preview 1) in `_plate.trn.v.md`, optionally pin them with a `blake3:` digest, and import them as
typed `<plate>/wasm/<alias>` Terrane modules compiled **ahead-of-time to native machine code**.

## What This Example Imports

1. **`wasm/text_kit.wasm`** (`1,106 B`, pure `#![no_std]` Rust, zero imports)
   - Terrane automatically synthesizes `Only: alloc` for `polyglot/wasm/text_kit`.
   - Imported by `polyglot/text` (`Only: alloc`), exposing `slugify_text`, `count_words`,
     `edit_distance`, and `hash_fnv1a` with live VerifiedMark example tables checked during
     `terrane verify`.
2. **`wasm/wasi_kv.wasm`** (`1,149 B`, `#![no_std]` Rust calling `wasi_snapshot_preview1`)
   - Terrane automatically synthesizes `Only: alloc, io, fs` for `polyglot/wasm/wasi_kv` and
     enforces capability confinement against the Plate's `## Permissions` ceiling.
   - Imported by `polyglot/main`, demonstrating sandboxed WASI preopen file `put`/`get`/`del`,
     read-only mount enforcement (`fs_ro = true` -> `EPERM = 69`), and `../` path-traversal
     rejection (`ENOTCAPABLE = 76`).

## Verify, Test, and Build Native

```bash
# Z3-prove Terrane boundaries and run VerifiedMark examples against lifted Rust Wasm
terrane verify examples/polyglot/text.trn.v.md
terrane verify examples/polyglot/main.trn.v.md

# Run the native test suite (pure + WASI sandboxed KV tests)
terrane test examples/polyglot

# Compile into a single self-contained native binary (zero interpreter, zero .so/.dll deps)
terrane build examples/polyglot --native -o polyglot
./polyglot
./polyglot slug "Hello, Polyglot World!"
./polyglot dist kitten sitting
mkdir -p /tmp/kv-demo && ./polyglot kv-demo /tmp/kv-demo

# Cross-compile to macOS arm64 or Windows x86_64 from Linux
terrane build examples/polyglot --native --target macos-arm64 -o polyglot-macos
terrane build examples/polyglot --native --target windows-x86_64 -o polyglot.exe
```

## Reproducing the Rust `.wasm` Libraries

Both `.wasm` binaries were compiled from compact `#![no_std]` Rust (`rustc --edition 2024
--target wasm32-unknown-unknown --crate-type cdylib -C opt-level=s
-C target-feature=-multivalue,-reference-types`) and pinned by BLAKE3-256 digest in
`_plate.trn.v.md`:

- `text_kit.wasm`: exports `buf_ptr`, `out_ptr`, `fnv1a_32`, `word_count`, `slugify`, `levenshtein`.
- `wasi_kv.wasm`: imports `wasi_snapshot_preview1::{path_open, fd_read, fd_write, fd_close, path_unlink_file}` and exports `path_ptr`, `val_ptr`, `kv_put`, `kv_get`, `kv_del`.
