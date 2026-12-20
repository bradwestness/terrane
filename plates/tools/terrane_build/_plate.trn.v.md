# tools/terrane_build

Capability-scoped zero-Rust native builder executable (`terrane-build`) handling `emit`, `build`,
`run`, `plate compose`, and `bootstrap` (plus internal silent `--native` and `--component` emission
for sibling tools).

Strictly isolated to `alloc, io, fs` — zero `smt`, zero `net`, zero `http`, and zero `db` code.
Sole binary in the `terrane` toolchain linking the target-isolated `native/*` backends.

## Permissions
- Only: `alloc, io, fs`

## Entrypoint
- `tools/terrane_build/main::main`

## Limits
- Wasm size: <= 1024 KB
- Memory: <= 64 MB
- Fuel: <= 500,000,000
- Max fn params: <= 12
- Max fn branches: <= 80
- Max loop depth: <= 4
- Max fn lines: <= 150
- Max file lines: <= 600
