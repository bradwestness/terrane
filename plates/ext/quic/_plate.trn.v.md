# ext/quic

Pure-Terrane, Z3-verified RFC 9000 / RFC 9001 QUIC v1 transport, RFC 9204 QPACK header codec,
and RFC 9114 HTTP/3 server built directly on `std/net/udp`, `std/crypto`, and `ext/tls` with
zero C/OpenSSL/ngtcp2/quiche dependencies:

> **Experimental / Unaudited:** `ext/quic` builds on pure-Terrane `std/crypto` and `ext/tls`
> and has not yet undergone an independent external security audit.

- `ext/quic/codec` (`Only: alloc`) — RFC 9000 variable-length integers, packet number decoding,
  transport parameters encoding, RFC 9001 Initial/Handshake/1-RTT key derivation, AES-128/256-ECB
  & ChaCha20 header protection, and Long/Short packet sealing & opening
- `ext/quic/h3` (`Only: alloc`) — RFC 9204 QPACK static table (`0..98`) request decoder (with
  RFC 7541 Huffman decoding) & response encoder, plus RFC 9114 HTTP/3 `SETTINGS`/`HEADERS`/`DATA`
  stream framing
- `ext/quic/server` (`Only: alloc, clock, fs, io, net, rng`) — Non-blocking dual-stack UDP QUIC v1
  + HTTP/3 server supporting Ed25519 & RSA-PSS-SHA256 certificates, X25519 & P-256 ECDHE,
  `HelloRetryRequest`, multi-stream HTTP/3 requests, and segmented 1-RTT responses

## Permissions
- Only: `alloc, clock, fs, io, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/time` (allow: `clock`)
- `std/crypto` (allow: `alloc, rng`)
- `std/net` (allow: `alloc, net`)
- `std/http` (allow: `alloc`)
- `ext/tls` (allow: `alloc`)

## Limits
- Wasm size: <= 256 KB
- Memory: <= 16 MB
- Fuel: <= 250,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 1,200
- Overflow: checked
