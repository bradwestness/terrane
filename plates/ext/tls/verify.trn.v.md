# ext/tls/verify

X.509 v3 certificate chain signature verification (Ed25519, ECDSA P-256/SHA-256, ECDSA
P-384/SHA-384, RSA-PKCS1-SHA256/384/512, RSA-PSS-SHA256/384), RFC 6125 hostname/IP SAN
validation, validity window checks, RFC 8446 `CertificateVerify` transcript signing/verification,
detailed chain error reporting, and OS root CA bundle loading.

## Permissions
- Only: `alloc, fs`

## Dependencies
- `std/core` (allow: `pure`)
- `std/crypto` (allow: `alloc`)

## Limits
- Wasm size: <= 160 KB
- Memory: <= 2 MB
- Fuel: <= 1,500,000
- Overflow: checked

## Behavior

### `build_cert_verify_content(transcript_hash: bytes, is_server: bool) -> bytes`

Constructs the exact RFC 8446 Section 4.4.3 `CertificateVerify` signing input
(`0x20*64 || context_string || 0x00 || transcript_hash`), returning 130 bytes for a 32-byte
SHA-256 transcript hash or 146 bytes for a 48-byte SHA-384 transcript hash.

- Given `len(transcript_hash) == 32 or len(transcript_hash) == 48`
- Returns `len(result) == 98 + len(transcript_hash)`

### `verify_cert_signature(child: std/crypto/x509::X509Cert, issuer: std/crypto/x509::X509Cert) -> bool`

Verifies `child`'s cryptographic signature over `child.tbs_raw` using `issuer`'s public key
for Ed25519, ECDSA P-256 SHA-256, ECDSA P-384 SHA-384, RSA-PKCS1-v1_5 SHA-256/384/512, or
RSA-PSS SHA-256/384.

### `verify_tls_cert_verify_sig(cert: std/crypto/x509::X509Cert, scheme: int, transcript_hash: bytes, is_server: bool, sig: bytes) -> bool`

Verifies a TLS 1.3 `CertificateVerify` handshake signature against `cert`'s public key for
`ed25519` (`0x0807`), `ecdsa_secp256r1_sha256` (`0x0403`), `ecdsa_secp384r1_sha384` (`0x0503`),
`rsa_pss_rsae_sha256` (`0x0804`), or `rsa_pss_rsae_sha384` (`0x0805`).

- Given `len(transcript_hash) == 32 or len(transcript_hash) == 48`

### `verify_cert_chain_detailed(chain_der_packed: bytes, ca_pem: bytes, host: bytes, ip_raw: bytes, now_unix_s: int) -> ChainVerifyResult`

Validates a packed sequence of DER certificates (`u24_be(len) || der` entries, leaf first)
against trusted roots in `ca_pem`, returning `ChainVerifyResult { ok, err_msg }` with a specific
human-readable failure reason when `ok == false`.

### `verify_cert_chain(chain_der_packed: bytes, ca_pem: bytes, host: bytes, ip_raw: bytes, now_unix_s: int) -> bool`

Validates a packed sequence of DER certificates (`u24_be(len) || der` entries, leaf first)
against trusted roots in `ca_pem`, checking hostname/IP SAN matching (when `host` or `ip_raw`
is non-empty), certificate validity windows (when `now_unix_s > 0`), CA basic constraints, and
every cryptographic signature in the chain.

### `load_os_ca_bundle() -> bytes`

Loads the host operating system's root CA PEM trust bundle from standard Linux/macOS system
paths (`/etc/ssl/certs/ca-certificates.crt`, `/etc/pki/tls/certs/ca-bundle.crt`,
`/etc/ssl/cert.pem`, `/etc/pki/ca-trust/extracted/pem/tls-ca-bundle.pem`), returning empty bytes
if none is present.

- Returns `len(result) >= 0`
