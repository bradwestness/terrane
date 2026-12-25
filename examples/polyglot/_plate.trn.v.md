# polyglot

Polyglot Terrane full-text documentation search engine importing a real Rust-compiled Lucene-style
search library (`wasm/search_engine.wasm`: BurntSushi `fst` v0.4.7 Finite State Transducer +
Levenshtein fuzzy automaton, `rust-stemmers` v1.2.0 Snowball Porter2 English stemmer, and Okapi
BM25 inverted index) via `## Wasm` and compiling it ahead-of-time into a single self-contained
native CLI + Pave web search executable.

## Permissions
- Only: `alloc, async, io, fs, clock, net, rng`

## Dependencies
- `std` (allow: `alloc, async, io, fs, clock, net, rng`)
- `ext/pave` (allow: `alloc, net`)
- `ext/http` (allow: `alloc, async, io, clock, fs, net, rng`)

## Wasm
- `search_engine` <- `wasm/search_engine.wasm` (blake3: `0098613c2fa2be79e71f2ff9ee334fac936d0f26f97f5098f392d29ef6caa9d7`)

## Assets
- `/static/` <- `assets/`

## Entrypoint
- `main`

## Limits
- Wasm size: <= 512 KB
- Memory: <= 8 MB
- Fuel: <= 50,000,000
- Overflow: checked
