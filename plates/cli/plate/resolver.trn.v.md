# cli/plate/resolver

Resolves a standalone Terrane Plate (directory Plate or single-module `<ns>.trn.v.md` target,
including recursive `## Includes` sub-plates with cycle detection, virtual `<plate>/assets`
modules synthesized in memory from `## Assets` mounts, virtual `<plate>/views/<name>`
modules compiled in memory from `views/*` templates, and virtual `<plate>/wasm/<alias>`
native AOT library modules lifted from `## Wasm` imports), composes ancestor
`_plate.trn.v.md` policy ceilings, enforces capability ceilings against parsed `.trn` function
effects, skips spec-only `## Interface` members (rejecting forbidden `.trn` implementations for
them), resolves executable `## Entrypoint` declarations, and computes deterministic
`terrane-plate-v1` BLAKE3-256 Merkle roots inside WebAssembly.

## Dependencies
- `std` (allow: `alloc, fs`)
- `compiler` (allow: `alloc`)
- `cli/plate` (allow: `alloc, fs`)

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

- Given `len(root_prefix) <= 1024 and len(plate_name) <= 256`
- Returns `len(result) >= 1`

| root_prefix | plate_name | returns |
| --- | --- | --- |
| "" | "" | b"\x01invalid plate namespace ''" |
| "r0" | "missing" | b"\x01plate 'missing' directory 'missing' does not exist" |

### `resolve_plate(plate_name: bytes) -> bytes`

Resolves `plate_name` inside the capability-confined filesystem root and returns either `[0, tlv_plan...]` on success or `[1, utf8_error...]` on failure. An explicit `## Entrypoint` without `::<fn>` defaults to `main`, and a plate without `## Entrypoint` resolves `main.trn.v.md::main` by convention.

- Given `len(plate_name) <= 256`
- Returns `len(result) >= 1`

| plate_name | returns |
| --- | --- |
| "" | b"\x01invalid plate namespace ''" |
| "123bad" | b"\x01invalid plate namespace '123bad'" |
| "missing" | b"\x01plate 'missing' directory 'missing' does not exist" |

### `compute_runtime_sandbox_mask(cap_flags: int) -> int`

Derives the Wasmtime runtime capability allowlist bitmask (`0..=16383`) from packed `cap_flags` (`has_allowlist | (allow << 1) | (deny << 17)`), or `-1` when unconstrained.

- Returns `result == -1 or (0 <= result <= 16383)`

| cap_flags | returns |
| --- | --- |
| 0 | -1 |
| 1 | 0 |
| 7 | 3 |
| 262144 | 8189 |
| 262151 | 1 |

### `discover_executable_plates() -> bytes`

Scans the mounted plates root once via `std/fs/file::list_files`, resolves every candidate plate directory containing `_plate.trn.v.md` or `main.trn.v.md`, and returns `[0, u32 count, (u32-str name)...]` in sorted lexicographic order.

- Returns `len(result) >= 5`

| returns |
| --- |
| b"\x00\x00\x00\x00\x00" |
