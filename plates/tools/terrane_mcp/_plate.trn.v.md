# tools/terrane_mcp

Capability-scoped zero-Rust native MCP & developer-tools executable (`terrane-mcp`) handling
`mcp` (full 9/9 JSON-RPC 2.0 stdio compiler oracle), `doc`, `init`, `openapi`, `wit`, `std list`,
and `plate inspect`.

Strictly isolated to `alloc, io, fs, smt, proc` — zero `net`, zero `http`, and zero `native/*` codegen
(delegates `terrane_run` compilation to sibling `terrane-build` and `terrane_verify_file` to sibling
`terrane-verify`).

## Permissions
- Only: `alloc, io, fs, smt, proc`

## Entrypoint
- `tools/terrane_mcp/main::main`

## Limits
- Wasm size: <= 1024 KB
- Memory: <= 64 MB
- Fuel: <= 500,000,000
- Max fn params: <= 12
- Max fn branches: <= 80
- Max loop depth: <= 4
- Max fn lines: <= 150
- Max file lines: <= 600
