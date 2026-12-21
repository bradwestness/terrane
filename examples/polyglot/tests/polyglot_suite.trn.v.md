# polyglot/tests/polyglot_suite

Native test suite verifying the AOT-compiled Rust Lucene-style search engine (`polyglot/engine` ->
`wasm/search_engine.wasm`: BurntSushi `fst` + `rust-stemmers` Snowball Porter2 + Okapi BM25) under
strict `Only: alloc` confinement.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `polyglot` (allow: `alloc`)

## Limits
- Wasm size: <= 512 KB
- Memory: <= 8 MB
- Fuel: <= 50,000,000
- Overflow: checked

## Tests

### `test_bm25_stemming_and_fst_fuzzy() -> bool`

Indexes a multi-document corpus into the AOT-compiled Rust `search_engine.wasm` library and asserts:
1. Snowball Porter2 stemming (`running` -> `run`, `proving` -> `prove`, `verification` -> `verif`).
2. Okapi BM25 ranks the most relevant document first even when query terms use inflected forms.
3. BurntSushi `fst` Levenshtein fuzzy search suggests `"verification"` for typo `"verificaton"`.
4. `reset` clears all docs and terms cleanly.
