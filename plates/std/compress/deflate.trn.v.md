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

## Guidance
- On hot paths (such as HTTP workers), allocate `deflate_scratch_new()` ONCE outside `(arena_scope ...)` and call `deflate_compress_slice_into` / `deflate_compress_slice_with` for zero per-request heap allocations.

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

### `deflate_scratch_new() -> DeflateScratch`

Allocates a reusable `DeflateScratch` (hash table, chain table, and 64 KiB output buffer) so
servers and streaming loops can compress repeated payloads via `deflate_compress_slice_into` /
`deflate_compress_slice_with` / `std/compress/gzip::gzip_compress_slice_with` with zero per-call
table allocations.

- Returns `len(result.head) == 4096 and len(result.prev) == 32768 and len(result.out) == 65536`

### `deflate_compress_slice_into(src: bytes, start: int, length: int, sc: DeflateScratch, dst_off: int) -> int`

Compresses `src[start..start + length)` into `sc.out[dst_off..]` using reusable scratch tables `sc`
(growing `sc.out` only when needed), returning the end byte offset (`>= dst_off`) on success or
`-1` on error.

- Given `0 <= start and 0 <= length and start <= len(src) and length <= len(src) - start and 0 <= dst_off and dst_off <= len(sc.out)`
- Returns `result == -1 or (dst_off <= result and result <= len(sc.out))`

### `deflate_compress_slice_with(src: bytes, start: int, length: int, sc: DeflateScratch) -> CompressResult`

Compresses `src[start..start + length)` using reusable scratch `sc` and returns a zero-copy
`CompressResult` view into `sc.out` (valid until the next call reusing `sc`).

- Given `0 <= start and 0 <= length and start <= len(src) and length <= len(src) - start`
- Returns `result.ok or result.err != 0`

### `zlib_compress(src: bytes) -> CompressResult`

Compresses `src` into a valid RFC 1950 zlib stream (`CMF=0x78, FLG=0x9C`, raw DEFLATE payload,
and big-endian Adler-32 trailer).

### `zlib_decompress(src: bytes, max_out: int) -> CompressResult`

Validates the RFC 1950 zlib header (rejecting `FDICT` preset dictionaries with `err == 5`),
decompresses the embedded DEFLATE stream up to `max_out` bytes, and verifies the trailing
big-endian Adler-32 checksum (`err == 4` on mismatch).

- Given `0 <= max_out <= 67108864`
- Returns `(not result.ok) or len(result.data) <= max_out`
