# tools/terrane_mcp/main

Entrypoint for `terrane-mcp` (`mcp`, `lsp`, `gen`, `doc`, `init`, `openapi`, `wit`, `std list`, `plate inspect`).

## Permissions
- Only: `alloc, io, fs, smt, proc`

## Dependencies
- `std` (allow: `alloc, fs, proc`)
- `cli/argv` (allow: `alloc`)
- `cli/doc` (allow: `alloc, fs`)
- `cli/gen` (allow: `alloc`)
- `cli/init` (allow: `alloc, fs`)
- `cli/lsp` (allow: `alloc`)
- `cli/mcp` (allow: `alloc`)
- `cli/plate` (allow: `alloc, fs`)
- `cli/spec` (allow: `alloc`)
- `cli/workspace` (allow: `alloc, fs`)
- `compiler` (allow: `alloc`)
- `tools/common` (allow: `alloc, io, fs`)
- `tools/overlay` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `main() -> int`

Executes `mcp`, `doc`, `init`, `openapi`, `wit`, `std list`, and `plate inspect` on bare metal with
zero `net`, `http`, or `native/*` codegen.

- Returns `result >= 0`
