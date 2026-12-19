# tools/terrane_net/main

Entrypoint for `terrane-net` (`serve`, `plate push`, `plate pull`, and `upgrade`).

## Permissions
- Only: `alloc, io, fs, net, http`

## Dependencies
- `std` (allow: `alloc, fs`)
- `cli/argv` (allow: `alloc`)
- `cli/http` (allow: `alloc`)
- `cli/oci` (allow: `alloc, fs`)
- `cli/plate` (allow: `alloc, fs`)
- `cli/spec` (allow: `alloc`)
- `compiler` (allow: `alloc`)
- `tools/common` (allow: `alloc, io, fs`)
- `tools/plate_link` (allow: `alloc, io, fs`)
- `tools/overlay` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `main() -> int`

Executes `serve`, `plate push`, `plate pull`, and `upgrade` on bare metal with zero `smt` or
`native/*` codegen.

- Returns `result >= 0`
