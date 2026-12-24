# ext/kafka/batch

Pure-Terrane, Z3-verified Castagnoli CRC32C checksum (`0x82F63B78`), Kafka ZigZag varint/uvarint
codecs, and Kafka RecordBatch v2 (`magic = 2`) encoder/decoder supporting `none` (`0`), `gzip`
(`1`), `snappy` (`2`), `lz4` (`3`), and `zstd` (`4`) compression codecs, idempotent/transactional
producer metadata (`producerId`, `producerEpoch`, `baseSequence`, `isTransactional`,
`isControlBatch`), per-record key/value/headers, strict CRC32C verification, and
decompression-bomb ceilings.

## Constants
- `CODEC_NONE = 0`
- `CODEC_GZIP = 1`
- `CODEC_SNAPPY = 2`
- `CODEC_LZ4 = 3`
- `CODEC_ZSTD = 4`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/compress` (allow: `alloc`)

## Limits
- Wasm size: <= 96 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Overflow: checked
- Max fn branches: <= 35
- Max file lines: <= 500

## Behavior

### `batch_crc32c_slice(src: bytes, start: int, length: int) -> int`
Computes the RFC 3720 Castagnoli CRC-32C checksum (polynomial `0x82F63B78`) of
`src[start..start+length]`. Returns `0` if out of bounds.
- Returns `0 <= result <= 4294967295`

| src | start | length | returns |
| --- | --- | --- | --- |
| "" | 0 | 0 | 0 |
| "123456789" | 0 | 9 | 3808858755 |
| "xx123456789yy" | 2 | 9 | 3808858755 |

### `crc32c(src: bytes) -> int`
Computes the RFC 3720 Castagnoli CRC-32C checksum of `src`.
- Returns `0 <= result <= 4294967295`

| src | returns |
| --- | --- |
| "" | 0 |
| "123456789" | 3808858755 |
| "terrane" | 1228251446 |

### `zigzag_encode(v: int) -> int`
ZigZag-encodes a signed integer `v` (`-1073741824 <= v <= 1073741823`) to an unsigned integer
for Kafka Record v2 varints.
- Given `-1073741824 <= v <= 1073741823`
- Returns `result >= 0`

| v | returns |
| --- | --- |
| 0 | 0 |
| -1 | 1 |
| 1 | 2 |
| -2 | 3 |
| 150 | 300 |

### `zigzag_decode(u: int) -> int`
Decodes a ZigZag-encoded non-negative integer `u` back to a signed integer.
- Given `0 <= u <= 2147483647`

| u | returns |
| --- | --- |
| 0 | 0 |
| 1 | -1 |
| 2 | 1 |
| 3 | -2 |
| 300 | 150 |

### `batch_pack_header(headers: bytes, key: bytes, val: bytes) -> bytes`
Appends one `(key, val)` header pair to a packed header buffer (`[u32_le klen][key][u32_le vlen][val]`).
- Returns `len(result) >= len(headers)`

| headers | key | val | returns |
| --- | --- | --- | --- |
| "" | "k" | "v" | "\x01\x00\x00\x00k\x01\x00\x00\x00v" |

### `batch_pack_record(records: bytes, key: bytes, val: bytes, ts_delta: int, headers: bytes) -> bytes`
Appends one record entry (`key`, `val`, `ts_delta`, packed `headers`) to a packed batch input
buffer for `batch_encode`.
- Returns `len(result) >= len(records)`

| records | key | val | ts_delta | headers | returns |
| --- | --- | --- | --- | --- | --- |
| "" | "k" | "v" | 0 | "" | "\x01\x00\x00\x00k\x01\x00\x00\x00v\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00" |

### `batch_encode(base_offset: int, base_timestamp: int, codec: int, packed_records: bytes) -> bytes`
Encodes `packed_records` into a wire-format Kafka RecordBatch v2 (`magic = 2`) with exact
`batchLength`, Castagnoli CRC32C checksum, and `CODEC_NONE` (`0`), `CODEC_GZIP` (`1`),
`CODEC_SNAPPY` (`2`), `CODEC_LZ4` (`3`), or `CODEC_ZSTD` (`4`) compression. Returns `""` on
empty/invalid input or compression failure.

| base_offset | base_timestamp | codec | packed_records | returns |
| --- | --- | --- | --- | --- |
| 0 | 0 | 0 | "" | "" |
| 0 | 0 | 99 | "\x01\x00\x00\x00k\x01\x00\x00\x00v\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00" | "" |

### `batch_encode_tx(base_offset: int, base_timestamp: int, codec: int, packed_records: bytes, producer_id: int, producer_epoch: int, base_seq: int, is_tx: bool) -> bytes`
Encodes `packed_records` into a RecordBatch v2 frame carrying idempotent/transactional producer
header metadata (`producerId`, `producerEpoch`, `baseSequence`, and attribute bit 4 when `is_tx`
is `true`) with CRC32C computed over bytes `21..end`. Returns `""` on empty/invalid input.
- When `len(packed_records) == 0`, returns `len(result) == 0`

| base_offset | base_timestamp | codec | packed_records | producer_id | producer_epoch | base_seq | is_tx | returns |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | 0 | 0 | "" | 1 | 0 | 0 | true | "" |
| 0 | 0 | 0 | "\x01\x00\x00\x00k\x01\x00\x00\x00v\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00" | 1 | 0 | 0 | false | "\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x3a\xff\xff\xff\xff\x02\x10\xd2\xc0\xfa\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x01\x10\x00\x00\x00\x02k\x02v\x00" |

### `batch_frame_len(raw: bytes, off: int) -> int`
Returns the total byte length (`12 + batchLength`) of the RecordBatch v2 frame starting at `off`
in `raw`, or `0` if truncated or invalid.
- Returns `result >= 0`

| raw | off | returns |
| --- | --- | --- |
| "" | 0 | 0 |
| "\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x31\x00\x00\x00\x00\x02\x00\x00\x00\x00\x00\x30\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00" | 0 | 61 |

### `batch_is_control(raw: bytes, off: int) -> bool`
Returns `true` iff the RecordBatch v2 frame at `off` has the Kafka `isControlBatch` attribute
bit (`0x20`) set (commit/abort transaction marker).

| raw | off | returns |
| --- | --- | --- |
| "" | 0 | false |
| "\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x31\x00\x00\x00\x00\x02\x00\x00\x00\x00\x00\x30\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00" | 0 | true |

### `batch_producer_id(raw: bytes, off: int) -> int`
Returns the `producerId` field (bytes `43..51`) of the RecordBatch v2 frame at `off`, or `-1`
if truncated.

| raw | off | returns |
| --- | --- | --- |
| "" | 0 | -1 |
| "\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x31\x00\x00\x00\x00\x02\x00\x00\x00\x00\x00\x30\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x07\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00" | 0 | 7 |

### `batch_decode(raw: bytes, max_out: int) -> bytes`
Validates a Kafka RecordBatch v2 frame (`magic == 2`, exact `batchLength`, strict CRC32C
verification), decompresses `none`/`gzip`/`zstd` payloads up to `max_out` bytes, and returns
`"\x00" + KRB1_decoded` on success or `"\x01<reason>"` on error.
- Given `0 <= max_out <= 16777216`
- Returns `len(result) >= 1`

| raw | max_out | returns |
| --- | --- | --- |
| "" | 1024 | "\x01truncated RecordBatch v2 header" |

### `batch_base_offset(decoded: bytes) -> int`
Returns the `baseOffset` of a decoded `KRB1` payload (after stripping leading `0x00`), or `-1`
if invalid.

| decoded | returns |
| --- | --- |
| "" | -1 |
| "KRB1\x0a\x00\x00\x00\x00\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00@\x00\x00\x00\x0a\x00\x00\x00\x00\x00\x00\x00\xe8\x03\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00\x02\x00\x00\x00\x0a\x00\x00\x00kv\x01\x00\x00\x00h\x01\x00\x00\x00x" | 10 |

### `batch_codec(decoded: bytes) -> int`
Returns the compression codec (`CODEC_*`) of a decoded `KRB1` payload, or `-1` if invalid.
- Returns `-1 <= result <= 7`

| decoded | returns |
| --- | --- |
| "" | -1 |
| "KRB1\x0a\x00\x00\x00\x00\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00@\x00\x00\x00\x0a\x00\x00\x00\x00\x00\x00\x00\xe8\x03\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00\x02\x00\x00\x00\x0a\x00\x00\x00kv\x01\x00\x00\x00h\x01\x00\x00\x00x" | 1 |

### `batch_record_count(decoded: bytes) -> int`
Returns the number of records in a decoded `KRB1` payload, or `0` if invalid.
- Returns `0 <= result <= 1024`

| decoded | returns |
| --- | --- |
| "" | 0 |
| "KRB1\x0a\x00\x00\x00\x00\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00@\x00\x00\x00\x0a\x00\x00\x00\x00\x00\x00\x00\xe8\x03\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00\x02\x00\x00\x00\x0a\x00\x00\x00kv\x01\x00\x00\x00h\x01\x00\x00\x00x" | 1 |

### `batch_record_offset(decoded: bytes, idx: int) -> int`
Returns the absolute Kafka offset (`baseOffset + offsetDelta`) of record `idx`, or `-1` if out
of bounds.

| decoded | idx | returns |
| --- | --- | --- |
| "" | 0 | -1 |
| "KRB1\x0a\x00\x00\x00\x00\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00@\x00\x00\x00\x0a\x00\x00\x00\x00\x00\x00\x00\xe8\x03\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00\x02\x00\x00\x00\x0a\x00\x00\x00kv\x01\x00\x00\x00h\x01\x00\x00\x00x" | 0 | 10 |

### `batch_record_timestamp(decoded: bytes, idx: int) -> int`
Returns the absolute timestamp (`baseTimestamp + timestampDelta`) of record `idx`, or `0` if
out of bounds.

| decoded | idx | returns |
| --- | --- | --- |
| "" | 0 | 0 |
| "KRB1\x0a\x00\x00\x00\x00\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00@\x00\x00\x00\x0a\x00\x00\x00\x00\x00\x00\x00\xe8\x03\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00\x02\x00\x00\x00\x0a\x00\x00\x00kv\x01\x00\x00\x00h\x01\x00\x00\x00x" | 0 | 1000 |

### `batch_record_key(decoded: bytes, idx: int) -> bytes`
Returns the key bytes of record `idx` (empty if null or out of bounds).

| decoded | idx | returns |
| --- | --- | --- |
| "" | 0 | "" |
| "KRB1\x0a\x00\x00\x00\x00\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00@\x00\x00\x00\x0a\x00\x00\x00\x00\x00\x00\x00\xe8\x03\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00\x02\x00\x00\x00\x0a\x00\x00\x00kv\x01\x00\x00\x00h\x01\x00\x00\x00x" | 0 | "k" |

### `batch_record_value(decoded: bytes, idx: int) -> bytes`
Returns the value bytes of record `idx` (empty if null or out of bounds).

| decoded | idx | returns |
| --- | --- | --- |
| "" | 0 | "" |
| "KRB1\x0a\x00\x00\x00\x00\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00@\x00\x00\x00\x0a\x00\x00\x00\x00\x00\x00\x00\xe8\x03\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00\x02\x00\x00\x00\x0a\x00\x00\x00kv\x01\x00\x00\x00h\x01\x00\x00\x00x" | 0 | "v" |

### `batch_record_header_count(decoded: bytes, idx: int) -> int`
Returns the number of headers on record `idx`, or `0` if out of bounds.
- Returns `0 <= result <= 64`

| decoded | idx | returns |
| --- | --- | --- |
| "" | 0 | 0 |
| "KRB1\x0a\x00\x00\x00\x00\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00@\x00\x00\x00\x0a\x00\x00\x00\x00\x00\x00\x00\xe8\x03\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00\x02\x00\x00\x00\x0a\x00\x00\x00kv\x01\x00\x00\x00h\x01\x00\x00\x00x" | 0 | 1 |

### `batch_record_header_key(decoded: bytes, idx: int, hidx: int) -> bytes`
Returns the key of header `hidx` on record `idx`, or `""` if out of bounds.

| decoded | idx | hidx | returns |
| --- | --- | --- | --- |
| "" | 0 | 0 | "" |
| "KRB1\x0a\x00\x00\x00\x00\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00@\x00\x00\x00\x0a\x00\x00\x00\x00\x00\x00\x00\xe8\x03\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00\x02\x00\x00\x00\x0a\x00\x00\x00kv\x01\x00\x00\x00h\x01\x00\x00\x00x" | 0 | 0 | "h" |

### `batch_record_header_val(decoded: bytes, idx: int, hidx: int) -> bytes`
Returns the value of header `hidx` on record `idx`, or `""` if out of bounds.

| decoded | idx | hidx | returns |
| --- | --- | --- | --- |
| "" | 0 | 0 | "" |
| "KRB1\x0a\x00\x00\x00\x00\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00@\x00\x00\x00\x0a\x00\x00\x00\x00\x00\x00\x00\xe8\x03\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00\x02\x00\x00\x00\x0a\x00\x00\x00kv\x01\x00\x00\x00h\x01\x00\x00\x00x" | 0 | 0 | "x" |

### `batch_roundtrip_check(codec: int, key: bytes, val: bytes) -> bytes`
Builds a single-record RecordBatch v2 with `codec`, verifies its CRC32C and decodes it back,
returning `key + ":" + val` on success or `""` on failure.

| codec | key | val | returns |
| --- | --- | --- | --- |
| 0 | "order-1" | "paid" | "order-1:paid" |
| 1 | "order-2" | "shipped-shipped-shipped" | "order-2:shipped-shipped-shipped" |
| 2 | "order-sn" | "snappy-snappy-snappy-snappy" | "order-sn:snappy-snappy-snappy-snappy" |
| 3 | "order-lz" | "lz4-lz4-lz4-lz4-lz4-lz4" | "order-lz:lz4-lz4-lz4-lz4-lz4-lz4" |
| 4 | "order-3" | "delivered-delivered-delivered" | "order-3:delivered-delivered-delivered" |
| 99 | "bad" | "x" | "" |
