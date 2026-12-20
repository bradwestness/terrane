# ext/brotli/tests/brotli_suite

Native Terrane unit tests for `ext/brotli/{dict,codec}` covering empty, uncompressed, RLE,
and LZ77+canonical-prefix-code compressed roundtrips, real `brotli -q 11` static-dictionary +
transform + context-map decoding, and strict `ERR_LIMIT` decompression-bomb rejection.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/compress` (allow: `pure`)
- `ext/brotli` (allow: `alloc`)

## Limits
- Wasm size: <= 200 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Tests

### `test_brotli_roundtrip_dict_q11_and_bomb_cap() -> bool`

Verifies empty, short, RLE, and repetitive roundtrips through `brotli_compress`/`brotli_decompress`,
decodes a real `brotli -q 11` stream exercising RFC 7932 Appendix A static dictionary words and
Appendix B transforms, and verifies early `ERR_LIMIT` bomb rejection.
