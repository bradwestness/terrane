# tools/overlay/spec

Hydrates `.trn.v.md` specifications via `cli/spec/hydrate`, validates `## Routes` via `cli/http/wire`, expands `## Invariants`, and overlays spec-authoritative contracts via `compiler/spec_verify`.

## Permissions
- Only: `alloc`

## Dependencies
- `std` (allow: `alloc`)
- `cli/argv` (allow: `alloc`)
- `cli/http` (allow: `alloc`)
- `cli/spec` (allow: `alloc`)
- `compiler` (allow: `alloc`)
- `tools/common` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `ov_skip_opt_str(b: bytes, pos: int) -> int`

Skips an optional `u8` tag + `u32_le`-prefixed string in `b` starting at `pos`, returning `-1` on error.

- Returns `result >= -1`

### `ov_skip_str_list(b: bytes, pos: int) -> int`

Skips a `u32_le`-counted list of `u32_le`-prefixed strings in `b` starting at `pos`, returning `-1` on error.

- Returns `result >= -1`

### `parse_spec_overlay_spans(tlv_b: bytes, spans: buf) -> bool`

Parses `cli/spec/hydrate::parse_spec_full` TLV into `spans[0..8]` (and optional scenario span `spans[8..10]`).

- Given `len(spans) >= 8`

### `validate_spec_routes_native(tlv_b: bytes, exp_s: int, routes_s: int, rcnt: int) -> bool`

Validates `## Routes` entries against declared exports via `cli/http/wire::http_validate_routes`.

### `apply_spec_overlay_native(spec_src: bytes, link_res: bytes, src: bytes, ast: buf) -> bytes`

Applies `## Routes` validation, `## Invariants` expansion, and spec-authoritative contract overlay.
