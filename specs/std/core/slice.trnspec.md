# std/core/slice

Pure zero-allocation byte slice equality, prefix matching, and linear byte search.

## Permissions
- Only: none

## Limits
- Wasm size: <= 2 KB
- Memory: <= 0 B
- Fuel: <= 10,000

## `bytes_eq(a: bytes, b: bytes) -> bool`

### Examples
| a | b | returns |
| --- | --- | --- |
| "terrane" | "terrane" | true |
| "terrane" | "terran" | false |
| "" | "" | true |

## `starts_with(haystack: bytes, prefix: bytes) -> bool`

### Examples
| haystack | prefix | returns |
| --- | --- | --- |
| "std/core/slice" | "std/core" | true |
| "std/core/slice" | "std/alloc" | false |
| "abc" | "" | true |

## `find_byte(src: bytes, needle: int) -> int`
- Returns `-1 <= result < len(src)`

### Examples
| src | needle | returns |
| --- | --- | --- |
| "terrane" | 0x65 | 1 |
| "terrane" | 0x7A | -1 |
| "" | 0x61 | -1 |
