# `examples/polyglot` — Full-Text Documentation Search Engine (Rust `fst` + Snowball + BM25 AOT Wasm)

A real-world polyglot full-text search engine and live Pave/HTMX web UI demonstrating Terrane's
compile-time `## Wasm` streaming native AOT lifting and capability sandboxing.

Instead of binding C/Rust libraries through unsafe FFI or shipping runtime `.so`/`.dll` files,
`examples/polyglot` imports a real **Rust-compiled Lucene-style search engine**
(`wasm/search_engine.wasm`, 131 KB, pinned by BLAKE3-256) built from battle-tested `crates.io`
libraries:

- **BurntSushi [`fst`](https://crates.io/crates/fst) `v0.4.7`** — Apache Lucene-style Finite State
  Transducer vocabulary set + Levenshtein fuzzy edit-distance automaton for prefix autocomplete and
  typo-tolerant term suggestions (`"webassemby"` -> `["webassembly"]`, `"verificaton"` ->
  `["verification"]`).
- **[`rust-stemmers`](https://crates.io/crates/rust-stemmers) `v1.2.0`** — Official Snowball Porter2
  English stemmer (the same algorithm used by Apache Lucene and PostgreSQL) so querying `"proving
  verified memory"` matches `"proves"` and `"verification"`.
- **Okapi BM25 (`k1 = 1.2, b = 0.75`)** — Inverted index with 2x Lucene-style title field boost and
  matched-term context snippet extraction.

Terrane lifts and compiles `wasm/search_engine.wasm` **ahead-of-time into native x86-64 / ARM64
machine code** directly inside a single ~680 KB standalone executable across Linux, macOS, and
Windows—with zero interpreter and zero external runtime libraries.

## Architecture & Capability Sandbox

```text
examples/polyglot/
├── _plate.trn.v.md              # Plate manifest, BLAKE3-pinned ## Wasm, ## Assets, permissions
├── wasm/search_engine.wasm      # 131 KB zero-import Rust Core Wasm (fst + rust-stemmers + BM25)
├── engine.trn.v.md              # Pure `Only: alloc` Terrane wrapper over polyglot/wasm/search_engine
├── main.trn.v.md                # CLI + directory walker + Pave/HTMX web search server
├── views/                       # Compile-time verified Pave HTML templates (layout, results, hit)
├── assets/                      # Fingerprinted CSS + inline Lucide SVG icons
├── tests/polyglot_suite.trn.v.md# Native test suite (BM25 ranking, stemming, fuzzy FST, reset)
└── .trn/                        # Agent-authored hidden Terrane implementations
```

| Module | Capability Ceiling | What It Can / Cannot Do |
| --- | --- | --- |
| `polyglot/wasm/search_engine` | `Only: alloc` *(inferred)* | Zero Wasm imports. Mathematically **cannot** read files, open sockets, or access environment variables. |
| `polyglot/engine` | `Only: alloc` | Pure typed Terrane wrapper (`open`, `index_doc`, `commit`, `search_json`, `search_tsv`, `suggest_json`, `stem`). |
| `polyglot/main` | `Only: alloc, io, fs, clock, net` | Owns OS directory traversal (`--dir`), CLI formatting, and the Pave HTTP/1.1 server. |

## Verify, Test, Build, and Run

```bash
# 1. Verify Z3 contracts, BLAKE3 digest pin, Pave templates, and capability ceilings
terrane verify examples/polyglot

# 2. Run the native test suite (BM25 ranking, Snowball stemming, Levenshtein FST fuzzy search)
terrane test examples/polyglot

# 3. Compile into a single self-contained native binary
terrane build examples/polyglot --native -o polyglot

# 4. Run the built-in showcase
./polyglot

# 5. Index and search any real directory of Markdown/text files (e.g., Terrane's own docs/)
./polyglot search --dir docs "formal verification proofs"
./polyglot search --dir docs --json --limit 5 "io_uring multishot"
./polyglot suggest --dir docs "webassemby"
./polyglot stem "compiling"

# 6. Launch the live Pave + HTMX search-as-you-type web UI over docs/
./polyglot serve --dir docs --port 8080
# Open http://127.0.0.1:8080
# JSON APIs:
#   GET http://127.0.0.1:8080/api/search?q=formal+verification&limit=5
#   GET http://127.0.0.1:8080/api/suggest?q=verificaton
#   GET http://127.0.0.1:8080/healthz
```

### Sample Output (`./polyglot search --dir docs "formal verification proofs"`)

```text
1. [BM25 2.306] docs/Home.md
   h Plate's hidden `.trn/` folder, and Z3 formal proofs + runtime export guards + native bare-metal / WebAssembly execution verify every bound
2. [BM25 2.266] docs/Getting-Started.md
   s/.trn/ring_math.trn --json ```  ### 2. Formal SMT Verification with Z3  ```bash terrane prove examples/snippets/.trn/arena_sum.trn ```
3. [BM25 1.848] docs/Language-Reference.md
   s, capability effects, host operations, formal verification contracts, compilation targets, and compiler diagnostic codes.
```

### Cross-Compilation (Zero Extra Toolchains)

```bash
terrane build examples/polyglot --native --target linux-arm64 -o polyglot-linux-arm64
terrane build examples/polyglot --native --target macos-arm64 -o polyglot-macos-arm64
terrane build examples/polyglot --native --target windows-x86_64 -o polyglot.exe
```

## Reproducing `wasm/search_engine.wasm`

`wasm/search_engine.wasm` is compiled from a zero-import Rust `cdylib` crate depending on
`rust-stemmers = "1.2"` and `fst = { version = "0.4", default-features = false, features = ["levenshtein"] }`
(`opt-level = "s"`, `lto = true`, `panic = "abort"`, `strip = true`):

```bash
RUSTFLAGS="-C target-feature=-multivalue,-reference-types,-simd128" \
  cargo build --release --target wasm32-unknown-unknown
```

Exported C-ABI functions lifted into `polyglot/wasm/search_engine`:
`title_ptr`, `body_ptr`, `out_ptr`, `reset_index`, `index_doc`, `commit_index`, `doc_count`,
`term_count`, `search_bm25`, `search_tsv`, `suggest_terms`, and `stem_word`, pinned by BLAKE3-256 in
[`_plate.trn.v.md`](_plate.trn.v.md).
