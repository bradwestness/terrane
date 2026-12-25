# std/compress/zstd_enc

Pure-Terrane, Z3-verified RFC 8878 Zstandard compressor (`Content-Encoding: zstd`) emitting
valid Zstandard frames with `Single_Segment`, exact `Frame_Content_Size`, RLE / LZ77 +
Predefined-FSE / Raw block selection, and 4-byte XXH64 `Content_Checksum` trailers.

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
- Pure-Terrane RFC 8878 Zstd compressor; used automatically by `ext/http/middleware`, `ext/kafka`, `ext/mongo`, `ext/clickhouse`, and `ext/grpc`.

## Behavior

### `zstd_compress(src: bytes) -> ZstdEncResult`

Compresses `src` into a valid RFC 8878 Zstandard frame with `Single_Segment`, exact
`Frame_Content_Size`, RLE/LZ77+Predefined-FSE/Raw block selection, and a 4-byte XXH64
`Content_Checksum` trailer.
