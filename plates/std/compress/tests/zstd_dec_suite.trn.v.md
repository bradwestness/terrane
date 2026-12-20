# std/compress/tests/zstd_dec_suite

Native Terrane unit tests for `std/compress/zstd` covering real `zstd -19 --check` streams
with prepended skippable frames, `zstd -3 --check` 4-stream Huffman literals + custom FSE
sequences, early `Frame_Content_Size` bomb rejection (`ERR_LIMIT`), XXH64 checksum tamper
detection (`ERR_CHECKSUM`), and invalid magic/header rejection.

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

### `test_zstd_decompress_reference_streams() -> bool`

Decompresses real `zstd -19 --check` (with skippable frame) and `zstd -3 --check` (4-stream
Huffman) reference streams, verifies exact length & IEEE CRC-32, and validates early `ERR_LIMIT`
bomb rejection and `ERR_CHECKSUM` tampering detection.
