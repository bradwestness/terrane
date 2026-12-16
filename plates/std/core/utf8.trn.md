# std/core/utf8

Pure zero-allocation RFC 3629 UTF-8 validation and codepoint counting.

## Limits
- Wasm size: <= 2 KB
- Fuel: <= 10,000
- Overflow: checked

## Behavior

### `is_ascii(src: bytes) -> bool`

Returns `true` if every byte in `src` is a 7-bit ASCII value (`<= 0x7F`).

- Returns `result == forall(k, 0, len(src), load_u8(src, k) < 128)`

| src | returns |
| --- | --- |
| "Hello, Terrane!" | true |
| "café" | false |
| "" | true |

#### Fuzz (25 runs, `s`: ascii(0..=64))
- `is_ascii(s)`

### `is_valid_utf8(src: bytes) -> bool`

Validates that `src` is well-formed RFC 3629 UTF-8 (rejecting overlong encodings, UTF-16 surrogates, and out-of-range codepoints).

| src | returns |
| --- | --- |
| "Hello, 🌍!" | true |
| "café" | true |
| b"\xFF\xFE" | false |
| b"\xC0\xAF" | false |

#### Fuzz (25 runs, `s`: ascii(0..=64))
- `is_valid_utf8(s)`

### `count_codepoints(src: bytes) -> int`

Counts Unicode scalar values in a valid UTF-8 byte slice.

- Returns `0 <= result <= len(src)`

| src | returns |
| --- | --- |
| "abc" | 3 |
| "café" | 4 |
| "🌍🌎🌏" | 3 |
| "" | 0 |

#### Fuzz (25 runs, `s`: ascii(0..=64))
- `count_codepoints(s) == len(s)`
