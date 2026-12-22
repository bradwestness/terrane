# ext/tls

Pure-Terrane, Z3-verified RFC 8446 TLS 1.3 client & server transport, X.509 certificate chain
and OS root CA verification, ALPN, mutual TLS (mTLS), and persistent HTTPS/1.1 keep-alive
connection pooling with zero OpenSSL/curl/C dependencies:

- `ext/tls/keyschedule` (`Only: alloc`) — RFC 8446 HKDF-Expand-Label, Early/Handshake/Master
  secrets, Finished MAC, and AES-128-GCM (`0x1301`) / ChaCha20-Poly1305 (`0x1303`) record AEAD
- `ext/tls/verify` (`Only: alloc, fs`) — X.509 v3 chain signature verification (Ed25519,
  ECDSA P-256, RSA-PKCS1-SHA256, RSA-PSS-SHA256), RFC 6125 hostname/IP SAN matching, validity
  window checks, TLS 1.3 `CertificateVerify` signing/verification, and OS root CA bundle loading
- `ext/tls/conn` (`Only: alloc, clock, fs, net, rng`) — RFC 8446 TLS 1.3 Client & Server
  handshake and encrypted stream I/O with SNI, ALPN, mTLS, and IPv4/IPv6 dual-stack sockets
- `ext/tls/https` (`Only: alloc, clock, fs, net, rng`) — Persistent HTTPS/1.1 keep-alive
  client and redirect-following fetch built directly over `ext/tls/conn`

## Permissions
- Only: `alloc, clock, fs, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/time` (allow: `clock`)
- `std/crypto` (allow: `alloc, rng`)
- `std/net` (allow: `alloc, fs, net`)
- `std/http` (allow: `alloc`)

## Limits
- Wasm size: <= 256 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 1,200
- Overflow: checked
