# tools/terrane_build

Capability-scoped zero-Rust native builder executable (`terrane-build`) handling `emit`, `build`,
`run`, `profile`, `clean`, `plate compose`, and `bootstrap` (plus internal silent `--native` and `--component` emission
for sibling tools).

Strictly isolated to `alloc, async, io, clock, fs, proc` — zero `smt`, zero `net`, zero `http`, and zero `db` code.
Sole binary in the `terrane` toolchain linking the target-isolated `native/*` backends.

## Permissions
- Only: `alloc, async, io, clock, fs, proc`

## Entrypoint
- `tools/terrane_build/main::main`

## Limits
- Wasm size: <= 1280 KB
- Memory: <= 64 MB
- Fuel: <= 500,000,000
- Max fn params: <= 12
- Max fn branches: <= 80
- Max loop depth: <= 4
- Max fn lines: <= 150
- Max file lines: <= 600
