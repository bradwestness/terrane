# tools/terrane_verify/scenarios

Fail-closed VerifiedMark scenario, property, stateful, simulate, fuzz, and resource-budget (`Memory`
and `Fuel`) harness compiler & runner for `terrane-verify`.

## Permissions
- Only: `alloc, io, fs, proc`

## Dependencies
- `std` (allow: `alloc, fs, proc`)
- `cli/argv` (allow: `alloc`)
- `cli/spec` (allow: `alloc`)
- `compiler` (allow: `alloc`)
- `tools/common` (allow: `alloc, io, fs`)
- `tools/overlay` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `run_native_spec_scenarios(spec_src: bytes, linked_src: bytes, mod_cap_mask: int, eff_arena: int, eff_fuel: int, out: buf, wit_sb: std/alloc/str_buf::StrBuf, err_sb: std/alloc/str_buf::StrBuf) -> bool`

Compiles and executes all declared scenarios, properties, state machines, simulate blocks, and fuzz
properties in `spec_src` against `linked_src`, enforcing `Memory` and `Fuel` ceilings and failing
closed if any declared scenario is skipped or falsified.

- Given `len(out) >= 5`
