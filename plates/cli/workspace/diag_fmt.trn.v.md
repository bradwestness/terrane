# cli/workspace/diag_fmt

Self-hosted diagnostic decoder, message formatter, effect-mask decoder, and UTF-8 source-line
caret snippet renderer for `compiler/ir_checker.wasm` and Z3 counterexamples.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `format_source_snippet(source: bytes, line: int, col: int) -> bytes`

Formats a compact 1-based `(line, col)` source-line + caret excerpt (`  | <trimmed-line>\n  | <spaces>^`), capped at 120 UTF-8 characters. Returns empty `""` if `line` is out of range or the target line is blank.

- Given `len(source) <= 16777216 and 0 <= line <= 10000000 and 0 <= col <= 10000000`

| source | line | col | returns |
| --- | --- | --- | --- |
| "  (add x y)\n" | 1 | 8 | "  | (add x y)\n  |      ^" |
| "first\n  second\n" | 2 | 5 | "  | second\n  |   ^" |
| "   \n" | 1 | 1 | "" |
| "abc" | 0 | 1 | "" |
| "abc" | 2 | 1 | "" |

### `format_check_report(source: bytes, words: buf) -> bytes`

Decodes an `ir_checker.wasm` flat `i64` report buffer `[status, fn_count, diag_count, hole_count, eff_mask, contract_count, (code, meta, detail)*]` into a binary TLV `[0, ok, u32 fn_count, u32 diag_count, u32 hole_count, u32 contract_count, u32 eff_count, eff_strs..., u32 stored_count, (u8 raw_code, u32 line, u32 col, i64 detail, u32_str msg, u32_str snippet)...]` or `[1, utf8_error...]` on truncated/malformed input.

- Given `len(source) <= 16777216 and len(words) <= 1024`
- Returns `len(result) >= 1`

#### Case "truncated header returns error"
- source: ""
- words: [0, 0]
- returns: b"\x01ir_checker.wasm returned truncated report header"

#### Case "status 2 returns malformed parse AST error"
- source: ""
- words: [2, 0, 0, 0, 0, 0]
- returns: b"\x01ir_checker.wasm rejected malformed or failed parse AST"
