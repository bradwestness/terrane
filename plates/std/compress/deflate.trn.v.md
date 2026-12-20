# std/compress/deflate

Pure-Terrane, Z3-verified RFC 1951 DEFLATE (stored, fixed Huffman, and dynamic Huffman decoding;
LZ77 + fixed Huffman compression with automatic stored-block fallback) and RFC 1950 zlib
framing (`Content-Encoding: deflate`) with strict decompression-bomb ceilings.

## Constants
- `ERR_OK = 0`
- `ERR_INVALID = 1`
- `ERR_TRUNCATED = 2`
- `ERR_LIMIT = 3`
- `ERR_CHECKSUM = 4`
- `ERR_UNSUPPORTED = 5`
- `MAX_DECOMPRESS_BYTES = 67108864`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 512 KB
- Fuel: <= 750,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 1,200
- Overflow: checked

## Behavior

### `deflate_decompress_prefix(src: bytes, start: int, length: int, max_out: int) -> InflateResult`

Decompresses an RFC 1951 raw DEFLATE stream starting at `src[start..start+length]` and reports
`consumed` bytes read alongside the decompressed payload. Fails closed with `err == 3`
(`ERR_LIMIT`) if output would exceed `max_out`.

- Given `0 <= max_out <= 67108864`
- Returns `(not result.ok) or len(result.data) <= max_out`

### `deflate_decompress(src: bytes, max_out: int) -> CompressResult`

Decompresses an RFC 1951 raw DEFLATE buffer with strict output ceiling `max_out`.

- Given `0 <= max_out <= 67108864`
- Returns `(not result.ok) or len(result.data) <= max_out`

### `deflate_compress(src: bytes) -> CompressResult`

Compresses `src` into a valid RFC 1951 raw DEFLATE stream using LZ77 + fixed Huffman coding,
automatically falling back to stored blocks when `src` is incompressible.

### `zlib_compress(src: bytes) -> CompressResult`

Compresses `src` into a valid RFC 1950 zlib stream (`CMF=0x78, FLG=0x9C`, raw DEFLATE payload,
and big-endian Adler-32 trailer).

### `zlib_decompress(src: bytes, max_out: int) -> CompressResult`

Validates the RFC 1950 zlib header (rejecting `FDICT` preset dictionaries with `err == 5`),
decompresses the embedded DEFLATE stream up to `max_out` bytes, and verifies the trailing
big-endian Adler-32 checksum (`err == 4` on mismatch).

- Given `0 <= max_out <= 67108864`
- Returns `(not result.ok) or len(result.data) <= max_out`
