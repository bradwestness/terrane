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

## Guidance
- Reuse a worker-scoped `DeflateScratch` via `gzip_compress_slice_into` / `gzip_compress_slice_with` on hot paths; inside `ext/http/app`, `res_send_jb_auto_gzip` already manages this automatically.

## Behavior

### `gzip_compress(src: bytes) -> GzipResult`

Compresses `src` into a valid RFC 1952 GZIP member (10-byte header, raw DEFLATE payload,
little-endian IEEE CRC-32 and `ISIZE` trailer).

### `gzip_compress_slice_into(src: bytes, start: int, length: int, sc: std/compress/deflate::DeflateScratch) -> int`

Zero-allocation RFC 1952 GZIP compressor writing header, raw DEFLATE payload, and CRC-32 + `ISIZE`
trailer directly into `sc.out[0..result)`. Returns total compressed byte length (`>= 18`) on
success or `-1` on error (zero heap allocations whenever `sc.out` has sufficient capacity).

- Given `0 <= start and 0 <= length and start <= len(src) and length <= len(src) - start`
- Returns `result == -1 or (18 <= result and result <= len(sc.out))`

### `gzip_compress_slice_with(src: bytes, start: int, length: int, sc: std/compress/deflate::DeflateScratch) -> GzipResult`

Zero-allocation RFC 1952 GZIP compressor over `src[start..start + length)` using a reusable
`std/compress/deflate::DeflateScratch`. Writes the 10-byte GZIP header, raw DEFLATE payload, and
8-byte CRC-32 + `ISIZE` trailer directly into `sc.out` and returns a zero-copy view (valid until
the next call reusing `sc`).

- Given `0 <= start and 0 <= length and start <= len(src) and length <= len(src) - start`
- Returns `result.ok or result.err != 0`

### `gzip_decompress(src: bytes, max_out: int) -> GzipResult`

Parses and validates an RFC 1952 GZIP member (rejecting bad magic, non-DEFLATE methods,
non-zero reserved flags, invalid `FHCRC`, truncated optional fields, or `CRC32`/`ISIZE`
mismatches), decompresses up to `max_out` bytes, and returns a `GzipResult`.

- Given `0 <= max_out <= 67108864`
- Returns `(not result.ok) or len(result.data) <= max_out`
