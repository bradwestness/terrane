# polyglot/engine

Pure `Only: alloc` Terrane wrapper around the BLAKE3-pinned Rust full-text search engine
(`wasm/search_engine.wasm` -> `polyglot/wasm/search_engine`: BurntSushi `fst` v0.4.7 +
`rust-stemmers` v1.2.0 Snowball Porter2 + Okapi BM25). Strictly capability-confined to memory
allocation only (zero `io`, `fs`, or `net` access).

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 256 KB
- Memory: <= 2 MB
- Fuel: <= 50,000,000
- Overflow: checked

## Behavior

### `open() -> SearchEngine`

Instantiates a fresh ahead-of-time compiled Rust search engine instance (`polyglot/wasm/search_engine`)
and caches its guest linear-memory I/O buffer pointers (`title_ptr`, `body_ptr`, `out_ptr`).

- Unchecked: `example application I/O or stateful demo handler`

### `reset(eng: SearchEngine) -> unit`

Clears all indexed documents, postings lists, and the compiled `fst` automaton inside `eng`.

- Unchecked: `example application I/O or stateful demo handler`

### `index_doc(eng: SearchEngine, doc_id: int, title: bytes, body: bytes) -> int`

Indexes a document `(doc_id, title, body)` into the Snowball-stemmed inverted index (applying a 2x
Lucene-style title boost). Returns the total indexed document count (`>= 0`) or `-1` on error.

- Unchecked: `example application I/O or stateful demo handler`

### `commit(eng: SearchEngine) -> int`

Compiles the indexed vocabulary into a compressed BurntSushi `fst::Set` Finite State Transducer for
fast prefix and Levenshtein fuzzy autocomplete. Returns unique vocabulary term count (`>= 0`).

- Unchecked: `example application I/O or stateful demo handler`

### `doc_count(eng: SearchEngine) -> int`

Returns the number of indexed documents (`>= 0`).

- Unchecked: `example application I/O or stateful demo handler`

### `term_count(eng: SearchEngine) -> int`

Returns the number of unique unstemmed vocabulary terms (`>= 0`).

- Unchecked: `example application I/O or stateful demo handler`

### `search_json(eng: SearchEngine, query: bytes, limit: int) -> bytes`

Runs Okapi BM25 (`k1 = 1.2, b = 0.75`) over the Snowball-stemmed inverted index and returns a JSON
array `[{"id":...,"score":...,"title":"...","snippet":"..."}]` sorted by descending relevance.

- Unchecked: `example application I/O or stateful demo handler`

### `search_tsv(eng: SearchEngine, query: bytes, limit: int) -> bytes`

Runs Okapi BM25 search and returns newline-delimited TSV rows (`id\tscore\ttitle\tsnippet\n`) for
zero-overhead CLI and Pave HTML rendering.

- Unchecked: `example application I/O or stateful demo handler`

### `suggest_json(eng: SearchEngine, prefix: bytes, max_dist: int, limit: int) -> bytes`

Queries the compiled BurntSushi `fst::Set` for exact prefix matches followed by Levenshtein fuzzy
matches (`0 <= max_dist <= 2`), returning a JSON string array `["term1","term2",...]`.

- Unchecked: `example application I/O or stateful demo handler`

### `stem(eng: SearchEngine, word: bytes) -> bytes`

Applies the Snowball Porter2 English stemmer to `word` and returns its canonical stem.

- Unchecked: `example application I/O or stateful demo handler`
