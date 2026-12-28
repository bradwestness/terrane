# tools/terrane_verify/main

Entrypoint for `terrane-verify` (`lint`, `check`, `prove`, `verify`, `coverage`, `test`, `plate verify`, `lex`,
`parse`, `graph`, `oracle`, and internal `__verify_file_json`).

## Permissions
- Only: `alloc, async, io, clock, fs, smt, proc`

## Dependencies
- `std` (allow: `alloc, async, clock, fs, proc`)
- `cli/argv` (allow: `alloc`)
- `cli/oracle` (allow: `alloc`)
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

Executes `lint`, `check`, `prove`, `verify`, `test`, `plate verify`, `lex`, `parse`, `graph`,
`oracle <grammar|eval>`, or internal `__verify_file_json` / `__verify_quiet` / `__prove_quiet`
on bare metal with zero `net`, `http`, or `native/*` codegen.

- Returns `result >= 0`
