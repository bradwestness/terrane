# tools

Capability-scoped native tool suite for the zero-Rust `terrane` toolchain, replacing the
monolithic `terrane_native` binary with five small, least-privilege native executables:

- `tools/terrane` (`terrane`) — thin CLI router/shim on `PATH` (`alloc, io, fs`; zero compiler, codegen, `smt`, or `net`)
- `tools/terrane_verify` (`terrane-verify`) — `lint`, `check`, `prove`, `verify`, `test`, `plate verify`, `lex`, `parse`, `graph` (`alloc, async, io, clock, fs, smt, proc`; zero `net`/`http` or native codegen)
- `tools/terrane_build` (`terrane-build`) — `emit`, `build`, `run`, `plate compose`, `bootstrap` (`alloc, async, io, clock, fs, proc`; zero `smt`/`net`/`http`/`db`; sole owner of `native/*` codegen)
- `tools/terrane_net` (`terrane-net`) — `serve`, `dev`, `plate push|pull`, `upgrade` (`alloc, io, fs, clock, net, http, proc`; sole binary with `net`/`http`, zero `smt` or native codegen)
- `tools/terrane_mcp` (`terrane-mcp`) — `mcp`, `doc`, `init`, `openapi`, `wit`, `std list`, `plate inspect` (`alloc, io, fs, smt, proc`; zero `net`/`http` or native codegen)

## Permissions
- Only: `alloc, async, io, fs, clock, smt, net, http, proc`

## Limits
- Wasm size: <= 1280 KB
- Memory: <= 64 MB
- Fuel: <= 500,000,000
- Max fn params: <= 12
- Max fn branches: <= 80
- Max loop depth: <= 4
- Max fn lines: <= 150
- Max file lines: <= 600
