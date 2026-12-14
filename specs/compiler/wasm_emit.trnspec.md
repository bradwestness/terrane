# compiler/wasm_emit

Stage 2A self-hosted component: direct WebAssembly 1.0/2.0 binary encoder written in Terrane
itself (supporting `const`, `0x` hex literals, structs, bulk `memory.copy`, dynamic
`memory.grow`, unit & payload enums, and nested exhaustive `match`). Consumes
`(src: bytes, ast: buf)` from `compiler/sexpr_lexer` -> `compiler/sexpr_parser` and emits a
validated `.wasm` binary (`bytes`), proved 100% bounds-safe by Z3.

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 32 KB
- Memory: <= 512 KB
- Fuel: <= 10,000

## `emit_module(src: bytes, ast: buf) -> bytes`

## `type_wcode(h: int, length: int) -> int`

### Examples
| h | length | returns |
| --- | --- | --- |
| 12098786307 | 3 | 127 |
| 1584926307339 | 4 | 127 |
| 1584969003129 | 4 | 0 |
| 12098786702 | 3 | 126 |

## `binop_opcode(h: int, length: int, lhs_wtype: int) -> int`

### Examples
| h | length | lhs_wtype | returns |
| --- | --- | --- | --- |
| 12098655488 | 3 | 126 | 124 |
| 12098966611 | 3 | 126 | 125 |
| 12098863655 | 3 | 126 | 126 |
| 92356685 | 2 | 126 | 81 |
| 92356685 | 2 | 127 | 70 |
