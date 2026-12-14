# compiler/sexpr_parser

Stage 1B self-hosted component: iterative, zero-recursion S-expression tree parser
consuming the packed token buffer from `compiler/sexpr_lexer` and emitting a flat-arena AST
buffer, proved 100% bounds-safe by Z3.

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 2 KB
- Memory: <= 128 KB
- Fuel: <= 10,000

## `parse_tokens(toks: buf) -> buf`

## `node_base(id: int) -> int`
- Given `id >= 0`
- Returns `result == 4 + id * 4`

### Examples
| id | returns |
| --- | --- |
| 0 | 4 |
| 1 | 8 |
| 10 | 44 |

### Fuzz (25 runs, `id` from 0 to 1000)
- `node_base(id)` == `4 + id * 4`

## `token_kind(meta: int) -> int`

### Examples
| meta | returns |
| --- | --- |
| 72057594306363393 | 1 |
| 144115188344291333 | 2 |
| 216172782113783808 | 3 |
