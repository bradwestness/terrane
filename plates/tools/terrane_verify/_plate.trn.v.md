# tools/terrane_verify

Capability-scoped zero-Rust native verifier executable (`terrane-verify`) handling `lint`, `check`,
`prove`, `verify`, `test`, `plate verify`, `lex`, `parse`, `graph`, and `oracle <grammar|eval>`
(plus internal `__verify_file_json` for `terrane-mcp`).

Strictly isolated to `alloc, async, io, clock, fs, smt, proc` — zero `net`, zero `http`, and zero `native/*` codegen
(delegates native test/scenario harness compilation to sibling `terrane-build`).

## Permissions
- Only: `alloc, async, io, clock, fs, smt, proc`

## Entrypoint
- `tools/terrane_verify/main::main`

## Limits
- Wasm size: <= 1152 KB
- Memory: <= 64 MB
- Fuel: <= 500,000,000
- Max fn params: <= 12
- Max fn branches: <= 80
- Max loop depth: <= 4
- Max fn lines: <= 150
- Max file lines: <= 600
