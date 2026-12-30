# ext/tls

Pure-Terrane, Z3-verified RFC 8446 TLS 1.3 client & server transport, X.509 certificate chain
and OS root CA verification, ALPN, mutual TLS (mTLS), explicit handshake/transport error
reasons, and persistent HTTPS/1.1 keep-alive connection pooling with zero OpenSSL/curl/C
dependencies:

> **Experimental / Unaudited:** `ext/tls` builds on pure-Terrane `std/crypto` and has not yet
> undergone an independent external security audit (and does not perform CRL/OCSP certificate
> revocation checks). Treat it as experimental until audited.

- `ext/tls/keyschedule` (`Only: alloc`) — RFC 8446 SHA-256 & SHA-384 HKDF-Expand-Label,
  Early/Handshake/Master secrets, Finished MAC, and `TLS_AES_128_GCM_SHA256` (`0x1301`),
  `TLS_AES_256_GCM_SHA384` (`0x1302`), and `TLS_CHACHA20_POLY1305_SHA256` (`0x1303`) record AEAD
- `ext/tls/verify` (`Only: alloc, fs`) — X.509 v3 chain signature verification (Ed25519,
  ECDSA P-256/SHA-256, ECDSA P-384/SHA-384, RSA-PKCS1-SHA256/384/512, RSA-PSS-SHA256/384),
  RFC 6125 hostname/IP SAN matching, validity window checks, TLS 1.3 `CertificateVerify`
  signing/verification, detailed chain error reporting, and OS root CA bundle loading
- `ext/tls/conn` (`Only: alloc, clock, fs, net, rng`) — RFC 8446 TLS 1.3 Client & Server
  handshake (X25519 & P-256 ECDHE, server `HelloRetryRequest`, Ed25519 & RSA-PSS-SHA256
  server identities) and encrypted stream I/O with SNI, ALPN, mTLS, `tls_error`, and
  IPv4/IPv6 dual-stack sockets
- `ext/tls/https` (`Only: alloc, clock, fs, net, rng`) — Persistent HTTPS/1.1 keep-alive
  client and redirect-following fetch with `https_error` built directly over `ext/tls/conn`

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
- Memory: <= 16 MB
- Fuel: <= 250,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 1,200
- Overflow: checked
