# ext/quic/tests/quic_suite

Native Terrane unit tests for `ext/quic/{codec,h3}` covering RFC 9000 variable-length integers,
packet number reconstruction, RFC 9001 Appendix A.1 Initial key derivation vectors, Long/Short
packet protection & unprotection across AES-128-GCM, AES-256-GCM, and ChaCha20-Poly1305, and
RFC 9204 QPACK / RFC 9114 HTTP/3 request decoding & response framing.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/crypto` (allow: `alloc`)
- `ext/quic` (allow: `alloc`)

## Limits
- Wasm size: <= 160 KB
- Memory: <= 4 MB
- Fuel: <= 5,000,000
- Overflow: checked

## Tests

### `test_rfc9001_initial_secrets_and_packet_protection() -> bool`

Verifies RFC 9001 Appendix A.1 Client/Server Initial key, IV, and header-protection key bit-for-bit,
plus Long Header (Initial/Handshake) and 1-RTT Short Header seal/unprotect roundtrips and tamper
rejection across AES-128-GCM (`0x1301`), AES-256-GCM (`0x1302`), and ChaCha20-Poly1305 (`0x1303`).

### `test_varint_pn_and_h3_qpack_roundtrip() -> bool`

Verifies RFC 9000 1/2/4/8-byte variable-length integer encode/decode, RFC 9000 Appendix A.3
packet number reconstruction, and RFC 9204 QPACK + RFC 9114 HTTP/3 request decoding (static
indexed, static name ref, Huffman strings, literal names, DATA frames) and response stream framing.

### `test_wave1b_h3_qpack_hardening() -> bool`

Verifies Wave 1B RFC 9114/9204 HTTP/3 & QPACK security hardening: rejects missing `:scheme`,
duplicate pseudo-headers, pseudo-headers after regular headers, `:status` in requests, CRLF/NUL
header values, forbidden `transfer-encoding`/`connection` headers, `DATA` before `HEADERS`,
control-stream `SETTINGS` frames on request streams, and `Content-Length` mismatches.
