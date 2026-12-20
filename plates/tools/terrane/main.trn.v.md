# tools/terrane/main

Thin CLI router entrypoint for the zero-Rust `terrane` toolchain.

## Permissions
- Only: `alloc, io, fs`

## Dependencies
- `std` (allow: `alloc`)
- `cli/argv` (allow: `alloc`)
- `tools/common` (allow: `alloc, io, fs`)

## Limits
- Overflow: checked

## Behavior

### `main() -> int`

Parses OS command-line arguments via `cli/argv/router::parse_argv`, handles `--help`/`--version`/usage errors directly, and dispatches every valid command to its owning capability-scoped sibling executable (`terrane-verify`, `terrane-build`, `terrane-net`, or `terrane-mcp`).

- Returns `result >= 0`
