# tools/plate_link/build

Multi-module Plate resolution (`normalize_plate_name`, `extract_entrypoint_paths`), `## Dependencies` + `## Bindings` link-request serialization (`build_link_request`, `build_link_request_for_spec`), and full linked-source loader (`load_linked_plate_src`).

## Permissions
- Only: `alloc, io, fs`

## Dependencies
- `std` (allow: `alloc, fs`)
- `cli/argv` (allow: `alloc`)
- `cli/plate` (allow: `alloc, fs`)
- `compiler` (allow: `alloc`)
- `tools/common` (allow: `alloc, io, fs`)
- `tools/plate_link/requests` (allow: `alloc, fs`)

## Limits
- Overflow: checked

## Behavior

### `skip_u32_field(b: bytes, pos: int) -> int`

Skips a `u32_le`-length-prefixed byte slice at `b[pos..]`, returning the next offset or `-1` on error.

- Returns `-1 <= result <= len(b)`

### `normalize_plate_name(raw: bytes) -> bytes`

Strips a leading `"plates/"` prefix and trailing `'/'` characters from `raw`.

- Returns `len(result) >= 0`

### `build_link_request(spec_src: bytes, mod_src: bytes) -> bytes`

Builds a `cli/plate/linker::link_module` request TLV from `(spec_src, mod_src)` with `root_count = 0`.

### `build_link_request_for_spec(spec_path: bytes, spec_src: bytes, mod_src: bytes) -> bytes`

Builds a `link_module` request TLV plus trailing `## Bindings` collected from `spec_src` and ancestor `_plate.trn.v.md` manifests.

### `resolve_plate_plan(target: bytes) -> bytes`

Resolves a Plate directory (`.`, `examples/<name>`, `plates/<name>`, or any directory containing
`_plate.trn.v.md`) or logical Plate name into a `cli/plate/resolver::resolve_plate_at` TLV plan.

### `extract_entrypoint_paths(plan: bytes) -> bytes`

Extracts `[u32 spec_len][spec_rel][u32 mod_len][module_rel]` for the entrypoint declared in resolved Plate TLV `plan`, or returns empty bytes if the Plate has no executable entrypoint.

- Returns `len(result) >= 0`

### `load_linked_plate_src(target: bytes) -> bytes`

Resolves an executable Plate via `cli/plate/resolver::resolve_plate_at`, reads its entrypoint `.trn` module parts, and dependency-links it via `cli/plate/linker::link_module`. Returns linked canonical `.trn` source bytes, or empty bytes on error.

### `link_spec_path(spec_path: bytes) -> bytes`

Resolves the hidden `.trn/` implementation corresponding to `.trn.v.md` spec `spec_path` and dependency-links it via `cli/plate/linker::link_module`. Returns linked canonical `.trn` source bytes, or empty bytes on error.

### `spec_has_deps(sbuf: buf) -> bool`

Returns `true` iff a parsed spec buffer `sbuf` declares at least one `## Dependencies` record.

### `filter_wasm_by_spec(raw_wasm: bytes, spec_src: bytes, parsed: buf) -> bytes`

Filters `raw_wasm` exports down to the functions declared in `spec_src` / `parsed` via `compiler/plate_linker::filter_wasm_exports`.
