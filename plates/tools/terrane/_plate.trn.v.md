# tools/terrane

Thin zero-Rust native CLI router/shim on `PATH` for the capability-scoped `terrane` toolchain.
Handles `--help`, `--version`, and flag/argument validation in-process via `cli/argv/router`, then
dispatches every subcommand to its least-privilege sibling binary (`terrane-verify`,
`terrane-build`, `terrane-net`, or `terrane-mcp`) via `(host fs.self_exe)` + `(host fs.exec_args)`.

Contains zero compiler passes, zero native codegen, zero `smt`, zero `net`, and zero `http`.

## Permissions
- Only: `alloc, io, fs`

## Entrypoint
- `tools/terrane/main::main`

## Limits
- Wasm size: <= 128 KB
- Memory: <= 16 MB
- Fuel: <= 50,000,000
- Max fn params: <= 8
- Max fn branches: <= 30
- Max loop depth: <= 3
- Max fn lines: <= 100
- Max file lines: <= 200
