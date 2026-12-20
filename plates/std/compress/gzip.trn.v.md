# std/compress/gzip

Pure-Terrane, Z3-verified RFC 1952 GZIP compressor and decompressor (`Content-Encoding: gzip`)
supporting optional `FEXTRA`, `FNAME`, `FCOMMENT`, and `FHCRC` header fields, IEEE CRC-32 +
`ISIZE` trailer verification, and strict decompression-bomb ceilings.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 512 KB
- Fuel: <= 750,000
- Overflow: checked

## Behavior

### `gzip_compress(src: bytes) -> GzipResult`

Compresses `src` into a valid RFC 1952 GZIP member (10-byte header, raw DEFLATE payload,
little-endian IEEE CRC-32 and `ISIZE` trailer).

### `gzip_decompress(src: bytes, max_out: int) -> GzipResult`

Parses and validates an RFC 1952 GZIP member (rejecting bad magic, non-DEFLATE methods,
non-zero reserved flags, invalid `FHCRC`, truncated optional fields, or `CRC32`/`ISIZE`
mismatches), decompresses up to `max_out` bytes, and returns a `GzipResult`.

- Given `0 <= max_out <= 67108864`
- Returns `(not result.ok) or len(result.data) <= max_out`
