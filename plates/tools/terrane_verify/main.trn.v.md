# tools/terrane_verify/main

Entrypoint for `terrane-verify` (`lint`, `check`, `prove`, `verify`, `test`, `plate verify`, `lex`,
`parse`, `graph`, and internal `__verify_file_json`).

## Permissions
- Only: `alloc, io, fs, smt, proc`

## Dependencies
- `std` (allow: `alloc, fs, proc`)
- `cli/argv` (allow: `alloc`)
- `cli/plate` (allow: `alloc, fs`)
- `cli/spec` (allow: `alloc`)
- `cli/verify` (allow: `alloc, fs`)
- `cli/workspace` (allow: `alloc, fs`)
- `compiler` (allow: `alloc`)
- `tools/common` (allow: `alloc, io, fs`)
- `tools/plate_link` (allow: `alloc, io, fs`)
- `tools/overlay` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `main() -> int`

Executes `lint`, `check`, `prove`, `verify`, `test`, `plate verify`, `lex`, `parse`, `graph`, or
internal `__verify_file_json` / `__verify_quiet` / `__prove_quiet` on bare metal with zero `net`, `http`, or `native/*` codegen.

- Returns `result >= 0`
