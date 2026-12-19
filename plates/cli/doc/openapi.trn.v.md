# cli/doc/openapi

Self-hosted OpenAPI 3.1.0 + JSON Schema 2020-12 exporter (`terrane openapi`), composing ancestor
`_plate.trn.v.md` capability and limit ceilings via `compiler/plate_linker::apply_policy_ceiling`,
locating the unique `## Routes` member inside a resolved Plate plan, and invoking
`compiler/doc_emit::emit_openapi_json`.

## Permissions
- Only: `alloc, fs`

## Dependencies
- `std` (allow: `alloc, fs`)
- `compiler` (allow: `alloc`)
- `cli/spec` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `export_openapi_file(spec_rel: bytes, display_label: bytes) -> bytes`

Reads `spec_rel` from the confined filesystem, parses it with `compiler/spec_parser::parse_spec_md`,
composes any ancestor `_plate.trn.v.md` capability and limit ceilings onto its header words `4..8`,
and invokes `compiler/doc_emit::emit_openapi_json`. Returns `[0, u32 spec_rel_len, spec_rel..., json...]`
on success or `[1, utf8_error...]` on failure.

- Given `len(spec_rel) <= 4096 and len(display_label) <= 4096`
- Returns `len(result) >= 1`

#### Case "missing spec returns error"
- spec_rel: "missing.trn.v.md"
- display_label: "missing.trn.v.md"
- returns: b"\x01failed to read 'missing.trn.v.md'"

### `export_openapi_from_plan(plan_tlv: bytes) -> bytes`

Inspects a `cli/plate/resolver::resolve_plate` binary TLV plan, finds the unique member module
declaring `## Routes`, applies its composed policy/budget ceiling words `4..8`, and returns
`[0, u32 spec_rel_len, spec_rel..., json...]` on success or `[1, utf8_error...]` on failure.

- Given `len(plan_tlv) <= 4194304`
- Returns `len(result) >= 1`

#### Case "empty plan returns error"
- plan_tlv: b""
- returns: b"\x01resolve_plate returned empty buffer"

#### Case "error plan forwards error"
- plan_tlv: b"\x01plate not found"
- returns: b"\x01plate not found"

### `export_openapi_md(spec_md: bytes) -> bytes`

Parses raw `.trn.v.md` bytes with `compiler/spec_parser::parse_spec_md` and emits OpenAPI 3.1.0 JSON via `compiler/doc_emit::emit_openapi_json`. Returns `[0, json...]` (empty JSON when no `## Routes`) or `[1, utf8_error...]`.

- Given `len(spec_md) <= 16777216`
- Returns `len(result) >= 1`

| spec_md | returns |
| --- | --- |
| "# pure/math\n## Permissions\n- Only: `pure`\n" | b"\x00" |

### `export_wit_md(spec_md: bytes) -> bytes`

Parses raw `.trn.v.md` bytes with `compiler/spec_parser::parse_spec_md` and emits its WebAssembly Interface Type (`.wit`) world via `compiler/orchestrator::emit_wit`. Returns `[0, wit...]` or `[1, utf8_error...]`.

- Given `len(spec_md) <= 16777216`
- Returns `len(result) >= 1`

#### Case "invalid spec returns error"
- spec_md: ""
- returns: b"\x01spec parse error at line 1: missing top-level '# <spec_name>' heading"

### `export_wit_with_module(spec_md: bytes, mod_src: bytes) -> bytes`

Like `export_wit_md`, but when `mod_src` is non-empty, parses its structs and enums via `cli/spec/ir_meta::parse_module_meta` and emits WIT `record`, `enum`, and `variant` type declarations inside the emitted `world` block. Returns `[0, wit...]` or `[1, utf8_error...]`.

- Given `len(spec_md) <= 16777216 and len(mod_src) <= 4194303`
- Returns `len(result) >= 1`
