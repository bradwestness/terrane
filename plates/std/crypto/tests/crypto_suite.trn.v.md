# std/crypto/tests/crypto_suite

Native RFC/NIST/OpenSSL conformance test suite for all `std/crypto` modules:
- `encoding`: constant-time comparison, zeroize, hex, RFC 4648 Base64 & Base64URL
- `rand`: OS CSPRNG bytes, RFC 9562 UUIDv4 format, Crockford Base32 ULID, URL tokens
- `mac`: RFC 4231 HMAC-SHA256 & RFC 5869 HKDF-SHA256
- `chacha20`: RFC 8439 ChaCha20 block, Poly1305 MAC, AEAD seal/open & tamper rejection
- `aes_gcm`: FIPS 197 AES-256 block & NIST SP 800-38D AES-256-GCM seal/open & tamper rejection
- `kdf`: RFC 7693 BLAKE2b, RFC 6070 PBKDF2-HMAC-SHA256, RFC 9106 Argon2id (1-lane & 2-lane),
  and PHC `password_hash_*` / `password_verify`
- `sha512` & `ed25519`: FIPS 180-4 SHA-512 & RFC 8032 Ed25519 Test Vectors 1 & 2 + tamper rejection
- `p256`: FIPS 186-4 ECDSA P-256 OpenSSL-signed verification + invalid-curve/tamper rejection
- `rsa`: RFC 8017 RSASSA-PKCS1-v1_5 SHA-256 RSA-2048 OpenSSL-signed verification + tamper rejection

## Permissions
- Only: `alloc`

## Dependencies
- `std/alloc` (allow: `alloc`)
- `std/crypto` (allow: `alloc`)

## Limits
- Wasm size: <= 192 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: bv

## Tests

### `test_encoding_and_zeroize() -> bool`

Verifies constant-time equality, zeroize, hex, RFC 4648 Base64, and unpadded Base64URL roundtrips.

### `test_hmac_and_hkdf_rfc() -> bool`

Verifies RFC 4231 HMAC-SHA256 and RFC 5869 HKDF-SHA256 Test Case 1 bit-for-bit.

### `test_chacha20_poly1305_rfc8439() -> bool`

Verifies RFC 8439 Section 2.8.2 ChaCha20-Poly1305 AEAD ciphertext, tag, roundtrip decryption,
and AAD/ciphertext/tag tamper rejection.

### `test_aes256_gcm_nist() -> bool`

Verifies FIPS 197 AES-256 block encryption, NIST SP 800-38D AES-256-GCM Test Case 16 ciphertext
and tag, roundtrip decryption, and tamper rejection.

### `test_kdf_pbkdf2_and_argon2id() -> bool`

Verifies RFC 7693 BLAKE2b, RFC 6070 PBKDF2-HMAC-SHA256, OpenSSL-verified RFC 9106 Argon2id
(1-lane and 2-lane), and PHC password hash/verify roundtrips.

### `test_ed25519_rfc8032() -> bool`

Verifies RFC 8032 Section 7.1 Ed25519 Test Vectors 1 (empty message) and 2 (1-byte message) for
`ed25519_pubkey`, `ed25519_sign`, and `ed25519_verify`, plus signature/message tamper rejection.

### `test_p256_and_rsa2048_verify() -> bool`

Verifies OpenSSL-generated FIPS 186-4 ECDSA P-256 and RFC 8017 RSA-2048 RSASSA-PKCS1-v1_5 SHA-256
signatures, rejecting tampered messages, tampered signatures, and off-curve P-256 points.

### `test_x25519_aes128_rsapss_and_x509() -> bool`

Verifies RFC 7748 X25519 key agreement & low-order point rejection, NIST SP 800-38D AES-128-GCM
Test Case 4, OpenSSL RSA-2048 RSASSA-PSS SHA-256 verification, and OpenSSL Ed25519 X.509 v3
DER/PEM/PKCS#8 parsing, self-signature verification, and RFC 6125 wildcard/IP SAN matching.

### `test_sigv4_official_vectors() -> bool`

Verifies official AWS Signature Version 4 test vectors: IAM `GET /` `Authorization` header,
S3 `GET /test.txt` signature, S3 query-authenticated presigned URL (`UNSIGNED-PAYLOAD`), and
DynamoDB `sigv4_sign_headers` with STS session token & `X-Amz-Target`.

### `test_chacha_tls_and_rsa_sign() -> bool`

Verifies zero-allocation `chacha_tls_seal_buf` / `chacha_tls_open_buf` bit-exact equivalence with
`chacha20_poly1305_seal` + tamper rejection, and `std/crypto/rsa_sign` PKCS#8 RSA-1024 CRT
RSASSA-PSS-SHA256 signing cross-verified against `std/crypto/rsa::rsa_pss_sha256_verify`.

### `test_chacha_aead_inplace_and_hp() -> bool`

Verifies zero-allocation `chacha_aead_seal_inplace` / `chacha_aead_open_inplace` roundtrip,
bit-exact equivalence with `chacha20_poly1305_seal`, tamper rejection, and RFC 9001
`chacha_hp_mask_buf` equivalence with `chacha20_block`.

### `test_wave1a_crypto_hardening() -> bool`

Verifies Ed25519 small-order torsion & non-canonical pubkey rejection, SigV4 CRLF injection
rejection, and X.509 strict trailing-byte rejection.
