# cli/spec/hydrate_meta

Helper pass for `cli/spec/hydrate`: Markdown type validation, `join_doc_lines` prose joining,
`spec_parser` error descriptions, `## Constants` S-expression substitution across invariants/contracts/properties,
and `Spec` binary TLV finalization.

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `compiler` (allow: `alloc`)
- `cli/spec` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `spec_err_msg(code: int) -> bytes`

Returns the canonical human-readable error message for a `compiler/spec_parser` status code (`1..=17`).

- Returns `len(result) >= 1`

### `canonical_md_type(src: bytes, s: int, e: int) -> bytes`

Validates and canonicalizes a `.trn.v.md` type token (`int`/`i64` -> `i64`, `i32`, `float`/`f64` -> `f64`, `bool`, `unit`/`void` -> `unit`, `buf`/`buffer`/`list` -> `buf`, `bytes`/`string`/`str`/`text` -> `bytes`, `UpperIdent`, or `ns::UpperIdent`). Returns empty `""` on invalid type.

- Given `0 <= s <= e <= len(src) and e - s <= 4096`

| src | s | e | returns |
| --- | --- | --- | --- |
| "int" | 0 | 3 | "i64" |
| "string" | 0 | 6 | "bytes" |
| "std/alloc/str_buf::StrBuf" | 0 | 25 | "std/alloc/str_buf::StrBuf" |
| "bad_type" | 0 | 8 | "" |

### `join_doc_lines_tlv(md: bytes, lines_tbl: buf, start_idx: int, cnt: int) -> bytes`

Joins `[off, len]` doc line spans into normalized Markdown prose matching Rust `join_doc_lines` (trimming blank edges, joining adjacent lines with `" "` and blank-line breaks with `"\n\n"`). Returns empty `""` if all lines are blank.

- Given `0 <= start_idx and 0 <= cnt <= 256 and start_idx + cnt <= 1024 and len(lines_tbl) >= 2048`

### `subst_property_scenario_consts(sc_tlv: bytes, sexpr_consts_tlv: bytes) -> bytes`

Applies capture-avoiding `## Constants` substitution via `compiler/plate_linker::substitute_sexpr_consts` to a `Property` (tag `2`) or `AlgebraicProperty` (tag `7`) scenario TLV, returning other scenario tags unchanged.

- Given `len(sc_tlv) >= 1`
- Returns `len(result) >= 1`
