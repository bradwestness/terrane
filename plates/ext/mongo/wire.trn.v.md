# ext/mongo/wire

Pure-Terrane, Z3-verified MongoDB wire protocol codec (`Only: alloc`): `OP_MSG` (2013) section
kind-0 framing and `OP_COMPRESSED` (2012) Zstd (`COMPRESSOR_ZSTD = 3`) & Noop
(`COMPRESSOR_NOOP = 0`) compression/decompression with strict `max_out` decompression-bomb
ceilings and BSON v1.1 reply validation.

## Constants
- `OP_COMPRESSED = 2012`
- `OP_MSG = 2013`
- `COMPRESSOR_NOOP = 0`
- `COMPRESSOR_ZSTD = 3`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/compress` (allow: `alloc`)

## Limits
- Wasm size: <= 96 KB
- Memory: <= 4 MB
- Fuel: <= 15,000,000
- Overflow: checked
- Max fn branches: <= 35
- Max file lines: <= 500

## Behavior

### `encode_op_msg(req_id: int, doc_bytes: bytes) -> bytes`
Frames BSON document `doc_bytes` as a complete MongoDB `OP_MSG` (`2013`) wire message
(`[MsgHeader 16B][flagBits 4B = 0][sectionKind 1B = 0][doc_bytes]`).
- Returns `len(result) >= 21`

| req_id | doc_bytes | returns |
| --- | --- | --- |
| 1 | "\x05\x00\x00\x00\x00" | "\x1a\x00\x00\x00\x01\x00\x00\x00\x00\x00\x00\x00\xdd\x07\x00\x00\x00\x00\x00\x00\x00\x05\x00\x00\x00\x00" |

### `encode_op_compressed_msg(req_id: int, doc_bytes: bytes, compressor_id: int) -> bytes`
Compresses an `OP_MSG` payload (`[flagBits][0x00][doc_bytes]`) using `COMPRESSOR_ZSTD` (`3`)
or `COMPRESSOR_NOOP` (`0`) and frames it as a MongoDB `OP_COMPRESSED` (`2012`) wire message.
Falls back to uncompressed `OP_MSG` if `compressor_id` is unsupported or compression fails.
- Returns `len(result) >= 21`

### `decode_wire_reply(frame_bytes: bytes, max_out: int) -> MongoReply`
Parses a complete MongoDB wire frame (`OP_MSG` `2013` or `OP_COMPRESSED` `2012` with Zstd or
Noop compression bounded by `max_out`), extracts its Section Kind `0` BSON document, and
validates it via `ext/mongo/bson::bson_validate`.
- Given `0 <= max_out <= 16777216`
- When `len(frame_bytes) < 16`, returns `not result.ok`
