# std/crypto/rsa_sign

Pure-Terrane RFC 8017 RSASSA-PSS-SHA256 (`rsa_pss_rsae_sha256`, TLS 1.3 scheme `0x0804`) CRT
signing, PKCS#8 / PKCS#1 RSA private key PEM parsing, and RFC 8446 Section 4.4.2 PEM certificate
chain message encoding (`parse_rsa_private_key_pem`, `parse_cert_chain_msg`,
`rsa_pss_sha256_sign_crt`).

> **Experimental:** Unaudited pure-Terrane cryptography. Do not rely on it for high-assurance
> production security until an independent external audit is completed.

## Permissions
- Only: `alloc`

## Dependencies
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 16 MB
- Fuel: <= 50,000,000
- Overflow: bv

## Behavior

### `parse_rsa_private_key_pem(pem: bytes) -> RsaPrivKey`

Parses a PKCS#8 (`PRIVATE KEY`) or PKCS#1 (`RSA PRIVATE KEY`) PEM-encoded RSA private key
(`1024..=4096` bits) and precomputes 24-bit Montgomery CRT parameters (`p_inv0`, `p_r2`, `q_inv0`,
`q_r2`, `qinv_m`). Returns `RsaPrivKey { ok: false, ... }` on empty or invalid input.

- When `len(pem) == 0`, returns `result.ok == false`

### `parse_cert_chain_msg(cert_pem: bytes) -> bytes`

Extracts all `CERTIFICATE` PEM blocks from `cert_pem` and encodes the RFC 8446 Section 4.4.2
`Certificate` handshake message (type `11`, 4-byte header + body). Returns empty bytes if no valid
certificate block is found.

| cert_pem | returns |
| --- | --- |
| "-----BEGIN CERTIFICATE-----\nAQID\n-----END CERTIFICATE-----" | "\u000b\u0000\u0000\u000c\u0000\u0000\u0000\u0008\u0000\u0000\u0003\u0001\u0002\u0003\u0000\u0000" |
| "" | "" |
| "not a pem" | "" |

### `rsa_pss_sha256_sign_crt(key: RsaPrivKey, msg: bytes, salt32: bytes) -> bytes`

Computes an RFC 8017 Section 9.1.1 RSASSA-PSS-SHA256 signature (`MGF1-SHA256`, `saltLen = 32`) of
`msg` using `salt32` and CRT Montgomery exponentiation over `key`. Returns `key.n_len` big-endian
bytes on success or empty bytes if `not key.ok` or `len(salt32) != 32`.

- Given `len(salt32) == 32`
- When `not key.ok`, returns `len(result) == 0`
- When `key.ok and key.n_len >= 128 and key.n_len <= 512 and key.em_bits >= 1023 and key.em_bits <= 4096 and key.kp >= 1 and key.kp <= 90 and key.kq >= 1 and key.kq <= 90 and len(key.p_limbs) >= key.kp and len(key.p_r2) >= key.kp and len(key.q_limbs) >= key.kq and len(key.q_r2) >= key.kq and len(key.qinv_m) >= key.kp`, returns `len(result) == key.n_len`
- Returns `len(result) == 0 or len(result) == key.n_len`
