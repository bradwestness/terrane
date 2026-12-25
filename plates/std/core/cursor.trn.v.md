# std/core/cursor

Pure, zero-allocation byte-slice cursor helpers: little-endian integer decoding (`read_u16_le`,
`read_u32_le`, `read_i64_le`), byte/sub-slice equality (`bytes_eq`, `slices_eq`), ASCII whitespace
trimming (`trim_start`, `trim_end`), and bounded byte/substring search (`index_of_byte`,
`index_of_slice`).

## Limits
- Fuel: <= 20,000
- Overflow: checked

## Guidance
- Zero-allocation byte slice comparison and scanning (`bytes_eq`, `bytes_eq_ci`, `slices_eq`, `index_of_byte`, `index_of_slice`, `index_of_slice_ci`, `contains_ci`, `trim_start`, `trim_end`). Always import `std/core/cursor` instead of hand-writing byte-equality or case-insensitive scan loops.

## Behavior

### `read_u16_le(src: bytes, pos: int) -> int`

Decodes an unsigned 16-bit little-endian integer from `src[pos..pos+2]`, or returns `-1` if out of bounds.

- Returns `-1 <= result <= 65535`
- When `0 <= pos and pos + 2 <= len(src)`, returns `result >= 0`

| src | pos | returns |
| --- | --- | --- |
| b"\x34\x12" | 0 | 4660 |
| b"\xff\xff" | 0 | 65535 |
| b"\x00\x01\x02" | 1 | 513 |
| b"\x01" | 0 | -1 |
| b"\x01\x02" | -1 | -1 |
| b"\x01\x02" | 1 | -1 |

### `read_u32_le(src: bytes, pos: int) -> int`

Decodes an unsigned 32-bit little-endian integer from `src[pos..pos+4]`, or returns `-1` if out of bounds.

- Returns `-1 <= result <= 4294967295`
- When `0 <= pos and pos + 4 <= len(src)`, returns `result >= 0`

| src | pos | returns |
| --- | --- | --- |
| b"\x78\x56\x34\x12" | 0 | 305419896 |
| b"\xff\xff\xff\xff" | 0 | 4294967295 |
| b"\x00\x01\x00\x00\x00" | 1 | 1 |
| b"\x01\x02\x03" | 0 | -1 |
| b"\x01\x02\x03\x04" | -1 | -1 |

### `read_i64_le(src: bytes, pos: int) -> int`

Decodes a signed 64-bit little-endian integer from `src[pos..pos+8]`, or returns `0` if out of bounds.

| src | pos | returns |
| --- | --- | --- |
| b"\x01\x00\x00\x00\x00\x00\x00\x00" | 0 | 1 |
| b"\xff\xff\xff\xff\xff\xff\xff\xff" | 0 | -1 |
| b"\x00\x00\x00\x00\x01\x00\x00\x00" | 0 | 4294967296 |
| b"\x01\x02\x03" | 0 | 0 |
| b"\x01\x00\x00\x00\x00\x00\x00\x00" | -1 | 0 |

### `bytes_eq(a: bytes, b: bytes) -> bool`

Returns `true` iff `a` and `b` have equal lengths and identical bytes.

| a | b | returns |
| --- | --- | --- |
| "terrane" | "terrane" | true |
| "terrane" | "terran" | false |
| "abc" | "abd" | false |
| "" | "" | true |

### `slices_eq(a: bytes, a_start: int, a_len: int, b: bytes, b_start: int, b_len: int) -> bool`

Returns `true` if `a[a_start..a_start+a_len]` and `b[b_start..b_start+b_len]` are both in-bounds, equal in length, and byte-identical.

| a | a_start | a_len | b | b_start | b_len | returns |
| --- | --- | --- | --- | --- | --- | --- |
| "hello world" | 6 | 5 | "world!" | 0 | 5 | true |
| "hello world" | 6 | 5 | "earth" | 0 | 5 | false |
| "abc" | 0 | 2 | "abc" | 0 | 3 | false |
| "abc" | -1 | 2 | "abc" | 0 | 2 | false |
| "abc" | 2 | 2 | "abc" | 0 | 2 | false |
| "" | 0 | 0 | "xyz" | 3 | 0 | true |

#### Fuzz (25 runs, `s`: bytes(0..=32))
- `slices_eq(s, 0, len(s), s, 0, len(s))`

### `cmp_slices(a: bytes, a_start: int, a_len: int, b: bytes, b_start: int, b_len: int) -> int`

Lexicographically compares unsigned byte slices `a[a_start..a_start+a_len]` and `b[b_start..b_start+b_len]`, returning `-1`, `0`, or `1` (or `0` if either range is out of bounds).

- Returns `-1 <= result <= 1`

| a | a_start | a_len | b | b_start | b_len | returns |
| --- | --- | --- | --- | --- | --- | --- |
| "abc" | 0 | 3 | "abd" | 0 | 3 | -1 |
| "abd" | 0 | 3 | "abc" | 0 | 3 | 1 |
| "abc" | 0 | 2 | "abc" | 0 | 3 | -1 |
| "abc" | 0 | 3 | "abc" | 0 | 2 | 1 |
| "hello world" | 6 | 5 | "world!" | 0 | 5 | 0 |
| "" | 0 | 0 | "" | 0 | 0 | 0 |

#### Fuzz (25 runs, `s`: bytes(0..=32))
- `cmp_slices(s, 0, len(s), s, 0, len(s)) == 0`

### `trim_start(src: bytes, start: int, end: int) -> int`

Advances `start` past ASCII whitespace (`' '`, `'\t'`, `'\r'`, `'\n'`) within `src[start..end)`.

- Given `0 <= start <= end <= len(src)`
- Returns `start <= result <= end`

| src | start | end | returns |
| --- | --- | --- | --- |
| "  \t\nhi  " | 0 | 8 | 4 |
| "   " | 0 | 3 | 3 |
| "abc" | 1 | 3 | 1 |
| "" | 0 | 0 | 0 |

### `trim_end(src: bytes, start: int, end: int) -> int`

Retreats `end` past trailing ASCII whitespace (`' '`, `'\t'`, `'\r'`, `'\n'`) within `src[start..end)`.

- Given `0 <= start <= end <= len(src)`
- Returns `start <= result <= end`

| src | start | end | returns |
| --- | --- | --- | --- |
| "  hi \r\n" | 0 | 7 | 4 |
| "   " | 0 | 3 | 0 |
| "abc" | 0 | 2 | 2 |
| "" | 0 | 0 | 0 |

### `index_of_byte(src: bytes, start: int, end: int, needle: int) -> int`

Returns the first index in `[start, end)` whose byte equals `needle`, or `-1` if absent.

- Given `0 <= start <= end <= len(src)`
- Returns `result == -1 or (start <= result and result < end)`

| src | start | end | needle | returns |
| --- | --- | --- | --- | --- |
| "alpha:beta:gamma" | 0 | 16 | 58 | 5 |
| "alpha:beta:gamma" | 6 | 16 | 58 | 10 |
| "alpha:beta:gamma" | 11 | 16 | 58 | -1 |
| "" | 0 | 0 | 65 | -1 |

### `index_of_slice(haystack: bytes, start: int, needle: bytes) -> int`

Returns the first index `>= start` where `needle` appears in `haystack`, or `-1` if absent.

- Given `0 <= start <= len(haystack)`
- Returns `result == -1 or (start <= result and result + len(needle) <= len(haystack))`

| haystack | start | needle | returns |
| --- | --- | --- | --- |
| "terrane-std-cursor" | 0 | "std" | 8 |
| "aaaa" | 1 | "aa" | 1 |
| "terrane" | 0 | "wasm" | -1 |
| "abc" | 2 | "" | 2 |
| "hi" | 0 | "hello" | -1 |

#### Fuzz (25 runs, `s`: bytes(0..=24))
- `index_of_slice(s, 0, s) == 0`

### `bytes_eq_ci(a: bytes, b: bytes) -> bool`

Returns `true` iff `a` and `b` have equal length and match under ASCII case-insensitive comparison.

| a | b | returns |
| --- | --- | --- |
| "Accept-Encoding" | "accept-encoding" | true |
| "HTTP/1.1" | "http/1.1" | true |
| "abc" | "abd" | false |
| "ab" | "abc" | false |
| "" | "" | true |

### `index_of_slice_ci(haystack: bytes, start: int, needle: bytes) -> int`

Returns the first index `>= start` where `needle` appears in `haystack` under ASCII
case-insensitive matching, or `-1` if absent.

- Given `0 <= start <= len(haystack)`
- Returns `result == -1 or (start <= result and result + len(needle) <= len(haystack))`

| haystack | start | needle | returns |
| --- | --- | --- | --- |
| "Hello Terrane World" | 0 | "terrane" | 6 |
| "Hello Terrane World" | 7 | "terrane" | -1 |
| "Content-Type: TEXT/HTML" | 0 | "text/html" | 14 |
| "abc" | 2 | "" | 2 |
| "hi" | 0 | "hello" | -1 |

### `contains_ci(haystack: bytes, needle: bytes) -> bool`

Returns `true` iff `needle` appears anywhere inside `haystack` under ASCII case-insensitive matching.

| haystack | needle | returns |
| --- | --- | --- |
| "Breaking News: Rust & Terrane" | "terrane" | true |
| "Breaking News" | "wasm" | false |
| "abc" | "" | true |
