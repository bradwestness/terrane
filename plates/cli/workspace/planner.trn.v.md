# cli/workspace/planner

Self-hosted recursive directory verification planner: discovers `.trn.v.md` specs and `.trn`
modules across confined `specs/` and `src/` mounts, indexes declared `(module <name>)` names
and normalized relative stems (stripping `.trn/` segments), loads and validates ancestor
`_plate.trn.v.md` policy chains, composes monotonic capability and budget ceilings via
`compiler/plate_linker::apply_policy_ceiling`, allows spec-only `## Interface` specs without a
`.trn` file (flagging forbidden implementations at stage `interface`), and resolves each spec
to its target module with ambiguity and missing-module diagnostics.

## Permissions
- Only: `alloc, fs`

## Dependencies
- `std` (allow: `alloc, fs`)
- `compiler` (allow: `alloc`)
- `cli/workspace` (allow: `alloc, fs`)

## Limits
- Overflow: checked

## Behavior

### `plan_workspace(specs_label: bytes, src_label: bytes) -> bytes`

Walks virtual mounts `specs` and `src`, validates ancestor `_plate.trn.v.md` policy files, composes
monotonic capability, resource-budget, SMT overflow mode, and structural complexity ceilings for
every discovered `.trn.v.md` spec, resolves matching `.trn` modules by unique module name or
normalized relative stem, and returns a TLV plan `[0, u32 policies_loaded, u32 spec_count, ...]`
(with each entry carrying effective capabilities, wasm/arena/fuel budgets, the 5 complexity
limits, and a 1-byte `is_interface` flag) or a hard-error payload `[1, utf8_msg...]`.

- Given `len(specs_label) <= 2048 and len(src_label) <= 2048`
- Returns `len(result) >= 1`

#### Case "empty workspace returns hard error"
- specs_label: "specs"
- src_label: "src"
- returns: b"\x01no .trn.v.md files found under 'specs'"
