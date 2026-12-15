# std/core/utf8

Pure zero-allocation RFC 3629 UTF-8 validation and codepoint counting.

## Permissions
- Only: none

## Limits
- Wasm size: <= 2 KB
- Memory: <= 0 B
- Fuel: <= 10,000
- Overflow: checked

## Functions

### `is_ascii(src: bytes) -> bool`

Returns `true` if every byte in `src` is a 7-bit ASCII value (`<= 0x7F`).

#### Contracts
- Returns `result == forall(k, 0, len(src), load_u8(src, k) < 128)`

#### Examples
| src | returns |
| --- | --- |
| "Hello, Terrane!" | true |
| "café" | false |
| "" | true |

#### Property (25 runs, `s`: ascii len `0..=64`)
- `is_ascii(s)` == `true`

### `is_valid_utf8(src: bytes) -> bool`

Validates that `src` is well-formed RFC 3629 UTF-8 (rejecting overlong encodings, UTF-16 surrogates, and out-of-range codepoints).

#### Examples
| src | returns |
| --- | --- |
| "Hello, 🌍!" | true |
| "café" | true |
| b"\xFF\xFE" | false |
| b"\xC0\xAF" | false |

#### Property (25 runs, `s`: ascii len `0..=64`)
- `is_valid_utf8(s)` == `true`

### `count_codepoints(src: bytes) -> int`

Counts Unicode scalar values in a valid UTF-8 byte slice.

#### Contracts
- Returns `0 <= result <= len(src)`

#### Examples
| src | returns |
| --- | --- |
| "abc" | 3 |
| "café" | 4 |
| "🌍🌎🌏" | 3 |
| "" | 0 |

#### Property (25 runs, `s`: ascii len `0..=64`)
- `count_codepoints(s)` == `len(s)`
