# ext/clickhouse/format

Pure, Z3-verified ClickHouse wire-format codecs (`Only: alloc`): RFC 3986 URL percent-encoding
and typed `param_pN` query target builder from `ext/sql/driver` TLV, `RowBinary` little-endian
integer/bool/LEB128-string encoder and cursor readers, `JSONEachRow` NDJSON line iteration,
HTTP/1.1 chunked transfer decoding, and Zstd response decompression with strict size ceilings.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/compress` (allow: `alloc`)
- `ext/sql` (allow: `alloc`)

## Limits
- Wasm size: <= 96 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Behavior

### `ch_url_encode(s: bytes) -> bytes`
RFC 3986 percent-encodes `s` (leaving `A-Z`, `a-z`, `0-9`, `-`, `_`, `.`, `~` unescaped).
- Returns `len(result) >= len(s)`

| s | returns |
| --- | --- |
| "hello" | "hello" |
| "a b&c=1" | "a%20b%26c%3D1" |
| "" | "" |

### `ch_build_query_target(database: bytes, params_tlv: bytes, enable_zstd: bool) -> bytes`
Builds ClickHouse HTTP request target `/?database=<db>[&enable_http_compression=1][&param_p1=...]`
encoding typed parameters from `ext/sql/driver` `params_tlv`.
- Returns `len(result) >= 1`

| database | params_tlv | enable_zstd | returns |
| --- | --- | --- | --- |
| "default" | "" | false | "/?database=default" |
| "analytics" | "\x00\x00\x00\x00" | true | "/?database=analytics&enable_http_compression=1" |

### `rb_push_i64(dst: bytes, v: int) -> bytes`
Appends an 8-byte little-endian signed 64-bit integer to `RowBinary` buffer `dst`.
- Returns `len(result) >= len(dst)`

| dst | v | returns |
| --- | --- | --- |
| "" | 42 | "\x2a\x00\x00\x00\x00\x00\x00\x00" |

### `rb_push_u32(dst: bytes, v: int) -> bytes`
Appends a 4-byte little-endian unsigned 32-bit integer to `RowBinary` buffer `dst`.
- Returns `len(result) >= len(dst)`

| dst | v | returns |
| --- | --- | --- |
| "" | 258 | "\x02\x01\x00\x00" |

### `rb_push_bool(dst: bytes, v: bool) -> bytes`
Appends a 1-byte ClickHouse `Bool` (`0x01` or `0x00`) to `RowBinary` buffer `dst`.
- Returns `len(result) >= len(dst)`

| dst | v | returns |
| --- | --- | --- |
| "" | true | "\x01" |
| "" | false | "\x00" |

### `rb_push_str(dst: bytes, s: bytes) -> bytes`
Appends an unsigned-LEB128 length-prefixed UTF-8 `String` to `RowBinary` buffer `dst`.
- Returns `len(result) >= len(dst)`

| dst | s | returns |
| --- | --- | --- |
| "" | "hi" | "\x02hi" |
| "" | "" | "\x00" |

### `rb_read_i64(data: bytes, off: int, out_next: buf) -> int`
Reads an 8-byte little-endian `Int64` from `data` at `off`, writing `off + 8` (or `-1` on bounds
error) to `out_next[0]`.
- Given `len(out_next) >= 1`
- Unchecked: `mutates out_next cursor buffer alongside returned i64; covered by clickhouse_suite`

### `rb_read_u32(data: bytes, off: int, out_next: buf) -> int`
Reads a 4-byte little-endian `UInt32` from `data` at `off`, writing `off + 4` (or `-1` on error)
to `out_next[0]`.
- Given `len(out_next) >= 1`
- Returns `result >= 0`
- Unchecked: `mutates out_next cursor buffer alongside returned u32; covered by clickhouse_suite`

### `rb_read_bool(data: bytes, off: int, out_next: buf) -> bool`
Reads a 1-byte `Bool` from `data` at `off`, writing `off + 1` (or `-1` on error) to `out_next[0]`.
- Given `len(out_next) >= 1`
- Unchecked: `mutates out_next cursor buffer alongside returned bool; covered by clickhouse_suite`

### `rb_read_str(data: bytes, off: int, out_next: buf) -> bytes`
Reads a LEB128 length-prefixed `String` from `data` at `off`, writing the next byte offset (or
`-1` on truncation/overflow) to `out_next[0]`.
- Given `len(out_next) >= 1`
- Unchecked: `mutates out_next cursor buffer alongside returned string; covered by clickhouse_suite`

### `jer_line_count(body: bytes) -> int`
Counts non-empty NDJSON rows in a `JSONEachRow` response body.
- Returns `result >= 0`

| body | returns |
| --- | --- |
| "" | 0 |
| "{\"a\":1}\n{\"a\":2}\n" | 2 |
| "{\"a\":1}\r\n\n{\"a\":2}" | 2 |

### `jer_line_at(body: bytes, idx: int) -> bytes`
Returns the 0-based `idx`-th non-empty NDJSON row from `body` (without trailing CR/LF), or `""`
if out of bounds.

| body | idx | returns |
| --- | --- | --- |
| "{\"a\":1}\n{\"a\":2}\n" | 0 | "{\"a\":1}" |
| "{\"a\":1}\n{\"a\":2}\n" | 1 | "{\"a\":2}" |
| "{\"a\":1}\n" | 2 | "" |

### `ch_decode_chunked(raw: bytes, max_out: int) -> bytes`
Decodes an HTTP/1.1 `Transfer-Encoding: chunked` body bounded by `max_out`, returning
`"\x00" + decoded` on success or `"\x01<reason>"` on malformed framing or size overflow.
- Returns `len(result) >= 1`

| raw | max_out | returns |
| --- | --- | --- |
| "5\r\nhello\r\n0\r\n\r\n" | 64 | "\x00hello" |
| "0\r\n\r\n" | 64 | "\x00" |
| "zz\r\n" | 64 | "\x01invalid chunk size" |

### `ch_decompress_zstd(raw: bytes, max_out: int) -> bytes`
Decompresses a ClickHouse `Content-Encoding: zstd` response frame via `std/compress/zstd`
bounded by `max_out`, returning `"\x00" + plain` or `"\x01<reason>"`.
- Returns `len(result) >= 1`

| raw | max_out | returns |
| --- | --- | --- |
| "" | 64 | "\x01zstd decompress failed" |
