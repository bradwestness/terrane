# ext/redis/resp

Pure, Z3-verified **RESP2 / RESP3** wire-protocol encoder and streaming frame decoder (`Only: alloc`).
Supports Simple Strings (`+`), Errors (`-`), Integers (`:`), Bulk Strings (`$`), Arrays (`*`),
RESP3 Null (`_`), Booleans (`#`), Doubles (`,`), Maps (`%`), Sets (`~`), and Pub/Sub Push (`>`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Constants
- `RESP_INCOMPLETE = 0`
- `RESP_SIMPLE = 1`
- `RESP_ERROR = 2`
- `RESP_INT = 3`
- `RESP_BULK = 4`
- `RESP_ARRAY = 5`
- `RESP_NULL = 6`
- `RESP_BOOL = 7`
- `RESP_DOUBLE = 8`
- `RESP_MAP = 9`
- `RESP_PUSH = 10`
- `RESP_INVALID = -1`

## Limits
- Wasm size: <= 48 KB
- Memory: <= 1 MB
- Fuel: <= 1,000,000
- Overflow: checked

## Behavior

### `append_bulk_arg(out: std/alloc/str_buf::StrBuf, arg: bytes) -> unit`

Appends `$<len(arg)>\r\n<arg>\r\n` onto `out`.

### `encode_cmd1(a1: bytes) -> bytes`

Encodes a 1-argument RESP command array (`*1\r\n$...\r\n`).

### `encode_cmd2(a1: bytes, a2: bytes) -> bytes`

Encodes a 2-argument RESP command array.

### `encode_cmd3(a1: bytes, a2: bytes, a3: bytes) -> bytes`

Encodes a 3-argument RESP command array.

### `encode_cmd4(a1: bytes, a2: bytes, a3: bytes, a4: bytes) -> bytes`

Encodes a 4-argument RESP command array.

### `encode_cmd5(a1: bytes, a2: bytes, a3: bytes, a4: bytes, a5: bytes) -> bytes`

Encodes a 5-argument RESP command array.

### `encode_cmd_packed(packed_nul_args: bytes) -> bytes`

Encodes a `\x00`-delimited sequence of command arguments as a canonical RESP array.

### `decode_frame(buf: bytes, off: int) -> RespVal`

Decodes one complete RESP2/RESP3 frame starting at `off` in `buf`. Returns `kind == RESP_INCOMPLETE`
when more socket bytes are needed, `kind == RESP_INVALID` on malformed wire framing, or a complete
`RespVal` with exact `consumed` byte length and `raw_body` payload.

### `array_item(frame_raw: bytes, idx: int) -> RespVal`

Extracts the 0-based element `idx` from an aggregate RESP frame (`RESP_ARRAY`, `RESP_MAP`, or
`RESP_PUSH`), returning `RESP_NULL` / `ok = false` when out of bounds.
