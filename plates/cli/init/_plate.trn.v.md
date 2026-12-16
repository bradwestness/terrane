# cli/init

Self-hosted project scaffolding (`terrane init`) and standard library catalog discovery
(`terrane std list` and MCP `terrane_std_catalog`) running inside capability-confined `cli.wasm`.

## Permissions
- Only: `alloc, fs`

## Limits
- Wasm size: <= 128 KB
- Memory: <= 32 MB
- Fuel: <= 50,000,000
