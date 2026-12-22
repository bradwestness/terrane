# tools/terrane_net

Capability-scoped zero-Rust native network & dev-watcher executable (`terrane-net`) handling
`serve`, `dev`, `fetch`, `plate push`, `plate pull`, and `upgrade`.

This is the **sole** binary in the `terrane` toolchain with `net` and `http` permissions. It
contains zero `smt` solver code and zero `native/*` codegen (delegating `--verify` to sibling
`terrane-verify` and server/component compilation to sibling `terrane-build`).

## Permissions
- Only: `alloc, io, fs, clock, net, http, proc`

## Entrypoint
- `tools/terrane_net/main::main`

## Limits
- Wasm size: <= 1024 KB
- Memory: <= 64 MB
- Fuel: <= 500,000,000
- Max fn params: <= 12
- Max fn branches: <= 80
- Max loop depth: <= 4
- Max fn lines: <= 150
- Max file lines: <= 600
