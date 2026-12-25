# std/proto/wire

Z3-verified Protocol Buffers v3 binary wire codec (`zigzag_encode_i32`, `zigzag_decode_i32`,
`zigzag_encode_i64`, `zigzag_decode_i64`, `pb_put_varint_raw`, `pb_decode_varint`, `pb_put_tag`,
`pb_put_varint`, `pb_put_bool`, `pb_put_sint32`, `pb_put_sint64`, `pb_put_fixed32`,
`pb_put_fixed64`, `pb_put_bytes`, `pb_put_packed_varints`, `pb_put_packed_fixed32`,
`pb_put_packed_fixed64`, `pb_append_raw`, `pb_next_field`, `pb_validate`, `pb_field_bytes`,
`pb_field_raw`, `pb_get_varint`, `pb_get_sint64`, `pb_get_fixed32`, `pb_get_fixed64`,
`pb_get_bytes`, `pb_decode_packed_varints`, `pb_collect_unknown`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 24 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked

## Guidance
- Low-level Protobuf v3 wire encoder/decoder; for typed service/message codecs prefer declarative `## Grpc` in `_plate.trn.v.md` or `terrane gen --from proto`.

## Behavior

### `zigzag_encode_i32(v: int) -> int`

Encodes signed 32-bit integer `v` into its unsigned 32-bit Protobuf ZigZag representation.

### `zigzag_decode_i32(u: int) -> int`

Decodes unsigned 32-bit ZigZag value `u` into its signed 32-bit integer value.

### `zigzag_encode_i64(v: int) -> int`

Encodes signed 64-bit integer `v` into its 64-bit Protobuf ZigZag bit pattern.

### `zigzag_decode_i64(u: int) -> int`

Decodes 64-bit ZigZag value `u` back into its signed 64-bit integer value.

### `pb_put_varint_raw(out: std/alloc/str_buf::StrBuf, v: int) -> unit`

Appends the unsigned 64-bit LEB128 varint encoding of `v` (1..=10 bytes) to `out`.

### `pb_decode_varint(src: bytes, off: int) -> PbVarint`

Decodes an unsigned 64-bit LEB128 varint from `src` starting at `off`, rejecting truncated inputs
and overlong encodings (`> 10` bytes or 10th byte `> 1`).

### `pb_put_tag(out: std/alloc/str_buf::StrBuf, field_num: int, wire_type: int) -> bool`

Encodes a Protobuf v3 field tag `(field_num << 3) | wire_type`, rejecting invalid field numbers
(`< 1` or `> 536870911`) or wire types outside `{0, 1, 2, 5}`.

### `pb_put_varint(out: std/alloc/str_buf::StrBuf, field_num: int, v: int) -> bool`

Appends wire-type 0 (`WT_VARINT`) field `field_num` with value `v`.

### `pb_put_bool(out: std/alloc/str_buf::StrBuf, field_num: int, v: bool) -> bool`

Appends wire-type 0 boolean field `field_num` (`1` for `true`, `0` for `false`).

### `pb_put_sint32(out: std/alloc/str_buf::StrBuf, field_num: int, v: int) -> bool`

Appends ZigZag-encoded `sint32` field `field_num`.

### `pb_put_sint64(out: std/alloc/str_buf::StrBuf, field_num: int, v: int) -> bool`

Appends ZigZag-encoded `sint64` field `field_num`.

### `pb_put_fixed32(out: std/alloc/str_buf::StrBuf, field_num: int, v: int) -> bool`

Appends wire-type 5 (`WT_I32`) little-endian 32-bit field `field_num`.

### `pb_put_fixed64(out: std/alloc/str_buf::StrBuf, field_num: int, v: int) -> bool`

Appends wire-type 1 (`WT_I64`) little-endian 64-bit field `field_num`.

### `pb_put_bytes(out: std/alloc/str_buf::StrBuf, field_num: int, data: bytes) -> bool`

Appends wire-type 2 (`WT_LEN`) length-delimited field `field_num` carrying `data` (used for
`bytes`, `string`, and nested submessages).

### `pb_put_packed_varints(out: std/alloc/str_buf::StrBuf, field_num: int, vals: buf, count: int) -> bool`

Appends a Proto3 packed repeated varint field (`WT_LEN`) encoding `vals[0..count)`.

### `pb_put_packed_fixed32(out: std/alloc/str_buf::StrBuf, field_num: int, vals: buf, count: int) -> bool`

Appends a Proto3 packed repeated `fixed32` field (`WT_LEN`) encoding `vals[0..count)`.

### `pb_put_packed_fixed64(out: std/alloc/str_buf::StrBuf, field_num: int, vals: buf, count: int) -> bool`

Appends a Proto3 packed repeated `fixed64` field (`WT_LEN`) encoding `vals[0..count)`.

### `pb_append_raw(out: std/alloc/str_buf::StrBuf, raw: bytes) -> unit`

Appends raw pre-encoded Protobuf wire bytes (such as preserved unknown fields) verbatim to `out`.

### `pb_next_field(src: bytes, off: int) -> PbField`

Parses the next Protobuf v3 field at byte offset `off` in `src`, returning `eof == true` at end
of buffer, `ok == false` on malformed tags/varints/truncated payloads, or a validated `PbField`
including exact `raw_off`/`raw_len` wire span for unknown-field preservation.

### `pb_validate(src: bytes, max_depth: int) -> bool`

Validates that `src` is a well-formed Protobuf v3 wire message with bounded length-delimited
framing and `max_depth` clamped to `[1, 64]`.

### `pb_field_bytes(src: bytes, f: PbField) -> bytes`

Returns a copy of the payload slice `src[f.data_off .. f.data_off + f.data_len)`.

### `pb_field_raw(src: bytes, f: PbField) -> bytes`

Returns a copy of the complete wire field bytes `src[f.raw_off .. f.raw_off + f.raw_len)`.

### `pb_get_varint(src: bytes, field_num: int) -> PbInt`

Scans `src` and returns the last wire-type 0 value for `field_num` (Proto3 last-value-wins).

### `pb_get_sint64(src: bytes, field_num: int) -> PbInt`

Scans `src` and returns the ZigZag-decoded last `sint64` value for `field_num`.

### `pb_get_fixed32(src: bytes, field_num: int) -> PbInt`

Scans `src` and returns the last little-endian 32-bit value for `field_num`.

### `pb_get_fixed64(src: bytes, field_num: int) -> PbInt`

Scans `src` and returns the last little-endian 64-bit value for `field_num`.

### `pb_get_bytes(src: bytes, field_num: int) -> PbBytes`

Scans `src` and returns the last length-delimited (`WT_LEN`) payload for `field_num`.

### `pb_decode_packed_varints(src: bytes, data_off: int, data_len: int, out: buf, max_out: int) -> int`

Decodes a packed repeated varint slice `src[data_off..data_off+data_len)` into `out[0..max_out)`,
returning the element count (`>= 0`) or `-1` on malformed varint or overflow.

- Returns `result >= -1`

### `pb_collect_unknown(src: bytes, known_fields: buf, known_count: int) -> bytes`

Scans `src` and concatenates verbatim wire bytes of every field whose `field_num` is not listed
in `known_fields[0..known_count)`.
