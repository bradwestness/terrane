# cli/workspace/manifest

Self-hosted `_plate.trn.v.md` manifest parser and validator, composing
`compiler/spec_parser::parse_spec_md`, `compiler/plate_linker::read_sbuf_complexity`, and
`cli/spec/hydrate_meta::spec_err_msg`.

## Permissions
- Only: `alloc`

## Dependencies
- `std` (allow: `alloc`)
- `compiler` (allow: `alloc`)
- `cli/spec` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `parse_plate_manifest(raw_md: bytes) -> bytes`

Parses and validates a `_plate.trn.v.md` manifest document (validating plate namespace, deduplicating
and validating `## Includes`, extracting optional `## Entrypoint`, validating and rejecting duplicate
`## Bindings`, and reading capability/budget/complexity ceilings). Returns
`[0, u32 name, 9 x i64 hdr, u32 inc_cnt, (u32 inc)*, u8 has_ep, u32 ep_mod, u32 ep_fn, u32 bind_cnt, (u32 iface, u32 target)*]`
on success or `[1, u32 line, utf8_error...]` on failure.

- Given `len(raw_md) <= 1048576`
- Returns `len(result) >= 1`

#### Case "empty manifest returns missing heading error"
- raw_md: ""
- returns: b"\x01\x01\x00\x00\x00plate manifest: missing top-level '# <spec_name>' heading"
