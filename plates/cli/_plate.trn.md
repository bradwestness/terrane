# cli

Self-hosted executable CLI and JSON-RPC 2.0 MCP protocol Plate for `terrane`, bundling
`cli/argv` (argument/flag parser, validator & TLV command router), `cli/mcp` (JSON-RPC 2.0
framing, 8-tool MCP catalog & response envelope engine), `cli/workspace` (path & summary
formatters), `cli/doc` (self-hosted Rustdoc-style HTML/CSS API documentation generator), and
`cli/plate` (self-hosted Plate resolver, policy ceiling enforcer, and BLAKE3 Merkle engine).

## Permissions
- Only: `console, fs`

## Includes
- `cli/argv`
- `cli/mcp`
- `cli/workspace`
- `cli/doc`
- `cli/plate`

## Entrypoint
- `main`

## Limits
- Wasm size: <= 256 KB
- Memory: <= 4 MB
- Fuel: <= 5,000,000
