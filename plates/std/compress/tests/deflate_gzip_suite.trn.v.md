# std/compress/tests/deflate_gzip_suite

Native Terrane unit tests for `std/compress/deflate` covering raw DEFLATE and RFC 1950 zlib
roundtrips, LZ77 + fixed Huffman compression ratios, overlapping RLE matches, strict `max_out`
decompression-bomb rejection, and Adler-32/FDICT error handling (GZIP tests live in `gzip_suite`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/compress` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 512 KB
- Fuel: <= 1,500,000
- Overflow: checked

## Tests

### `test_deflate_zlib_roundtrip_and_bomb_caps() -> bool`

Verifies empty, short, repetitive, overlapping-RLE, and binary roundtrips through
`deflate_compress`/`deflate_decompress` and `zlib_compress`/`zlib_decompress`, strict `ERR_LIMIT`
bomb rejection, `ERR_CHECKSUM` Adler-32 tampering detection, and invalid/FDICT header rejection.
