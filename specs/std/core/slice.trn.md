# std/core/slice

Pure zero-allocation byte slice equality, prefix matching, and linear byte search.

## Permissions
- Only: none

## Limits
- Wasm size: <= 2 KB
- Memory: <= 0 B
- Fuel: <= 10,000
- Overflow: checked

## Functions

### `bytes_eq(a: bytes, b: bytes) -> bool`

Returns `true` if `a` and `b` have equal length and identical byte contents.

#### Contracts
- Returns `result == (len(a) == len(b) && forall(k, 0, len(a), load_u8(a, k) == load_u8(b, k)))`

#### Examples
| a | b | returns |
| --- | --- | --- |
| "terrane" | "terrane" | true |
| "terrane" | "terran" | false |
| "" | "" | true |

#### Property (25 runs, `s`: bytes len `0..=64`)
- `bytes_eq(s, s)` == `true`

### `starts_with(haystack: bytes, prefix: bytes) -> bool`

Returns `true` if `haystack` begins with `prefix`.

#### Contracts
- Returns `result == (len(prefix) <= len(haystack) && forall(k, 0, len(prefix), load_u8(haystack, k) == load_u8(prefix, k)))`

#### Examples
| haystack | prefix | returns |
| --- | --- | --- |
| "std/core/slice" | "std/core" | true |
| "std/core/slice" | "std/alloc" | false |
| "abc" | "" | true |

#### Property (25 runs, `s`: bytes len `0..=64`)
- `starts_with(s, s)` == `true`

### `find_byte(src: bytes, needle: int) -> int`

Returns the first index of byte `needle` in `src`, or `-1` if absent.

#### Contracts
- Returns `-1 <= result < len(src)`

#### Examples
| src | needle | returns |
| --- | --- | --- |
| "terrane" | 0x65 | 1 |
| "terrane" | 0x7A | -1 |
| "" | 0x61 | -1 |
