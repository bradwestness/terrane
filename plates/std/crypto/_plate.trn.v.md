# std/crypto

Zero-dependency, Z3-verified pure-Terrane cryptography primitives:

> **Experimental / Unaudited:** `std/crypto` has not yet undergone an independent external
> cryptographic security audit. It is intended for experimentation and testing; do not rely on it
> as your sole security boundary for high-assurance production workloads until audited.

- `std/crypto/encoding` (`Only: alloc`) — constant-time comparison (`ct_eq`), memory `zeroize`,
  hexadecimal, RFC 4648 Base64, and unpadded Base64URL codecs
- `std/crypto/rand` (`Only: alloc, rng`) — OS CSPRNG byte filling (`fill_bytes`,
  `random_bytes`), RFC 9562 UUIDv4, and URL-safe random tokens
- `std/crypto/ulid` (`Only: alloc, clock, rng`) — Crockford Base32 ULIDs (`ulid`, `ulid_at`)
- `std/crypto/mac` (`Only: alloc`) — RFC 2104 HMAC-SHA256/SHA384 & RFC 5869 HKDF-SHA256/SHA384
- `std/crypto/sigv4` (`Only: alloc`) — AWS Signature Version 4 (`AWS4-HMAC-SHA256`) request signing, header authorization, and presigned URLs
- `std/crypto/chacha20` (`Only: alloc`) — RFC 8439 ChaCha20-Poly1305 AEAD & zero-allocation RFC 8446 TLS 1.3 record seal/open
- `std/crypto/aes_gcm` (`Only: alloc`) — NIST SP 800-38D AES-128-GCM & AES-256-GCM AEAD with
  branchless table-free GF(2^8) algebraic S-box
- `std/crypto/kdf` (`Only: alloc`) — RFC 7693 BLAKE2b, RFC 2898 PBKDF2-HMAC-SHA256,
  RFC 9106 Argon2id, and PHC-formatted password hashing/verification
- `std/crypto/sha512` (`Only: alloc`) — FIPS 180-4 SHA-512 & SHA-384
- `std/crypto/ed25519` (`Only: alloc`) — RFC 8032 Ed25519 key derivation, signing, and verification
- `std/crypto/x25519` (`Only: alloc`) — RFC 7748 X25519 Curve25519 Elliptic-Curve Diffie-Hellman
- `std/crypto/p256` (`Only: alloc`) — FIPS 186-4 ECDSA P-256 (`secp256r1`) verification & ECDH
- `std/crypto/p384` (`Only: alloc`) — FIPS 186-4 ECDSA P-384 (`secp384r1`) signature verification
- `std/crypto/rsa` (`Only: alloc`) — RFC 8017 RSASSA-PKCS1-v1_5 (SHA-256/384/512) & RSASSA-PSS
  (SHA-256/384) verification
- `std/crypto/rsa_sign` (`Only: alloc`) — RFC 8017 RSASSA-PSS-SHA256 CRT signing (`0x0804`),
  PKCS#8/PKCS#1 RSA private key PEM parsing, and RFC 8446 `Certificate` message encoding
- `std/crypto/x509` (`Only: alloc`) — Strict ASN.1 DER / PEM / X.509 v3 / PKCS#8 parser & RFC 6125 hostname matcher

## Permissions
- Only: `alloc, clock, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/time` (allow: `alloc, clock`)
- `std/rand` (allow: `rng`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 16 MB
- Fuel: <= 250,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 1,200
- Overflow: bv
