# std/alloc/str_buf

Growable `StrBuf` text, binary, and RFC 8259 JSON builder backed by bulk `memory.copy` and
`std/core/fmt`. Eliminates manual `(out, wr)` write cursors, decimal formatting loops,
little-endian TLV framing, and JSON string escaping boilerplate.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: none)

## Limits
- Wasm size: <= 4 KB
- Memory: <= 256 KB
- Fuel: <= 50,000
- Overflow: checked

## Functions

### `str_buf_new(cap: int) -> StrBuf`

Allocates an empty growable `StrBuf` with initial byte capacity `cap`.

#### Contracts
- Given `0 <= cap <= 65536`
- Returns `result.count == 0 && len(result.data) == cap`

### `str_buf_push_u8(b: StrBuf, byte: int) -> int`

Appends the low 8 bits of `byte` to `b` (auto-growing backing storage if needed) and returns the new length.

#### Contracts
- Given `0 <= b.count <= len(b.data) && b.count < 67108864`
- Returns `result == b.count && result >= 1 && b.count <= len(b.data)`

### `str_buf_push_bytes(b: StrBuf, src: bytes) -> int`

Appends all bytes of `src` to `b` via bulk `memory.copy` and returns the new length.

#### Contracts
- Given `0 <= b.count <= len(b.data) && b.count + len(src) <= 67108864`
- Returns `result == b.count && 0 <= b.count <= len(b.data)`

### `str_buf_push_slice(b: StrBuf, src: bytes, start: int, length: int) -> int`

Appends `src[start..start+length]` to `b` (no-op if out of bounds or overflow) and returns the new length.

#### Contracts
- Given `0 <= b.count <= len(b.data) && b.count <= 67108864`
- Returns `result == b.count`

### `str_buf_push_u32_le(b: StrBuf, value: int) -> int`

Appends the low 32 bits of `value` in little-endian byte order and returns the new length.

#### Contracts
- Given `0 <= b.count <= len(b.data) && b.count + 4 <= 67108864`
- Returns `result == b.count`

### `str_buf_push_i64(b: StrBuf, value: int) -> int`

Formats signed 64-bit `value` in base 10 via `std/core/fmt::write_i64` into `b` and returns the new length.

#### Contracts
- Given `0 <= b.count <= len(b.data) && b.count + 20 <= 67108864`
- Returns `result == b.count && 0 <= b.count <= len(b.data)`

### `str_buf_push_json_str(b: StrBuf, src: bytes) -> int`

Appends `src` wrapped in double quotes with full RFC 8259 JSON escaping (`\"`, `\\`, `\b`, `\f`, `\n`, `\r`, `\t`, `\u00XX` for control bytes `< 0x20`).

#### Contracts
- Given `0 <= b.count <= len(b.data) && len(src) <= 1048576 && b.count + len(src) * 6 + 2 <= 67108864`
- Returns `result == b.count && result >= len(src) + 2 && b.count <= len(b.data)`

### `str_buf_finish(b: StrBuf) -> bytes`

Returns a tightly sized copy of the written bytes `b.data[0..b.count]`.

#### Contracts
- Given `0 <= b.count <= len(b.data)`
- Returns `len(result) == b.count`

### `str_buf_json_kv_demo(key: bytes, val_num: int) -> bytes`

Builds a compact JSON object `{"<escaped key>":<val_num>}` using `StrBuf`.

#### Contracts
- Given `len(key) <= 4096`
- Returns `len(result) >= 1`

#### Examples
| key | val_num | returns |
| --- | --- | --- |
| "ok" | 42 | "{\"ok\":42}" |
| "a\"b\\c" | -7 | "{\"a\\\"b\\\\c\":-7}" |
| "line\n\t" | 0 | "{\"line\\n\\t\":0}" |
| "" | 100 | "{\"\":100}" |

#### Property (25 runs, `k`: ascii len `0..=24`, `v` in `-1000..=1000`)
- `len(str_buf_json_kv_demo(k, v)) >= len(k) + 6` == `true`
