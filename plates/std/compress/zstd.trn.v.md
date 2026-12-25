# std/compress/zstd

Pure-Terrane, Z3-verified RFC 8878 Zstandard decompressor (`Content-Encoding: zstd`) supporting
Raw, RLE, and Compressed blocks, Huffman 1-stream & 4-stream literals, Predefined/RLE/Custom FSE/
Repeat sequence tables, repeat-offset history, skippable frames, XXH64 content checksums, and
strict Z3-proved decompression-bomb ceilings.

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
- Pure-Terrane RFC 8878 Zstd decompressor; always pass an explicit `max_out` bound to prevent decompression bombs on untrusted network input.

## Behavior

### `zstd_decompress(src: bytes, max_out: int) -> ZstdResult`

Decompresses one or more concatenated RFC 8878 Zstandard frames (skipping any skippable frames),
verifying `Frame_Content_Size <= max_out` before allocating, enforcing `max_out` on every output
write, and verifying any optional 4-byte XXH64 `Content_Checksum` trailer.

- Given `0 <= max_out <= 67108864`
- Returns `(not result.ok) or len(result.data) <= max_out`
