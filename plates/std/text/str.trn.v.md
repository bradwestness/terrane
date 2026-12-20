# std/text/str

Ergonomic string & text utilities (`trim_start`, `trim_end`, `trim`, `starts_with`, `ends_with`,
`index_of`, `contains`, `to_lower`, `to_upper`, `replace`, `split_count`, `split_at`,
`url_encode`, `url_decode`, `format_i64`, `is_valid_i64`, `parse_i64`, `format_iso8601_utc`) built on
`std/core/cursor`, `std/core/fmt`, and `std/alloc/str_buf`.

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Topology
```mermaid
flowchart LR
    str["std/text/str"] -->|pure| std_core["std/core"]
    str -->|alloc| std_alloc["std/alloc"]
```

## Limits
- Wasm size: <= 12 KB
- Memory: <= 256 KB
- Fuel: <= 100,000
- Overflow: checked

## Behavior

### `trim_start(s: bytes) -> bytes`

Returns a copy of `s` with leading ASCII whitespace (` `, `\t`, `\r`, `\n`) removed.

- Returns `0 <= len(result) <= len(s)`

| s | returns |
| --- | --- |
| "  \t\nhi  " | "hi  " |
| "   " | "" |
| "abc" | "abc" |
| "" | "" |

### `trim_end(s: bytes) -> bytes`

Returns a copy of `s` with trailing ASCII whitespace (` `, `\t`, `\r`, `\n`) removed.

- Returns `0 <= len(result) <= len(s)`

| s | returns |
| --- | --- |
| "  hi \r\n" | "  hi" |
| "   " | "" |
| "abc" | "abc" |
| "" | "" |

### `trim(s: bytes) -> bytes`

Returns a copy of `s` with both leading and trailing ASCII whitespace removed.

- Returns `0 <= len(result) <= len(s)`

| s | returns |
| --- | --- |
| "  hello world \r\n" | "hello world" |
| "\t \n" | "" |
| "terrane" | "terrane" |
| "" | "" |

### `starts_with(s: bytes, prefix: bytes) -> bool`

Returns `true` iff `s` begins with the exact byte sequence `prefix`.

| s | prefix | returns |
| --- | --- | --- |
| "todo:1001" | "todo:" | true |
| "todo:1001" | "user:" | false |
| "hi" | "hello" | false |
| "abc" | "" | true |

### `ends_with(s: bytes, suffix: bytes) -> bool`

Returns `true` iff `s` ends with the exact byte sequence `suffix`.

| s | suffix | returns |
| --- | --- | --- |
| "index.html" | ".html" | true |
| "index.html" | ".json" | false |
| "hi" | "hello" | false |
| "abc" | "" | true |

### `index_of(hay: bytes, needle: bytes) -> int`

Returns the first byte offset where `needle` appears in `hay`, or `-1` if absent (`0` when `needle` is empty).

- Returns `result == -1 or (0 <= result and result + len(needle) <= len(hay))`

| hay | needle | returns |
| --- | --- | --- |
| "alpha=1&beta=2" | "beta" | 8 |
| "alpha=1" | "gamma" | -1 |
| "abc" | "" | 0 |
| "" | "a" | -1 |

### `contains(hay: bytes, needle: bytes) -> bool`

Returns `true` iff `needle` appears anywhere inside `hay`.

| hay | needle | returns |
| --- | --- | --- |
| "text/html; charset=utf-8" | "text/html" | true |
| "application/json" | "text/html" | false |
| "abc" | "" | true |

### `to_lower(s: bytes) -> bytes`

Returns a copy of `s` with ASCII uppercase letters (`A`–`Z`) converted to lowercase (`a`–`z`).

- Returns `len(result) == len(s)`

| s | returns |
| --- | --- |
| "Content-Type: UTF-8" | "content-type: utf-8" |
| "abc123" | "abc123" |
| "" | "" |

### `to_upper(s: bytes) -> bytes`

Returns a copy of `s` with ASCII lowercase letters (`a`–`z`) converted to uppercase (`A`–`Z`).

- Returns `len(result) == len(s)`

| s | returns |
| --- | --- |
| "get /todos" | "GET /TODOS" |
| "ABC123" | "ABC123" |
| "" | "" |

### `replace(s: bytes, old: bytes, rep: bytes) -> bytes`

Replaces all non-overlapping occurrences of `old` in `s` with `rep` (returns a copy of `s` unchanged when `old` is empty).

- Returns `len(result) >= 0`

| s | old | rep | returns |
| --- | --- | --- | --- |
| "a,b,c" | "," | " / " | "a / b / c" |
| "aaaa" | "aa" | "b" | "bb" |
| "hello" | "z" | "x" | "hello" |
| "abc" | "" | "x" | "abc" |

### `split_count(s: bytes, sep: bytes) -> int`

Returns the number of segments produced by splitting `s` on non-overlapping occurrences of `sep` (`1` when `sep` is empty or absent).

- Returns `result >= 1`

| s | sep | returns |
| --- | --- | --- |
| "a,b,c" | "," | 3 |
| "a::b::" | "::" | 3 |
| "single" | "," | 1 |
| "" | "," | 1 |
| "abc" | "" | 1 |

### `split_at(s: bytes, sep: bytes, idx: int) -> bytes`

Returns the `idx`-th segment (0-based) produced by splitting `s` on `sep`, or empty bytes (`""`) if `idx` is out of range.

- Returns `len(result) >= 0`

| s | sep | idx | returns |
| --- | --- | --- | --- |
| "a,b,c" | "," | 0 | "a" |
| "a,b,c" | "," | 1 | "b" |
| "a,b,c" | "," | 2 | "c" |
| "a,b,c" | "," | 3 | "" |
| "a,b,c" | "," | -1 | "" |
| "a::b::c" | "::" | 1 | "b" |
| "only" | "" | 0 | "only" |

### `url_encode(s: bytes) -> bytes`

RFC 3986 percent-encodes `s` for safe inclusion in URL query parameters and path segments: preserves unreserved ASCII bytes (`A`–`Z`, `a`–`z`, `0`–`9`, `-`, `.`, `_`, `~`) unchanged and encodes all other bytes as uppercase `%XX`.

- Returns `len(result) >= 0`

| s | returns |
| --- | --- |
| "Minneapolis" | "Minneapolis" |
| "New York" | "New%20York" |
| "a+b&c=1/d~_.-" | "a%2Bb%26c%3D1%2Fd~_.-" |
| "" | "" |

### `url_decode(s: bytes) -> bytes`

Decodes `application/x-www-form-urlencoded` and percent-encoded UTF-8 bytes: converts `+` to space (`0x20`) and valid `%XX` hexadecimal pairs to their raw byte values, preserving malformed `%` sequences literally without failing.

- Returns `0 <= len(result) <= len(s)`

| s | returns |
| --- | --- |
| "hello+world%21" | "hello world!" |
| "a%2Fb%3Dc%26d%25e" | "a/b=c&d%e" |
| "bad%2G%2" | "bad%2G%2" |
| "" | "" |

### `format_i64(v: int) -> bytes`

Formats signed 64-bit integer `v` in base-10 ASCII into a newly allocated byte slice.

- Returns `1 <= len(result) <= 20`

| v | returns |
| --- | --- |
| 0 | "0" |
| 42 | "42" |
| -12345 | "-12345" |

### `is_valid_i64(s: bytes) -> bool`

Returns `true` iff `s` (after trimming leading/trailing ASCII whitespace) is a valid signed base-10 integer that fits in a signed 64-bit `int` without overflow.

| s | returns |
| --- | --- |
| "42" | true |
| "  -99 \n" | true |
| "+12" | true |
| "9223372036854775807" | true |
| "-9223372036854775808" | true |
| "9223372036854775808" | false |
| "" | false |
| "12abc" | false |

### `parse_i64(s: bytes) -> int`

Parses trimmed ASCII signed base-10 integer `s` into a 64-bit `int`, returning `0` if invalid or out of 64-bit range (check `is_valid_i64` to distinguish `"0"` from invalid input).

| s | returns |
| --- | --- |
| "42" | 42 |
| "  -99 \n" | -99 |
| "+7" | 7 |
| "0" | 0 |
| "9223372036854775807" | 9223372036854775807 |
| "not-a-number" | 0 |

### `format_iso8601_utc(epoch_ms: int) -> bytes`

Formats Unix epoch timestamp `epoch_ms` (milliseconds since `1970-01-01T00:00:00Z`, clamped to `[0, 253402300799999]`) as an exact 20-byte RFC 3339 / ISO-8601 UTC string (`YYYY-MM-DDTHH:MM:SSZ`).

- Returns `len(result) == 20`

| epoch_ms | returns |
| --- | --- |
| 0 | "1970-01-01T00:00:00Z" |
| 951782400000 | "2000-02-29T00:00:00Z" |
| 1700000000000 | "2023-11-14T22:13:20Z" |
| -500 | "1970-01-01T00:00:00Z" |
