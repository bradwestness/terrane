# std/alloc/str_buf

Growable `StrBuf` text, binary, TLV, LEB128, and RFC 8259 JSON builder backed by bulk
`memory.copy` and `std/core/fmt`. All `str_buf_push_*` operations enforce the 64 MiB buffer cap
internally so callers never need redundant wrapper functions or capacity preconditions.

## Dependencies
- `std/core` (allow: `pure`)

## Limits
- Wasm size: <= 8 KB
- Fuel: <= 50,000
- Overflow: checked

## Invariants
- `StrBuf`: `0 <= count <= len(data)`

## Guidance
- Primary growable UTF-8/byte builder. On hot paths (such as HTTP workers), keep one `StrBuf` across requests and clear it with `str_buf_reset` (zero allocation), prefer `str_buf_push_slice` / `str_buf_push_json_str_slice` over temporary copies, and read without copying via `str_buf_as_bytes`.

## Behavior

### `str_buf_new(cap: int) -> StrBuf`

Allocates an empty growable `StrBuf` with initial byte capacity `cap`.

- Given `0 <= cap <= 65536`
- Returns `result.count == 0 and len(result.data) == cap`

### `str_buf_reset(b: StrBuf) -> unit`

Resets `b` to length `0` while keeping its allocated backing buffer for zero-allocation reuse across requests or iterations.

- Returns `b.count == 0 and len(b.data) == old(len(b.data))`


### `str_buf_push_u8(b: StrBuf, byte: int) -> int`

Appends the low 8 bits of `byte` to `b` (auto-growing backing storage if needed, no-op at the 64 MiB cap) and returns the new length.

- Returns `result == b.count and result >= 1 and old(b.count) <= b.count <= old(b.count) + 1`

### `str_buf_push_bytes(b: StrBuf, src: bytes) -> int`

Appends all bytes of `src` to `b` via bulk `memory.copy` (no-op if adding `src` would exceed 64 MiB) and returns the new length.

- Returns `result == b.count and b.count >= old(b.count) and (old(b.count) + len(src) <= 67108864 implies b.count == old(b.count) + len(src))`

### `str_buf_push_slice(b: StrBuf, src: bytes, start: int, length: int) -> int`

Appends `src[start..start+length]` to `b` (no-op if out of bounds or exceeding 64 MiB) and returns the new length.

- Returns `result == b.count and b.count >= old(b.count)`

### `str_buf_push_u16_le(b: StrBuf, value: int) -> int`

Appends the low 16 bits of `value` in little-endian byte order and returns the new length.

- Returns `result == b.count and result >= 2 and b.count >= old(b.count)`

### `str_buf_push_u32_le(b: StrBuf, value: int) -> int`

Appends the low 32 bits of `value` in little-endian byte order and returns the new length.

- Returns `result == b.count and result >= 4 and b.count >= old(b.count)`

### `str_buf_push_i64_le(b: StrBuf, value: int) -> int`

Appends all 64 bits of `value` in little-endian byte order and returns the new length.

- Returns `result == b.count and result >= 8 and b.count >= old(b.count)`

### `str_buf_push_u16_bytes(b: StrBuf, src: bytes) -> int`

Appends a `u16_le` length prefix followed by `src` (clamping length to 65535 if needed) and returns the new length.

- Returns `result == b.count and result >= 2 and b.count >= old(b.count)`

### `str_buf_push_u32_bytes(b: StrBuf, src: bytes) -> int`

Appends a `u32_le` length prefix followed by `src` and returns the new length.

- Returns `result == b.count and result >= 4 and b.count >= old(b.count)`

### `str_buf_push_u32_slice(b: StrBuf, src: bytes, start: int, length: int) -> int`

Appends a `u32_le` length prefix followed by `src[start..start+length]` (writes a `0` length prefix if the slice is empty or out of bounds) and returns the new length.

- Returns `result == b.count and result >= 4 and b.count >= old(b.count)`

### `str_buf_push_uleb128(b: StrBuf, value: int) -> int`

Appends the unsigned LEB128 encoding of `max(0, value)` and returns the new length.

- Returns `result == b.count and result >= 1 and b.count >= old(b.count)`

### `str_buf_push_i64(b: StrBuf, value: int) -> int`

Formats signed 64-bit `value` in base 10 via `std/core/fmt::write_i64` into `b` and returns the new length.

- Returns `result == b.count and b.count >= old(b.count)`

### `str_buf_push_u64(b: StrBuf, value: int) -> int`

Formats unsigned 64-bit bit-pattern `value` in base 10 via `std/core/fmt::write_u64` into `b` and returns the new length.

- Returns `result == b.count and b.count >= old(b.count)`

### `str_buf_push_json_str(b: StrBuf, src: bytes) -> int`

Appends `src` wrapped in double quotes with full RFC 8259 JSON escaping (`\"`, `\\`, `\b`, `\f`, `\n`, `\r`, `\t`, `\u00XX` for control bytes `< 0x20`; no-op if `len(src) > 1 MiB` or the 64 MiB buffer cap would be exceeded).

- Returns `result == b.count and b.count >= old(b.count)`

### `str_buf_push_json_str_slice(b: StrBuf, src: bytes, start: int, length: int) -> int`

Zero-copy slice variant of `str_buf_push_json_str` that escapes and appends `src[start..start+length)` wrapped in double quotes without allocating an intermediate `bytes` slice (no-op if slice bounds are invalid, `length > 1 MiB`, or the 64 MiB buffer cap would be exceeded).

- Returns `result == b.count and b.count >= old(b.count)`

### `str_buf_finish(b: StrBuf) -> bytes`

Returns a tightly sized copy of the written bytes `b.data[0..b.count]`.

- Returns `len(result) == b.count`

### `str_buf_as_bytes(b: StrBuf) -> bytes`

Returns a zero-copy `bytes` view over the written prefix `b.data[0..b.count]`.

- Returns `len(result) == b.count`

### `str_buf_json_kv_demo(key: bytes, val_num: int) -> bytes`

Builds a compact JSON object `{"<escaped key>":<val_num>}` using `StrBuf`.

- Given `len(key) <= 4096`
- Returns `len(result) >= 1`

| key | val_num | returns |
| --- | --- | --- |
| "ok" | 42 | "{\"ok\":42}" |
| "a\"b\\c" | -7 | "{\"a\\\"b\\\\c\":-7}" |
| "line\n\t" | 0 | "{\"line\\n\\t\":0}" |
| "" | 100 | "{\"\":100}" |

#### Fuzz (25 runs, `k`: ascii(0..=24), `v`: int(-1000..=1000))
- `len(str_buf_json_kv_demo(k, v)) >= len(k) + 6`

### `str_buf_tlv_demo(tag: int, num: int, payload: bytes) -> bytes`

Encodes `[u16_le tag][i64_le num][uleb128 len(payload)][u32_bytes payload]` to exercise `StrBuf` binary and TLV framing.

- Given `len(payload) <= 4096`
- Returns `len(result) >= 4`

| tag | num | payload | returns |
| --- | --- | --- | --- |
| 1 | 2 | "hi" | b"\x01\x00\x02\x00\x00\x00\x00\x00\x00\x00\x02\x02\x00\x00\x00hi" |
| 258 | -1 | "" | b"\x02\x01\xff\xff\xff\xff\xff\xff\xff\xff\x00\x00\x00\x00\x00" |
