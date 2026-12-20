# ext/brotli/codec

Opt-in pure-Terrane, Z3-verified RFC 7932 Brotli compressor and decompressor (`Content-Encoding: br`)
supporting all standard window sizes (`WBITS 10..24`), empty/uncompressed/metadata/compressed
meta-blocks, simple & complex canonical prefix codes, block type/count switching, all 4 literal
context modes (`LSB6`/`MSB6`/`UTF8`/`Signed`), context maps with RLE + inverse MTF, distance
ring buffer, the full 122,784-byte Appendix A static dictionary + 121 Appendix B transforms,
and strict Z3-proved decompression-bomb ceilings.

## Constants
- `ERR_OK = 0`
- `ERR_INVALID = 1`
- `ERR_TRUNCATED = 2`
- `ERR_LIMIT = 3`
- `ERR_UNSUPPORTED = 5`
- `MAX_DECOMPRESS_BYTES = 67108864`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)

## Limits
- Wasm size: <= 200 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 1,200
- Overflow: checked

## Behavior

### `brotli_compress(src: bytes) -> BrotliResult`

Compresses `src` into a valid RFC 7932 Brotli stream using LZ77 + canonical prefix codes in a
compressed meta-block, automatically falling back to an RFC 7932 uncompressed meta-block when
`src` is incompressible (or an empty meta-block for `""`).

### `brotli_decompress(src: bytes, max_out: int) -> BrotliResult`

Decompresses an RFC 7932 Brotli stream up to `max_out` bytes, failing closed with `err == 3`
(`ERR_LIMIT`) if output would exceed `max_out`.

- Given `0 <= max_out <= 67108864`
- Returns `(not result.ok) or len(result.data) <= max_out`
