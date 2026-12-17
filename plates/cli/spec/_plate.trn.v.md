# cli/spec

Self-hosted Executable Markdown (`.trn.v.md`) specification hydrator, typed value/constant
resolver, and stateful `#### Scenario:` / `### Case` / `### Examples` / `### State Machine` /
`### Simulate` / `#### Fuzz` parser composing `compiler/{spec_parser,spec_values,spec_verify,orchestrator,plate_linker}`.

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 256 KB
- Memory: <= 16 MB
- Fuel: <= 50,000,000
