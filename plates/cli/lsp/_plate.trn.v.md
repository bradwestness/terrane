# cli/lsp

Self-hosted Language Server Protocol (LSP) framing, URI/path codecs, JSON-RPC 2.0 response
builders, and VerifiedMark / `.trn` / Pave `views/*` symbol indexing & contract hover engine for
`terrane lsp`.

## Permissions
- Only: `alloc`

## Dependencies
- `std` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 1 MB
- Fuel: <= 1,000,000
- Max fn params: <= 10
- Max fn branches: <= 45
- Max file lines: <= 600
