# cli/spec/ir_meta

Self-hosted Terrane IR module and standalone function metadata decoder composing
`compiler/sexpr_lexer` and `compiler/sexpr_parser` in-process inside `cli.wasm`.

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `compiler` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `parse_module_meta(src: bytes) -> bytes`

Lexes, parses, expands any top-level `(use <module> as <alias>)` aliases, validates string escapes/identifiers/clauses, collects direct callees, and formats
canonical `(fn ...)` S-expressions for a Terrane `(module ...)` source into a flat binary TLV
(`[0x00][module_tlv]`, `[0x01][u32 line][u32 col][u32 mlen][msg]`, `[0x02][u32 line][u32 col]`
unexpected `)`, or `[0x03][u32 line][u32 col]` unclosed `(`).

- Given `len(src) <= 4194303`
- Returns `len(result) >= 1`

### `parse_function_meta(src: bytes) -> bytes`

Decodes a standalone `(fn ...)` S-expression into `[0x00][fn_tlv]` or structured error frame.

- Given `len(src) <= 4194303`
- Returns `len(result) >= 1`
