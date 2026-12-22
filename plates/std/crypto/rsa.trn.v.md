# std/crypto/rsa

RFC 8017 RSASSA-PKCS1-v1_5 SHA-256 digital signature verification (`rsa_pkcs1v15_sha256_verify`)
supporting 1024-bit through 4096-bit RSA moduli (`128..=512` bytes) using variable-width 16-bit
Montgomery modular exponentiation and strict constant-time EMSA-PKCS1-v1_5 DigestInfo validation.

## Permissions
- Only: `alloc`

## Dependencies
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 20 KB
- Fuel: <= 750,000
- Overflow: bv

## Behavior

### `rsa_pkcs1v15_sha256_verify(mod_n: bytes, exp_e: bytes, msg: bytes, sig: bytes) -> bool`

Verifies an RFC 8017 RSASSA-PKCS1-v1_5 SHA-256 signature `sig` of `msg` against big-endian RSA
public modulus `mod_n` (`128..=512` bytes, odd) and public exponent `exp_e` (`>= 3`, odd).
Rejects even moduli, non-canonical signatures (`sig >= mod_n`), or malformed PKCS#1 v1.5 padding.
