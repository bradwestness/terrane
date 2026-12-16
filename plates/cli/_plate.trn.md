# cli

Self-hosted executable CLI and JSON-RPC 2.0 MCP protocol Plate for `terrane`, bundling
`cli/argv` (argument/flag parser, validator & TLV command router) and `cli/mcp` (JSON-RPC 2.0
framing, 8-tool MCP catalog & response envelope engine).

## Permissions
- Only: `console`

## Includes
- `cli/argv`
- `cli/mcp`
- `cli/workspace`

## Entrypoint
- `main`

## Limits
- Wasm size: <= 40 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
