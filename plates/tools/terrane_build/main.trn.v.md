# tools/terrane_build/main

Entrypoint for `terrane-build` (`emit`, `build`, `run`, `plate compose`, `bootstrap`, and internal
`__emit_native` / `__emit_component` sibling helpers).

## Permissions
- Only: `alloc, io, clock, fs, proc`

## Dependencies
- `std` (allow: `alloc, clock, fs, proc`)
- `cli/argv` (allow: `alloc`)
- `cli/component` (allow: `alloc`)
- `cli/http` (allow: `alloc`)
- `cli/plate` (allow: `alloc, fs`)
- `cli/spec` (allow: `alloc`)
- `compiler` (allow: `alloc`)
- `native` (allow: `alloc`)
- `runtime/wasm` (allow: `alloc, io, fs`)
- `runtime/wasm_aot` (allow: `alloc`)
- `tools/common` (allow: `alloc, io, fs`)
- `tools/overlay` (allow: `alloc`)
- `tools/plate_link` (allow: `alloc, io, fs`)

## Limits
- Overflow: checked

## Behavior

### `main() -> int`

Executes `emit`, `build`, `run`, `plate compose`, `bootstrap`, or internal silent sibling emission
(`__emit_native` / `__emit_component`) on bare metal with zero `smt`, `net`, `http`, or `db` permissions.
Native `build --native`, `emit --native`, and `run` verify their spec/contracts via sibling
`terrane-verify` by default unless `--no-verify` is explicitly passed.

- Returns `result >= 0`
