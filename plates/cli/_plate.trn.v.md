# cli

Self-hosted executable CLI and JSON-RPC 2.0 MCP protocol Plate for `terrane`, bundling
`cli/argv` (argument/flag parser, validator & TLV command router), `cli/mcp` (JSON-RPC 2.0
framing, MCP catalog & response envelope engine), `cli/workspace` (path, workspace planner,
BLAKE3 graph & summary formatters), `cli/doc` (Rustdoc-style HTML/CSS API documentation
generator), `cli/plate` (Plate resolver, policy ceiling enforcer & BLAKE3 Merkle engine),
`cli/bootstrap` (3-stage fixed-point compiler bootstrapper), `cli/verify` (verification, proof &
build orchestrator), `cli/init` (project scaffolder & `std/` catalog), `cli/oci` (USTAR tar &
OCI reference codecs), `cli/component` (WebAssembly Component Model emitter & composer), `cli/spec` (VerifiedMark
`.trn.v.md` specification hydrator & IR metadata decoder), and `cli/http` (HTTP/1.1 wire,
route validator & OCI client codecs).

## Permissions
- Only: `alloc, io, fs, http, smt, wasm`

## Includes
- `cli/argv`
- `cli/mcp`
- `cli/lsp`
- `cli/workspace`
- `cli/doc`
- `cli/plate`
- `cli/bootstrap`
- `cli/verify`
- `cli/init`
- `cli/oci`
- `cli/component`
- `cli/spec`
- `cli/http`

## Entrypoint
- `main`

## Limits
- Wasm size: <= 1536 KB
- Memory: <= 32 MB
- Fuel: <= 50,000,000
- Max fn params: <= 32
- Max fn branches: <= 75
- Max fn lines: <= 380
- Max file lines: <= 2,500
