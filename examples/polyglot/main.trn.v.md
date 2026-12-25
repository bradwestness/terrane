# polyglot/main

CLI and Pave web search entrypoint composing the pure `Only: alloc` Rust full-text search
engine (`polyglot/engine` -> `wasm/search_engine.wasm`: BurntSushi `fst` + `rust-stemmers` Snowball
Porter2 + Okapi BM25) with Terrane's filesystem walker, CLI argument parser, and standalone HTTP/1.1
server.

## Permissions
- Only: `alloc, async, io, fs, clock, net, rng`

## Dependencies
- `std` (allow: `alloc, async, io, fs, clock, net, rng`)
- `ext/pave` (allow: `alloc, net`)
- `ext/http` (allow: `alloc, async, io, clock, fs, net, rng`)

## Limits
- Wasm size: <= 512 KB
- Memory: <= 8 MB
- Fuel: <= 50,000,000
- Overflow: checked

## Behavior

### `main(args: string) -> int`

CLI and web search entrypoint supporting `search [--dir <path>] [--json] [--limit N] <query>`
(Okapi BM25 full-text search with Snowball Porter2 stemming and snippets), `suggest [--dir <path>]
[--dist 1|2] [--limit N] <term>` (BurntSushi `fst` prefix and Levenshtein fuzzy autocomplete),
`stem <word>` (Snowball Porter2 English stemming), `serve [--dir <path>] [--host 127.0.0.1]
[--port 8080]` (live Pave search-as-you-type web UI with `/api/search`, `/api/suggest`, and
`/healthz`), or no arguments for a built-in showcase demo.

- Unchecked: `example application I/O or stateful demo handler`
