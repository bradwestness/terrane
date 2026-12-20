# std/compress/tests/deflate_gzip_suite

Native Terrane unit tests for `std/compress/{crc32,deflate,gzip}` covering raw DEFLATE, RFC 1950
zlib, and RFC 1952 GZIP roundtrips, LZ77 + fixed Huffman compression ratios, overlapping RLE
matches, Python-generated dynamic Huffman (`BTYPE=2`) decoding with `FEXTRA`/`FNAME`/`FCOMMENT`/
`FHCRC` headers, strict `max_out` decompression-bomb rejection, and checksum/header error handling.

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

### `test_gzip_roundtrip_headers_and_checksums() -> bool`

Verifies GZIP roundtrips, dynamic-Huffman (`BTYPE=2`) decoding with `FEXTRA` + `FNAME` +
`FCOMMENT` + `FHCRC` header fields, strict `ERR_LIMIT` bomb rejection, `CRC32`/`ISIZE`/`FHCRC`
corruption rejection, and reserved-flag rejection.
