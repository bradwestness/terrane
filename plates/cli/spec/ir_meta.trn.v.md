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

### `encode_scenario_module_meta(src: bytes) -> bytes`

Encodes a Terrane `(module ...)` source into the compact `[fns][enums]` metadata TLV consumed by
`cli/verify/scenarios::run_all_spec_scenarios`.

- Given `len(src) <= 4194303`
- Returns `len(result) >= 8`

### `encode_component_req(core_wasm: bytes, mod_src: bytes) -> bytes`

Parses `mod_src`, classifies multi-value ABI structs, and builds the `[0][req_tlv]` payload for
`cli/component/emit::emit_component` (or `[1][err]` on parse error).

- Given `len(core_wasm) <= 33554432 and len(mod_src) <= 4194303`
- Returns `len(result) >= 1`

### `decode_lex_tokens(src: bytes, words: buf) -> bytes`

Validates and unpacks the raw `i64` token buffer emitted by `compiler/sexpr_lexer::tokenize` into
`[0][u32 count][(u8 kind, u32 start, u32 len, u32 line, u32 col)*]` or `[1][utf8_err]`.

- Given `len(src) <= 4194303 and len(words) <= 2097152`
- Returns `len(result) >= 1`

### `decode_parse_summary(ast: buf) -> bytes`

Validates and unpacks the raw `i64` AST buffer emitted by `compiler/sexpr_parser::parse_tokens`
into `[0][u32 top_level_forms][u32 node_count]`, `[1|2][u32 line][u32 col]`, or `[3][utf8_err]`.

- Given `len(ast) <= 2097152`
- Returns `len(result) >= 1`
