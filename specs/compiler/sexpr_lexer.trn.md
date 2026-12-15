# compiler/sexpr_lexer

Tokenizes UTF-8 Terrane S-expression source bytes into a packed linear-memory `buf` of `(meta, span)` token pairs.

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 2 KB
- Memory: <= 64 KB
- Fuel: <= 10,000
- Overflow: checked

## Functions

### `tokenize(src: bytes) -> buf`

Scans UTF-8 Terrane source `src` and returns a packed `buf` containing `[token_count, meta0, span0, ...]`.

#### Contracts
- Given `len(src) <= 4194303`

#### Examples
| src | returns |
| --- | --- |
| "" | [0] |
| "(a)" | [3, 0x0100_0000_1000_0001, 0x0000_0000_0000_0001, 0x0300_0000_1000_0002, 0x0000_0001_0000_0001, 0x0200_0000_1000_0003, 0x0000_0002_0000_0001] |

#### Property (30 runs, `s`: ascii len `0..=64`)
- `len(tokenize(s))` == `1 + len(s) * 2`

### `pack_meta(kind: int, line: int, col: int) -> int`

Bit-packs a token's `(kind, line, col)` metadata into a single 64-bit integer word.

#### Examples
| kind | line | col | returns |
| --- | --- | --- | --- |
| 1 | 1 | 1 | 72057594306363393 |
| 2 | 1 | 5 | 144115188344291333 |

### `pack_span(start: int, length: int) -> int`

Bit-packs a token's byte offset and length into a single 64-bit integer word.

#### Examples
| start | length | returns |
| --- | --- | --- |
| 0 | 1 | 1 |
| 10 | 4 | 42949672964 |
