# std/crypto/rsa

RFC 8017 RSASSA-PKCS1-v1_5 SHA-256 (`rsa_pkcs1v15_sha256_verify`) and RSASSA-PSS SHA-256
(`rsa_pss_sha256_verify`, MGF1-SHA256, 32-byte salt — TLS 1.3 `rsa_pss_rsae_sha256`) digital
signature verification supporting 1024-bit through 4096-bit RSA moduli (`128..=512` bytes) using
variable-width 16-bit Montgomery modular exponentiation and constant-time validation.

## Permissions
- Only: `alloc`

## Dependencies
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 24 KB
- Fuel: <= 750,000
- Overflow: bv

## Behavior

### `rsa_pkcs1v15_sha256_verify(mod_n: bytes, exp_e: bytes, msg: bytes, sig: bytes) -> bool`

Verifies an RFC 8017 RSASSA-PKCS1-v1_5 SHA-256 signature `sig` of `msg` against big-endian RSA
public modulus `mod_n` (`128..=512` bytes, odd) and public exponent `exp_e` (`>= 3`, odd).
Rejects even moduli, non-canonical signatures (`sig >= mod_n`), or malformed PKCS#1 v1.5 padding.

### `rsa_pss_sha256_verify(mod_n: bytes, exp_e: bytes, msg: bytes, sig: bytes) -> bool`

Verifies an RFC 8017 Section 9.1.2 RSASSA-PSS SHA-256 signature (`MGF1-SHA256`, `saltLen = 32`,
matching TLS 1.3 `rsa_pss_rsae_sha256` `0x0804`) of `msg` against big-endian RSA public modulus
`mod_n` (`128..=512` bytes, odd) and public exponent `exp_e` (`>= 3`, odd).
