# cli/plate/resolver

Resolves a standalone Terrane Plate (including recursive `## Includes` sub-plates with cycle
detection), composes ancestor `_plate.trn.md` policy ceilings, enforces capability ceilings
against parsed `.trn` function effects, resolves executable `## Entrypoint` declarations, and
computes deterministic `terrane-plate-v1` BLAKE3-256 Merkle roots inside WebAssembly.

## Dependencies
- `std` (allow: `alloc, fs`)
- `compiler` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `is_valid_namespace(ns: bytes) -> bool`

Returns `true` iff `ns` is a valid slash-separated lowercase Terrane Plate/module namespace (`[a-z][a-z0-9_]*` segments).

- Given `len(ns) <= 256`

| ns | returns |
| --- | --- |
| "std" | true |
| "std/core/cursor" | true |
| "cli/plate/resolver" | true |
| "" | false |
| "/leading" | false |
| "trailing/" | false |
| "a//b" | false |
| "123bad" | false |
| "Upper" | false |

### `resolve_plate_at(root_prefix: bytes, plate_name: bytes) -> bytes`

Resolves `plate_name` inside the optional VFS mount prefix `root_prefix` (`""` for the root directory, or e.g. `"r0"` for multi-root discovery) and returns either `[0, tlv_plan...]` on success or `[1, utf8_error...]` on failure. Member `spec_rel` / `module_rel` paths in the TLV carry `root_prefix` when non-empty.

- Given `len(root_prefix) <= 64 and len(plate_name) <= 256`
- Returns `len(result) >= 1`

| root_prefix | plate_name | returns |
| --- | --- | --- |
| "" | "" | b"\x01invalid plate namespace ''" |
| "r0" | "missing" | b"\x01plate 'missing' directory 'missing' does not exist" |

### `resolve_plate(plate_name: bytes) -> bytes`

Resolves `plate_name` inside the capability-confined filesystem root and returns either `[0, tlv_plan...]` on success or `[1, utf8_error...]` on failure. An explicit `## Entrypoint` without `::<fn>` defaults to `main`, and a plate without `## Entrypoint` resolves `main.trn.md::main` by convention.

- Given `len(plate_name) <= 256`
- Returns `len(result) >= 1`

| plate_name | returns |
| --- | --- |
| "" | b"\x01invalid plate namespace ''" |
| "123bad" | b"\x01invalid plate namespace '123bad'" |
| "missing" | b"\x01plate 'missing' directory 'missing' does not exist" |
