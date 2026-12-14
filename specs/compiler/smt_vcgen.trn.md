# compiler/smt_vcgen

Stage 2B self-hosted component: SMT-LIB2 Verification Condition (VC) generator written in
Terrane itself (supporting `const`, `0x` hex literals, structs, enums, `make`/`is`/`tag`,
and exhaustive `match`). Consumes `(src: bytes, ast: buf)` from
`compiler/sexpr_lexer` -> `compiler/sexpr_parser` and emits self-contained UTF-8 SMT-LIB2
proof obligation scripts (`;@@QUERY ...`), proved 100% bounds-safe by Z3.

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 36 KB
- Memory: <= 512 KB
- Fuel: <= 10,000

## Functions

### `generate_vcs(src: bytes, ast: buf) -> bytes`

Lowers a parsed Terrane module into a stream of self-contained SMT-LIB2 verification queries (`;@@QUERY ...`) ready for Z3.

### `sort_of_type(h: int, length: int) -> int`

Maps a hashed Terrane IR type name (`bool`, `buf`, `i64`, etc.) to its internal SMT sort tag.

#### Examples
| h | length | returns |
| --- | --- | --- |
| 1584926307339 | 4 | 1 |
| 12098735219 | 3 | 2 |
| 12098786702 | 3 | 0 |

### `binop_smt_tag(h: int, length: int) -> int`

Maps a hashed Terrane binary operator name to its SMT-LIB2 encoding tag.

#### Examples
| h | length | returns |
| --- | --- | --- |
| 12098655488 | 3 | 1 |
| 12098707644 | 3 | 4 |
| 92356685 | 2 | 12 |
| 5250162098693846 | 7 | 20 |
| 0 | 1 | 0 |
