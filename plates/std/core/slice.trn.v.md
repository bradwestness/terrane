# std/core/slice

Pure zero-allocation byte slice equality, prefix matching, and linear byte search.

## Limits
- Wasm size: <= 2 KB
- Fuel: <= 10,000
- Overflow: checked

## Guidance
- Pure `i64` `buf` search, min/max, sum, reverse, and prefix utilities; import instead of writing ad-hoc buffer loops.

## Behavior

### `bytes_eq(a: bytes, b: bytes) -> bool`

Returns `true` if `a` and `b` have equal length and identical byte contents.

- Returns `result == (len(a) == len(b) and forall(k, 0, len(a), load_u8(a, k) == load_u8(b, k)))`

| a | b | returns |
| --- | --- | --- |
| "terrane" | "terrane" | true |
| "terrane" | "terran" | false |
| "" | "" | true |

#### Fuzz (25 runs, `s`: bytes(0..=64))
- `bytes_eq(s, s)`

### `starts_with(haystack: bytes, prefix: bytes) -> bool`

Returns `true` if `haystack` begins with `prefix`.

- Returns `result == (len(prefix) <= len(haystack) and forall(k, 0, len(prefix), load_u8(haystack, k) == load_u8(prefix, k)))`

| haystack | prefix | returns |
| --- | --- | --- |
| "std/core/slice" | "std/core" | true |
| "std/core/slice" | "std/alloc" | false |
| "abc" | "" | true |

#### Fuzz (25 runs, `s`: bytes(0..=64))
- `starts_with(s, s)`

### `find_byte(src: bytes, needle: int) -> int`

Returns the first index of byte `needle` in `src`, or `-1` if absent.

- Returns `-1 <= result < len(src)`

| src | needle | returns |
| --- | --- | --- |
| "terrane" | 0x65 | 1 |
| "terrane" | 0x7A | -1 |
| "" | 0x61 | -1 |
