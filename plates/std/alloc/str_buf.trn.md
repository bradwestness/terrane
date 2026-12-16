# std/alloc/str_buf

Growable `StrBuf` text, binary, and RFC 8259 JSON builder backed by bulk `memory.copy` and
`std/core/fmt`. Eliminates manual `(out, wr)` write cursors, decimal formatting loops,
little-endian TLV framing, and JSON string escaping boilerplate.

## Dependencies
- `std/core` (allow: `pure`)

## Limits
- Wasm size: <= 4 KB
- Fuel: <= 50,000
- Overflow: checked

## Invariants
- `StrBuf`: `0 <= count <= len(data)`

## Behavior

### `str_buf_new(cap: int) -> StrBuf`

Allocates an empty growable `StrBuf` with initial byte capacity `cap`.

- Given `0 <= cap <= 65536`
- Returns `result.count == 0 and len(result.data) == cap`

### `str_buf_push_u8(b: StrBuf, byte: int) -> int`

Appends the low 8 bits of `byte` to `b` (auto-growing backing storage if needed) and returns the new length.

- Given `b.count < 67108864`
- Returns `result == b.count and result >= 1`

### `str_buf_push_bytes(b: StrBuf, src: bytes) -> int`

Appends all bytes of `src` to `b` via bulk `memory.copy` and returns the new length.

- Given `b.count + len(src) <= 67108864`
- Returns `result == b.count`

### `str_buf_push_slice(b: StrBuf, src: bytes, start: int, length: int) -> int`

Appends `src[start..start+length]` to `b` (no-op if out of bounds or overflow) and returns the new length.

- Given `b.count <= 67108864`
- Returns `result == b.count`

### `str_buf_push_u32_le(b: StrBuf, value: int) -> int`

Appends the low 32 bits of `value` in little-endian byte order and returns the new length.

- Given `b.count + 4 <= 67108864`
- Returns `result == b.count`

### `str_buf_push_i64(b: StrBuf, value: int) -> int`

Formats signed 64-bit `value` in base 10 via `std/core/fmt::write_i64` into `b` and returns the new length.

- Given `b.count + 20 <= 67108864`
- Returns `result == b.count`

### `str_buf_push_json_str(b: StrBuf, src: bytes) -> int`

Appends `src` wrapped in double quotes with full RFC 8259 JSON escaping (`\"`, `\\`, `\b`, `\f`, `\n`, `\r`, `\t`, `\u00XX` for control bytes `< 0x20`).

- Given `len(src) <= 1048576 and b.count + len(src) * 6 + 2 <= 67108864`
- Returns `result == b.count and result >= len(src) + 2`

### `str_buf_finish(b: StrBuf) -> bytes`

Returns a tightly sized copy of the written bytes `b.data[0..b.count]`.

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
