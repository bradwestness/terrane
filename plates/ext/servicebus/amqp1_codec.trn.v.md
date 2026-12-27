# ext/servicebus/amqp1_codec

Pure (`Only: alloc`), Z3-verified OASIS AMQP 1.0 binary framing, primitive type encoders/decoders,
compound list/map/described-value builders, and complete `O(N)` high-nibble value skipper.

## Constants
- `FRAME_AMQP = 0`
- `FRAME_SASL = 1`
- `DESC_OPEN = 16`
- `DESC_BEGIN = 17`
- `DESC_ATTACH = 18`
- `DESC_FLOW = 19`
- `DESC_TRANSFER = 20`
- `DESC_DISPOSITION = 21`
- `DESC_DETACH = 22`
- `DESC_END = 23`
- `DESC_CLOSE = 24`
- `DESC_ERROR = 29`
- `DESC_ACCEPTED = 36`
- `DESC_REJECTED = 37`
- `DESC_RELEASED = 38`
- `DESC_MODIFIED = 39`
- `DESC_SOURCE = 40`
- `DESC_TARGET = 41`
- `DESC_SASL_MECHS = 64`
- `DESC_SASL_INIT = 65`
- `DESC_SASL_OUTCOME = 68`
- `DESC_HEADER = 112`
- `DESC_DELIVERY_ANN = 113`
- `DESC_MSG_ANN = 114`
- `DESC_PROPERTIES = 115`
- `DESC_APP_PROPS = 116`
- `DESC_DATA = 117`
- `DESC_AMQP_VALUE = 119`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Behavior

### `amqp1_proto_header(sasl: bool) -> bytes`
Returns the 8-byte AMQP 1.0 protocol header (`"AMQP\x03\x01\x00\x00"` when `sasl` is `true`,
`"AMQP\x00\x01\x00\x00"` when `sasl` is `false`).
- Returns `len(result) == 8`

| sasl | returns |
| --- | --- |
| true | b"AMQP\x03\x01\x00\x00" |
| false | b"AMQP\x00\x01\x00\x00" |

### `amqp1_wrap_frame(frame_type: int, channel: int, payload: bytes) -> bytes`
Wraps `payload` in an 8-byte AMQP 1.0 frame header (`u32be size`, `doff=2`, `frame_type`,
`u16be channel`).
- Given `0 <= frame_type <= 1 and 0 <= channel <= 65535 and len(payload) <= 16777216`
- Returns `len(result) == len(payload) + 8`

### `amqp1_parse_frame_hdr(hdr8: bytes) -> FrameHdr`
Parses an 8-byte AMQP 1.0 frame header (`size >= 8`, `doff >= 2`, `frame_type`, `channel`).
Rejects headers shorter than 8 bytes, `size < doff * 4`, or `size > 16777224`.
- When `len(hdr8) < 8`, returns `not result.ok`

### `enc_null() -> bytes`
Encodes AMQP 1.0 `null` (`0x40`).
- Returns `len(result) == 1`

### `enc_bool(v: bool) -> bytes`
Encodes AMQP 1.0 `boolean` (`0x41` true / `0x42` false).
- Returns `len(result) == 1`

### `enc_ubyte(v: int) -> bytes`
Encodes AMQP 1.0 `ubyte` (`0x50` + low 8 bits).
- Returns `len(result) == 2`

### `enc_ushort(v: int) -> bytes`
Encodes AMQP 1.0 `ushort` (`0x60` + big-endian 16-bit integer).
- Returns `len(result) == 3`

### `enc_uint(v: int) -> bytes`
Encodes AMQP 1.0 `uint` (`0x43` for `0`, `0x52` + 1 byte for `1..=255`, or `0x70` + 4 bytes).
- Returns `1 <= len(result) <= 5`

### `enc_ulong(v: int) -> bytes`
Encodes AMQP 1.0 `ulong` (`0x44` for `0`, `0x53` + 1 byte for `1..=255`, or `0x80` + 8 bytes).
- Returns `1 <= len(result) <= 9`

### `enc_vbin(b: bytes) -> bytes`
Encodes AMQP 1.0 `binary` (`vbin8` `0xa0` for `< 256` bytes, else `vbin32` `0xb0`).
- Returns `len(result) >= 2`

### `enc_str(s: bytes) -> bytes`
Encodes AMQP 1.0 UTF-8 `string` (`str8` `0xa1` for `< 256` bytes, else `str32` `0xb1`).
- Returns `len(result) >= 2`

### `enc_sym(s: bytes) -> bytes`
Encodes AMQP 1.0 `symbol` (`sym8` `0xa3` for `< 256` bytes, else `sym32` `0xb3`).
- Returns `len(result) >= 2`

### `enc_list_raw(count: int, items_bytes: bytes) -> bytes`
Wraps `count` pre-encoded AMQP 1.0 elements in `list0` (`0x45`), `list8` (`0xc0`), or `list32` (`0xd0`).
- Given `count >= 0`
- Returns `len(result) >= 1`

### `enc_map_raw(pair_count: int, kv_bytes: bytes) -> bytes`
Wraps `pair_count` pre-encoded key/value pairs (`2 * pair_count` elements) in `map8` (`0xc1`) or
`map32` (`0xd1`).
- Given `pair_count >= 0`
- Returns `len(result) >= 3`

### `enc_described(code: int, value_bytes: bytes) -> bytes`
Wraps `value_bytes` with numeric AMQP 1.0 descriptor `0x00` + `enc_ulong(code)`.
- Given `code >= 0`
- Returns `len(result) >= 2`

### `amqp1_skip_val(buf: bytes, pos: int) -> int`
Skips one complete AMQP 1.0 value (primitive, variable, compound list/map, array, or described
value up to nesting depth 8) starting at `pos` in `buf`. Returns the next byte offset
(`pos < result <= len(buf)`) on success, or `-1` on truncated/malformed input.
- Returns `result == -1 or (pos < result and result <= len(buf))`

### `amqp1_read_descriptor(buf: bytes, pos: int) -> DescRead`
Reads a numeric described-value header (`0x00` + `ulong` descriptor) at `pos`, returning
`ok=true`, `code`, and `val_pos` (offset of the described value).
- When `pos < 0 or pos >= len(buf)`, returns `not result.ok`

### `amqp1_read_uint(buf: bytes, pos: int) -> IntRead`
Decodes an AMQP 1.0 integer (`uint0`, `ulong0`, `ubyte`, `smalluint`, `smallulong`, `smallint`,
`ushort`, `uint`, `int`, `ulong`) at `pos`.
- When `pos < 0 or pos >= len(buf)`, returns `not result.ok`

### `amqp1_read_bytes(buf: bytes, pos: int) -> BytesRead`
Decodes an AMQP 1.0 `vbin8`/`vbin32`/`str8`/`str32`/`sym8`/`sym32` value at `pos`.
- When `pos < 0 or pos >= len(buf)`, returns `not result.ok`

### `amqp1_read_list_hdr(buf: bytes, pos: int) -> ListHdr`
Decodes an AMQP 1.0 `list0`/`list8`/`list32` or `map8`/`map32` header at `pos`, returning
element `count`, `items_pos`, and `end_pos`.
- When `pos < 0 or pos >= len(buf)`, returns `not result.ok`
