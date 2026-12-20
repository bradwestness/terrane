# std/compress/tests/zstd_enc_suite

Native Terrane unit tests for `std/compress/zstd_enc` covering empty, RLE, LZ77 + Predefined FSE
compressed, and incompressible frames, verifying RFC 8878 frame magic, Single_Segment + FCS
headers, compression ratio, and XXH64 `Content_Checksum` trailers.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/compress` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 512 KB
- Fuel: <= 750,000
- Overflow: checked

## Tests

### `test_zstd_compress_frame_structure_and_ratios() -> bool`

Compresses empty, RLE, repetitive text, and binary buffers with `std/compress/zstd_enc::zstd_compress`,
checking RFC 8878 magic (`0xFD2FB528`), RLE/FSE compression ratios, and exact XXH64 trailers.
