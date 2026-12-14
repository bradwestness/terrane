# std/core/utf8

Pure zero-allocation RFC 3629 UTF-8 validation and codepoint counting.

## Permissions
- Only: none

## Limits
- Wasm size: <= 2 KB
- Memory: <= 0 B
- Fuel: <= 10,000

## `is_ascii(src: bytes) -> bool`

### Examples
| src | returns |
| --- | --- |
| "Hello, Terrane!" | true |
| "café" | false |
| "" | true |

## `is_valid_utf8(src: bytes) -> bool`

### Examples
| src | returns |
| --- | --- |
| "Hello, 🌍!" | true |
| "café" | true |
| b"\xFF\xFE" | false |
| b"\xC0\xAF" | false |

## `count_codepoints(src: bytes) -> int`
- Returns `0 <= result <= len(src)`

### Examples
| src | returns |
| --- | --- |
| "abc" | 3 |
| "café" | 4 |
| "🌍🌎🌏" | 3 |
| "" | 0 |
