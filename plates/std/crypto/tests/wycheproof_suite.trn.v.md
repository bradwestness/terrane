# std/crypto/tests/wycheproof_suite

Wycheproof-style positive and must-reject cryptographic test suite covering:
- Constant-time AES-128-GCM & AES-256-GCM (NIST SP 800-38D empty/AAD/multi-block + bit-flip,
  wrong-key, wrong-nonce, and truncated-tag rejections) and ChaCha20-Poly1305
- Ed25519 (RFC 8032 valid + `S >= L` malleable signature, identity point, and bit-flip rejections)
  and X25519 (RFC 7748 valid + all-zero, low-order, and non-canonical `p`/`p+1` point rejections)
- ECDSA P-256 & P-384 + P-256 ECDH (OpenSSL-verified valid signatures/shared secrets + `r=0`,
  `s=0`, `r>=n`, `s>=n`, off-curve point, and strict ASN.1 X.690 DER non-canonical leading-zero /
  negative-integer / trailing-garbage rejections)
- RSA-2048 PKCS#1 v1.5 (SHA-256, SHA-384, SHA-512) & RSASSA-PSS (SHA-256, SHA-384) (valid
  OpenSSL vectors + cross-hash, wrong-salt-length, `sig>=n`, even-modulus, `e=1`, and bit-flip
  rejections)

## Permissions
- Only: `alloc`

## Dependencies
- `std/crypto` (allow: `alloc`)

## Limits
- Wasm size: <= 192 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: bv

## Tests

### `test_wycheproof_aead_aes_gcm_and_chacha() -> bool`

Verifies constant-time AES-128-GCM, AES-256-GCM, and ChaCha20-Poly1305 against empty, AAD-only,
and multi-block positive vectors and rejects 1-bit tag/ciphertext/AAD/key/nonce tampering and
truncated inputs.

### `test_wycheproof_ed25519_and_x25519() -> bool`

Verifies Ed25519 and X25519 positive vectors and rejects malleable Ed25519 `S >= L` signatures,
identity public keys, and X25519 low-order / all-zero / non-canonical points.

### `test_wycheproof_ecdsa_p256_p384_and_der() -> bool`

Verifies OpenSSL-generated P-256 ECDH, P-256 ECDSA, and P-384 ECDSA positive vectors and rejects
out-of-range scalars, off-curve points, and Wycheproof non-canonical ASN.1 DER ECDSA encodings.

### `test_wycheproof_rsa_pkcs1_and_pss() -> bool`

Verifies OpenSSL-generated RSA-2048 PKCS#1 v1.5 (SHA-256/384/512) and RSASSA-PSS (SHA-256/384)
vectors and rejects cross-hash, wrong-salt-length, non-canonical `sig >= n`, even-modulus, and
exponent-1 inputs.
