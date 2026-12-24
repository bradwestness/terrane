# ext/kafka/codec

Pure-Terrane, Z3-verified **XXH32**, **LZ4 Frame** (`CODEC_LZ4 = 3`), and **Kafka Snappy**
(`CODEC_SNAPPY = 2`, both `xerial/snappy-java` framed and raw Snappy blocks) compressors and
decompression-bomb-bounded decoders (`Only: alloc`) for Apache Kafka RecordBatch v2.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Overflow: checked
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500

## Behavior

### `xxh32_slice(src: bytes, start: int, length: int, seed: int) -> int`
Computes the 32-bit xxHash (XXH32) of `src[start..start+length]` with `seed` (used for LZ4 Frame
header/block/content checksums). Returns `0` if out of bounds.
- Returns `0 <= result <= 4294967295`

| src | start | length | seed | returns |
| --- | --- | --- | --- | --- |
| "" | 0 | 0 | 0 | 46947589 |
| "\x60\x40" | 0 | 2 | 0 | 807043688 |

### `lz4_compress_frame(src: bytes) -> bytes`
Compresses `src` into a standard LZ4 Frame (`0x184D2204`, `FLG = 0x60`, `BD = 0x40`, verified
XXH32 header checksum `0x82`, 4-byte hash-table LZ4 blocks with automatic uncompressed fallback,
and `0x00000000` EndMark).
- Returns `len(result) >= 11`

| src | returns |
| --- | --- |
| "" | "\x04\x22\x4d\x18\x60\x40\x82\x00\x00\x00\x00" |

### `lz4_decompress_frame(src: bytes, max_out: int) -> bytes`
Validates an LZ4 Frame (magic, descriptor flags, XXH32 header checksum, optional content size /
dict ID / block checksums) and decompresses all blocks up to `max_out` bytes. Returns
`"\x00" + decoded` on success or `"\x01<reason>"` on error.
- Given `0 <= max_out <= 16777216`
- Returns `len(result) >= 1`

| src | max_out | returns |
| --- | --- | --- |
| "" | 1024 | "\x01truncated LZ4 frame" |
| "\x04\x22\x4d\x18\x60\x40\x82\x00\x00\x00\x00" | 1024 | "\x00" |

### `snappy_compress_xerial(src: bytes) -> bytes`
Compresses `src` into Kafka's `xerial/snappy-java` framed format (`\x82SNAPPY\x00`, version 1,
compat 1, followed by `[u32_be chunk_len][raw Snappy block]` chunks).
- Returns `len(result) >= 16`

| src | returns |
| --- | --- |
| "" | "\x82SNAPPY\x00\x00\x00\x00\x01\x00\x00\x00\x01" |

### `snappy_decompress_kafka(src: bytes, max_out: int) -> bytes`
Decompresses either Kafka `xerial/snappy-java` framed Snappy (`\x82SNAPPY\x00` magic) or a raw
Snappy block up to `max_out` bytes, supporting all four Snappy tag types (`literal`, `copy-1`,
`copy-2`, `copy-4`). Returns `"\x00" + decoded` on success or `"\x01<reason>"` on error.
- Given `0 <= max_out <= 16777216`
- Returns `len(result) >= 1`

| src | max_out | returns |
| --- | --- | --- |
| "" | 1024 | "\x01empty Snappy payload" |
| "\x82SNAPPY\x00\x00\x00\x00\x01\x00\x00\x00\x01" | 1024 | "\x00" |

### `codec_roundtrip_ok(kind: int, src: bytes) -> bool`
Compresses `src` with `kind` (`2 = Snappy`, `3 = LZ4`) and verifies lossless decompression.

| kind | src | returns |
| --- | --- | --- |
| 2 | "snappy-kafka-snappy-kafka-snappy-kafka-12345" | true |
| 3 | "lz4-kafka-lz4-kafka-lz4-kafka-67890" | true |
| 9 | "bad" | false |
