# tools/terrane_build/main

Entrypoint for `terrane-build` (`emit`, `build`, `bundle`, `install`, `run`, `profile`, `symbolize`, `clean`, `plate compose`, `bootstrap`, and internal
`__emit_native` / `__emit_component` sibling helpers).

## Permissions
- Only: `alloc, async, io, clock, fs, proc`

## Dependencies
- `std` (allow: `alloc, async, clock, fs, proc`)
- `cli/argv` (allow: `alloc`)
- `cli/component` (allow: `alloc`)
- `cli/oci` (allow: `alloc`)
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

Executes `emit`, `build`, `run`, `profile`, `plate compose`, `bootstrap`, or internal silent sibling emission
(`__emit_native` / `__emit_component`) on bare metal with zero `smt`, `net`, `http`, or `db` permissions.
Native `build --native`, `emit --native`, `run`, and `profile` verify their spec/contracts via sibling
`terrane-verify` by default unless `--no-verify` is explicitly passed. `build --native --profile` /
`emit --native --profile` and `profile` instrument native binaries with `SIGPROF` sampling and exact
arena allocation tracking, supporting `--hz`, `--top`, `--folded`, `--svg` flamegraphs, and `--json`.

- Returns `result >= 0`
