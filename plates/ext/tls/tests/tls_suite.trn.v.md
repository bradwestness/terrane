# ext/tls/tests/tls_suite

Native Terrane unit tests for `ext/tls/{keyschedule,verify}` covering RFC 8448 Section 3 TLS 1.3
key schedule bit-for-bit verification, `TLS_AES_128_GCM_SHA256` & `TLS_CHACHA20_POLY1305_SHA256`
record AEAD roundtrips and tamper rejection, and multi-cert X.509 v3 CA -> Leaf chain, hostname,
wildcard SAN, IPv4/IPv6 SAN, and validity-window enforcement.

## Permissions
- Only: `alloc`

## Dependencies
- `std/alloc` (allow: `alloc`)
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

### `test_sha384_key_schedule_p384_chain_and_error_reasons() -> bool`

Verifies RFC 8446 SHA-384 key schedule (`TLS_AES_256_GCM_SHA384` `0x1302`), AES-256-GCM record
roundtrip & tamper rejection, OpenSSL-generated ECDSA P-384 (`secp384r1` / `ecdsa-with-SHA384`)
CA -> Leaf certificate chain verification, and explicit `ChainVerifyResult.err_msg` failure
reasons for expired cert, hostname mismatch, and untrusted CA.

### `test_certificate_verify_signature_and_forged_rejection() -> bool`

Verifies `ext/tls/verify::verify_tls_cert_verify_sig` accepts a valid RFC 8446 Ed25519 server
`CertificateVerify` transcript signature and rejects forged/tampered signatures, wrong transcript
hashes, wrong client/server role context, and unsupported schemes (ensuring a constant-`true`
or constant-`false` stub cannot pass).

### `test_rsa_pss_server_certificate_verify() -> bool`

Verifies RSA PKCS#8 private key parsing (`std/crypto/rsa_sign::parse_rsa_private_key_pem`) and
RFC 8446 `rsa_pss_rsae_sha256` (`0x0804`) server `CertificateVerify` signing roundtrips cleanly
against `ext/tls/verify::verify_tls_cert_verify_sig`, while rejecting tampered signatures and
wrong client/server role contexts.

### `test_wave1a_tls_verify_hardening() -> bool`

Verifies Wave 1A TLS verification hardening: oversized RSA public exponents (> 32 bits) are
rejected by `verify_tls_cert_verify_sig` and `verify_cert_signature`, and non-CA certificates in
the trust store cannot sign child certificates.
