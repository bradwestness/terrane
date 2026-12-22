# tools/plate_link/requests

Plate TLV entrypoint path extraction and `## Dependencies` / `## Bindings` link-request serialization helpers for `tools/plate_link/build`.

## Permissions
- Only: `alloc, fs`

## Dependencies
- `std` (allow: `alloc, fs`)
- `cli/argv` (allow: `alloc`)
- `compiler` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `skip_u32_field(b: bytes, pos: int) -> int`

Skips a `u32_le`-length-prefixed byte slice at `b[pos..]`, returning the next offset or `-1` on error.

- Returns `-1 <= result <= len(b)`

### `normalize_plate_name(raw: bytes) -> bytes`

Strips a leading `"plates/"` prefix and trailing `'/'` characters from `raw`.

- Returns `len(result) >= 0`

### `extract_entrypoint_paths(plan: bytes) -> bytes`

Extracts `[u32 spec_len][spec_rel][u32 mod_len][module_rel]` for the entrypoint declared in resolved Plate TLV `plan`, or returns empty bytes if the Plate has no executable entrypoint.

- Returns `len(result) >= 0`

### `build_link_request(spec_src: bytes, mod_src: bytes) -> bytes`

Builds a `cli/plate/linker::link_module` request TLV from `(spec_src, mod_src)` with `root_count = 0`.

### `build_link_request_for_spec(spec_path: bytes, spec_src: bytes, mod_src: bytes) -> bytes`

Builds a `link_module` request TLV plus trailing `## Bindings` collected from `spec_src` and ancestor `_plate.trn.v.md` manifests.
