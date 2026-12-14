# compiler/sexpr_lexer

Stage 1A self-hosted component: tokenizes UTF-8 Terrane S-expression source bytes into
a packed linear-memory `buf` of `(meta, span)` token pairs, proved 100% bounds-safe by Z3.

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 2 KB
- Memory: <= 64 KB
- Fuel: <= 10,000

## `tokenize(src: bytes) -> buf`

### Examples
| src | returns |
| --- | --- |
| "" | [0] |
| "(a)" | [3, 0x0100_0000_1000_0001, 0x0000_0000_0000_0001, 0x0300_0000_1000_0002, 0x0000_0001_0000_0001, 0x0200_0000_1000_0003, 0x0000_0002_0000_0001] |

## `pack_meta(kind: int, line: int, col: int) -> int`

### Examples
| kind | line | col | returns |
| --- | --- | --- | --- |
| 1 | 1 | 1 | 72057594306363393 |
| 2 | 1 | 5 | 144115188344291333 |

## `pack_span(start: int, length: int) -> int`

### Examples
| start | length | returns |
| --- | --- | --- |
| 0 | 1 | 1 |
| 10 | 4 | 42949672964 |
