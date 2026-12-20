# cli/argv/tlv

Reusable TLV response decoders for `cli/argv/router::parse_argv` command plans (`[0, cmd_id, (tag, len_u32_le, payload)*]`) and little-endian integer readers shared across the capability-scoped tool binaries.

## Dependencies
- `std` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `read_u32_le(b: bytes, off: int) -> int`

Reads an unsigned 32-bit little-endian integer from `b[off..off+4]`, returning `0` if out of bounds.

- Returns `result >= 0`

| b | off | returns |
| --- | --- | --- |
| b"\x01\x02\x00\x00" | 0 | 513 |
| b"\x01\x02" | 0 | 0 |
| b"\x01\x02\x03\x04" | -1 | 0 |

### `read_i64_le(b: bytes, off: int) -> int`

Reads a signed 64-bit little-endian integer from `b[off..off+8]`, returning `0` if out of bounds.

| b | off | returns |
| --- | --- | --- |
| b"\x05\x00\x00\x00\x00\x00\x00\x00" | 0 | 5 |
| b"\x05\x00" | 0 | 0 |

### `find_tlv_bytes_nth(res: bytes, want_tag: int, nth: int) -> bytes`

Finds the `nth` (0-based) TLV payload matching `want_tag` in `res[2..]`, returning an empty slice if absent.

- Returns `len(result) >= 0`

| res | want_tag | nth | returns |
| --- | --- | --- | --- |
| b"\x00\x01\x01\x03\x00\x00\x00foo\x01\x03\x00\x00\x00bar" | 1 | 0 | "foo" |
| b"\x00\x01\x01\x03\x00\x00\x00foo\x01\x03\x00\x00\x00bar" | 1 | 1 | "bar" |
| b"\x00\x01\x01\x03\x00\x00\x00foo" | 2 | 0 | "" |

### `find_tlv_bytes(res: bytes, want_tag: int) -> bytes`

Finds the first TLV payload matching `want_tag` in `res[2..]`.

- Returns `len(result) >= 0`

| res | want_tag | returns |
| --- | --- | --- |
| b"\x00\x01\x01\x03\x00\x00\x00foo" | 1 | "foo" |
| b"\x00\x01" | 1 | "" |

### `collect_tlv_bytes_nul(res: bytes, want_tag: int) -> bytes`

Collects all TLV payloads matching `want_tag` in `res[2..]`, joined by NUL (`0x00`) bytes.

- Returns `len(result) >= 0`

| res | want_tag | returns |
| --- | --- | --- |
| b"\x00\x06\x14\x01\x00\x00\x00a\x14\x01\x00\x00\x00b" | 20 | b"a\x00b" |
| b"\x00\x06" | 20 | "" |

### `has_tlv_tag(res: bytes, want_tag: int) -> bool`

Returns `true` iff `res[2..]` contains at least one TLV entry with `want_tag`.

| res | want_tag | returns |
| --- | --- | --- |
| b"\x00\x01\x02\x00\x00\x00\x00" | 2 | true |
| b"\x00\x01\x02\x00\x00\x00\x00" | 3 | false |
