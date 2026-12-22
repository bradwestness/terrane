# ext/tls/tests/tls_suite

Native Terrane unit tests for `ext/tls/{keyschedule,verify}` covering RFC 8448 Section 3 TLS 1.3
key schedule bit-for-bit verification, `TLS_AES_128_GCM_SHA256` & `TLS_CHACHA20_POLY1305_SHA256`
record AEAD roundtrips and tamper rejection, and multi-cert X.509 v3 CA -> Leaf chain, hostname,
wildcard SAN, IPv4/IPv6 SAN, and validity-window enforcement.

## Permissions
- Only: `alloc`

## Dependencies
- `std/crypto` (allow: `alloc`)
- `ext/tls` (allow: `alloc`)

## Limits
- Wasm size: <= 160 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Tests

### `test_rfc8448_key_schedule_and_records() -> bool`

Verifies RFC 8448 Section 3 TLS 1.3 Early, Handshake, Client/Server HS traffic secrets,
AES-128-GCM traffic key & IV, and Master Secret bit-for-bit, plus AES-128-GCM and
ChaCha20-Poly1305 record encrypt/decrypt roundtrips and AAD/tag tamper rejection.

### `test_x509_chain_and_san_verification() -> bool`

Verifies an OpenSSL-generated Ed25519 Root CA -> ECDSA P-256 Leaf certificate chain against
exact DNS SAN, wildcard SAN, IPv4/IPv6 SAN, validity window bounds, wrong hostname rejection,
and untrusted CA rejection.
