# httparena/rsa_sign

Pure-Terrane RFC 8017 RSASSA-PSS-SHA256 (`rsa_pss_rsae_sha256`, TLS 1.3 scheme `0x0804`) CRT
signing and PKCS#8 / PKCS#1 PEM private key parsing for TLS 1.3 server `CertificateVerify`.

## Permissions
- Only: `alloc`

## Dependencies
- `std/alloc` (allow: `alloc`)
- `std/crypto` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Overflow: checked

## Behavior

### `parse_rsa_private_key_pem(pem: bytes) -> RsaPrivKey`
Parses a PKCS#8 (`-----BEGIN PRIVATE KEY-----`) or PKCS#1 (`-----BEGIN RSA PRIVATE KEY-----`)
PEM-encoded RSA private key (1024..=4096 bits) and precomputes 24-bit Montgomery CRT parameters
(`p_inv0`, `p_r2`, `q_inv0`, `q_r2`, `qinv_m`). Returns `RsaPrivKey { ok: false, ... }` on invalid
input.

- Unchecked: `returns an opaque RsaPrivKey struct validated via rsa_pss_self_check`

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
`msg` using `salt32` and CRT Montgomery exponentiation over `key`. Returns `n_len` big-endian
bytes on success or empty bytes if `not key.ok` or `len(salt32) != 32`.

- Given `len(salt32) == 32`
- Returns `len(result) == 0 or len(result) == key.n_len`
- Unchecked: `cryptographic RSASSA-PSS-SHA256 CRT signature correctness is verified against OpenSSL TLS 1.3 clients`
