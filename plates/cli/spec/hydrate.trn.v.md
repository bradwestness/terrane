# cli/spec/hydrate

Top-level self-hosted VerifiedMark (`.trn.v.md`) specification parser and hydrator
composing `compiler/{spec_parser,spec_values,spec_verify,orchestrator,plate_linker}` and
`cli/spec/{values,scenario_parse,blocks,hydrate_meta,hydrate_emit}` into a single in-process `cli.wasm` pass.

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `compiler` (allow: `alloc`)
- `cli/spec` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `parse_spec_full(md_in: bytes) -> bytes`

Parses and hydrates a `.trn.v.md` specification document (stripping an optional UTF-8 BOM and
normalizing `\r\n` / `\r` line endings to `\n`) into a single self-contained `Spec` binary TLV
(`[0x00][spec_tlv...]`) or structured error (`[0x01][u32_le line][utf8_msg...]`).

- Given `len(md_in) <= 16777216`
- Returns `len(result) >= 1`

### `parse_spec_routes_only(md_in: bytes) -> bytes`

Lightweight `.trn.v.md` parser hydrating only header exports, dependencies, and `## Routes` into
the standard `Spec` binary TLV without parsing verification scenarios or Mermaid diagrams.

- Given `len(md_in) <= 16777216`
- Returns `len(result) >= 1`
