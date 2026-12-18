# terrane_native/main

Standalone zero-Rust native `terrane` CLI entrypoint supporting `--help`, `--version`, `lex`,
`parse`, `check`, `prove` (via direct-kernel POSIX `smt.z3`), recursive `lint <dir|file>` (via
direct-kernel `fs.list`), `verify <spec> [<mod>]`, `emit` (`.wasm`), `emit --native`
(directly executable `0755` ARM64 Mach-O & Linux x86-64 ELF64 binaries), and `mcp`
(JSON-RPC 2.0 stdio MCP compiler-oracle server via `cli/mcp/proto`).

## Permissions
- Only: `alloc, io, fs, smt`

## Dependencies
- `std` (allow: `alloc`)
- `cli/argv` (allow: `alloc`)
- `cli/mcp` (allow: `alloc`)
- `compiler` (allow: `alloc`)
- `native` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `main() -> int`

Reads OS command-line arguments via `(host io.args)`, dispatches through `cli/argv/router::parse_argv`,
and executes `lex`, `parse`, `check`, `prove`, `lint`, `emit` (`.wasm`), and `emit --native` directly
on bare metal without Rust or Wasmtime.

- Returns `result >= 0`
