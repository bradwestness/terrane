# std/core/parse

Pure, zero-allocation ASCII whitespace, line, prefix, signed decimal, 64-bit hexadecimal,
and IPv4 dotted-quad parsing primitives over `bytes`.

## Constants
- `NO_PARSE = -1`
- `FALLBACK = -999`
- `I64_MAX = 9223372036854775807`
- `I64_MIN = -9223372036854775808`

## Limits
- Wasm size: <= 3 KB
- Fuel: <= 20,000
- Overflow: checked

## Guidance
- Pure zero-allocation slice-based integer/hex parsing (`parse_i64_slice`, `parse_hex_slice`). Prefer over copying substrings before parsing.

## Behavior

### `skip_ws(src: bytes, pos: int) -> int`

Advances `pos` past any contiguous ASCII whitespace (`' '`, `'\t'`, `'\r'`, `'\n'`) in `src`.

- Given `0 <= pos <= len(src)`
- Returns `pos <= result <= len(src)`

| src | pos | returns |
| --- | --- | --- |
| "" | 0 | 0 |
| "   \t\r\nabc" | 0 | 6 |
| "ab  cd" | 2 | 4 |
| "   " | 0 | 3 |
| "xyz" | 1 | 1 |

### `line_end(src: bytes, pos: int) -> int`

Scans forward from `pos` to the next `'\n'` byte or end of `src`.

- Given `0 <= pos <= len(src)`
- Returns `pos <= result <= len(src)`

| src | pos | returns |
| --- | --- | --- |
| "" | 0 | 0 |
| "hello" | 0 | 5 |
| "hello\nworld" | 0 | 5 |
| "hello\nworld" | 6 | 11 |
| "\nabc" | 0 | 0 |

### `count_lines(src: bytes) -> int`

Counts logical lines in `src` (treating an optional trailing newline as ending the final line).

- Returns `0 <= result <= len(src)`

| src | returns |
| --- | --- |
| "" | 0 |
| "one" | 1 |
| "one\n" | 1 |
| "one\ntwo" | 2 |
| "one\ntwo\n" | 2 |
| "\n\n" | 2 |

#### Case: multi-line fenced block
- `src`:
```text
alpha = 1
beta = 2
gamma = 3
```
- `returns`: `3`

### `starts_with_at(src: bytes, pos: int, prefix: bytes) -> bool`

Returns `true` if `src[pos..]` begins with `prefix`.

- Given `0 <= pos <= len(src)`

| src | pos | prefix | returns |
| --- | --- | --- | --- |
| "terrane" | 0 | "ter" | true |
| "terrane" | 3 | "rane" | true |
| "terrane" | 4 | "rane" | false |
| "terrane" | 7 | "" | true |
| "hi" | 0 | "hello" | false |

### `parse_i64_end(src: bytes, pos: int) -> int`

Parses an optional sign and decimal digits at `src[pos..]` with overflow checks, returning the exclusive end index or `NO_PARSE` (`-1`).

- Given `0 <= pos <= len(src)`
- Returns `NO_PARSE <= result <= len(src)`

| src | pos | returns |
| --- | --- | --- |
| "0" | 0 | 1 |
| "42abc" | 0 | 2 |
| "x=-128;" | 2 | 6 |
| "+77" | 0 | 3 |
| "9223372036854775807" | 0 | 19 |
| "-9223372036854775808" | 0 | 20 |
| "9223372036854775808" | 0 | NO_PARSE |
| "-9223372036854775809" | 0 | NO_PARSE |
| "-" | 0 | NO_PARSE |
| "" | 0 | NO_PARSE |

### `parse_i64_at(src: bytes, pos: int, fallback: int) -> int`

Parses a signed 64-bit decimal integer at `src[pos..]`, returning `fallback` on syntax error or overflow.

- Given `0 <= pos <= len(src)`

| src | pos | fallback | returns |
| --- | --- | --- | --- |
| "0" | 0 | FALLBACK | 0 |
| "42abc" | 0 | FALLBACK | 42 |
| "x=-128;" | 2 | FALLBACK | -128 |
| "+77" | 0 | FALLBACK | 77 |
| "9223372036854775807" | 0 | FALLBACK | I64_MAX |
| "-9223372036854775808" | 0 | FALLBACK | I64_MIN |
| "9223372036854775808" | 0 | FALLBACK | FALLBACK |
| "-9223372036854775809" | 0 | FALLBACK | FALLBACK |
| "abc" | 0 | FALLBACK | FALLBACK |
| "+" | 0 | FALLBACK | FALLBACK |

### `parse_hex64_end(src: bytes, pos: int) -> int`

Parses a 64-bit hexadecimal integer (with optional `0x`/`0X` prefix) at `src[pos..]`, returning the exclusive end index or `NO_PARSE` (`-1`).

- Given `0 <= pos <= len(src)`
- Returns `NO_PARSE <= result <= len(src)`

| src | pos | returns |
| --- | --- | --- |
| "0xFF;" | 0 | 4 |
| "0X0" | 0 | 3 |
| "deadBEEF" | 0 | 8 |
| "7fffffffffffffff" | 0 | 16 |
| "10000000000000000" | 0 | NO_PARSE |
| "0x" | 0 | NO_PARSE |
| "zz" | 0 | NO_PARSE |
| "" | 0 | NO_PARSE |

### `parse_hex64_at(src: bytes, pos: int, fallback: int) -> int`

Parses a 64-bit hexadecimal integer at `src[pos..]`, returning `fallback` on invalid syntax or overflow.

- Given `0 <= pos <= len(src)`

| src | pos | fallback | returns |
| --- | --- | --- | --- |
| "0xFF;" | 0 | FALLBACK | 0xFF |
| "0X0" | 0 | FALLBACK | 0 |
| "deadBEEF" | 0 | FALLBACK | 0xDEADBEEF |
| "p=0x1A2B" | 2 | FALLBACK | 0x1A2B |
| "7fffffffffffffff" | 0 | FALLBACK | I64_MAX |
| "10000000000000000" | 0 | FALLBACK | FALLBACK |
| "0x" | 0 | FALLBACK | FALLBACK |
| "" | 0 | FALLBACK | FALLBACK |

### `parse_ipv4_slice(src: bytes, off: int, n: int) -> int`

Parses an IPv4 dotted-quad slice (`src[off..off+n]`) or `"localhost"` (case-insensitive) into a
host-order unsigned 32-bit integer (`0..=4294967295`), returning `NO_PARSE` (`-1`) if invalid.

- Given `0 <= off <= len(src) and 0 <= n <= len(src) - off`
- Returns `NO_PARSE <= result <= 4294967295`

| src | off | n | returns |
| --- | --- | --- | --- |
| "host=127.0.0.1;" | 5 | 9 | 2130706433 |
| "LOCALHOST" | 0 | 9 | 2130706433 |
| "256.0.0.1" | 0 | 9 | NO_PARSE |

### `parse_ipv4(host: bytes) -> int`

Parses an IPv4 dotted-quad string (e.g. `"127.0.0.1"`, `"0.0.0.0"`) or `"localhost"` into a
host-order unsigned 32-bit integer (`0..=4294967295`), or returns `NO_PARSE` (`-1`) if invalid.

- Returns `NO_PARSE <= result <= 4294967295`

| host | returns |
| --- | --- |
| "127.0.0.1" | 2130706433 |
| "localhost" | 2130706433 |
| "0.0.0.0" | 0 |
| "255.255.255.255" | 4294967295 |
| "999.0.0.1" | NO_PARSE |
| "127.0.1" | NO_PARSE |
| "not-an-ip" | NO_PARSE |
