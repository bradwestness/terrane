# std/compress/tests/gzip_suite

Native Terrane unit tests for `std/compress/gzip` covering RFC 1952 GZIP roundtrips, Python-generated
dynamic Huffman (`BTYPE=2`) decoding with `FEXTRA`/`FNAME`/`FCOMMENT`/`FHCRC` headers, reusable
`DeflateScratch` slice compression, multi-member GZIP concatenation, strict `max_out`
decompression-bomb rejection, and CRC32/ISIZE/FHCRC/flag error handling.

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

### `test_gzip_roundtrip_headers_and_checksums() -> bool`

Verifies GZIP roundtrips, dynamic-Huffman (`BTYPE=2`) decoding with `FEXTRA` + `FNAME` +
`FCOMMENT` + `FHCRC` header fields, reusable scratch compression, multi-member concatenation,
strict `ERR_LIMIT` bomb rejection, `CRC32`/`ISIZE`/`FHCRC` corruption rejection, and reserved-flag
rejection.
