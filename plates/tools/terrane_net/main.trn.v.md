# tools/terrane_net/main

Entrypoint for `terrane-net` (`serve`, `dev`, `fetch`, `outdated`, `update`, `audit`, `plate push`, `plate pull`, and `upgrade`).

## Permissions
- Only: `alloc, io, fs, clock, net, http, proc`

## Dependencies
- `std` (allow: `alloc, fs, clock, net, proc`)
- `cli/argv` (allow: `alloc`)
- `cli/gen` (allow: `alloc`)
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

Executes `serve`, `dev`, `plate push`, `plate pull`, and `upgrade` on bare metal with zero `smt` or
`native/*` codegen.

- Returns `result >= 0`
