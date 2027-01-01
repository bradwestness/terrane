# std/http/tests/hpack_suite

Native Terrane unit tests for `std/http/hpack` covering RFC 7541 Appendix C static, dynamic,
canonical Huffman, eviction, dynamic table size updates, and strict padding rejection.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/http` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 512 KB
- Fuel: <= 1,000,000
- Overflow: checked

## Tests

### `test_hpack_huffman() -> bool`

Verifies RFC 7541 Appendix C.4.1 Huffman encoding/decoding, strict non-1 padding rejection, and
`huffman_decode_slice_into` 8-bit fast-path + 10..30-bit canonical fallback parity.

### `test_hpack_rfc7541_c4() -> bool`

Verifies RFC 7541 Appendix C.4.1/C.4.2 multi-request Huffman + dynamic table decoding and size-0 eviction.

### `test_hpack_encode_decode_roundtrip() -> bool`

Verifies static+dynamic HPACK encode/decode roundtrips and dynamic table compression gain.

### `test_wave1c_hpack_hardening() -> bool`

Verifies Wave 1C HPACK security hardening: rejects embedded LF/CR/NUL in decoded values, uppercase header names, unknown pseudo-headers, and overflowing 35-bit HPACK integer prefixes.
