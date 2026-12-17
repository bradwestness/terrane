# cli

Self-hosted executable CLI and JSON-RPC 2.0 MCP protocol Plate for `terrane`, bundling
`cli/argv` (argument/flag parser, validator & TLV command router), `cli/mcp` (JSON-RPC 2.0
framing, 8-tool MCP catalog & response envelope engine), `cli/workspace` (path & summary
formatters), `cli/doc` (self-hosted Rustdoc-style HTML/CSS API documentation generator),
`cli/plate` (self-hosted Plate resolver, policy ceiling enforcer, and BLAKE3 Merkle engine),
and `cli/bootstrap` (self-hosted 3-stage fixed-point compiler bootstrapper), and `cli/verify`
(self-hosted verification, proof, and build orchestrator).

## Permissions
- Only: `console, fs, smt, wasm`

## Includes
- `cli/argv`
- `cli/mcp`
- `cli/workspace`
- `cli/doc`
- `cli/plate`
- `cli/bootstrap`
- `cli/verify`
- `cli/init`
- `cli/oci`
- `cli/component`
- `cli/spec`

## Entrypoint
- `main`

## Limits
- Wasm size: <= 512 KB
- Memory: <= 32 MB
- Fuel: <= 50,000,000
