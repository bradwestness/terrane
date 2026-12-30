# ext/quic/server

Pure-Terrane non-blocking dual-stack UDP QUIC v1 (RFC 9000 / RFC 9001) and HTTP/3 (RFC 9114)
server built on `std/net/udp`, `ext/quic/codec`, `ext/quic/h3`, `ext/tls/keyschedule`, and
`std/crypto`. Supports Ed25519 (`0x0807`) and RSA-PSS-SHA256 (`0x0804`) certificates, X25519
(`0x001d`) and P-256 (`0x0017`) ECDHE, `HelloRetryRequest` for PQ-first clients, coalesced
Initial/Handshake/1-RTT packets, multi-packet `CRYPTO` and `STREAM` reassembly, and flow-controlled
segmented 1-RTT HTTP/3 responses.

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

## Behavior

### `quic_config_default(cert_pem: bytes, key_pem: bytes) -> QuicConfig`

Constructs a default `QuicConfig` with ALPN `"h3"`, `max_conns = 64`, and `max_idle_ms = 30000`.

- Returns `result.max_conns == 64 and result.max_idle_ms == 30000`

### `h3_response(status: int, content_type: bytes, body: bytes) -> H3Response`

Constructs an uncompressed `H3Response` with empty `content_encoding`.

- Returns `result.status == status and len(result.content_encoding) == 0`

### `h3_response_ce(status: int, content_type: bytes, content_encoding: bytes, body: bytes) -> H3Response`

Constructs an `H3Response` with explicit `content_encoding` (e.g. `"br"` or `"gzip"`).

- Returns `result.status == status`

### `quic_server_new(fd: int, cfg: QuicConfig) -> QuicServer`

Initializes a `QuicServer` over an already-bound non-blocking dual-stack UDP socket `fd`,
pre-parsing the server certificate chain and Ed25519 or RSA-PSS-SHA256 private key. Returns
`QuicServer { ok: false, ... }` if `fd < 0` or the certificate/key is invalid.

- When `fd < 0`, returns `result.ok == false`

### `quic_server_bind(port: int, cfg: QuicConfig) -> QuicServer`

Binds a dual-stack UDP socket on `[::]:port` (`SO_REUSEPORT` + non-blocking) and initializes a
`QuicServer`. Returns `QuicServer { ok: false, ... }` if `port < 0`, `port > 65535`, bind fails,
or the certificate/key is invalid.

- When `port < 0 or port > 65535`, returns `result.ok == false`

### `quic_server_poll_once(srv: QuicServer, handler: H3Handler) -> int`

Drains available UDP datagrams from `srv.fd`, processes QUIC Initial/HRR/Handshake/1-RTT packets,
dispatches completed HTTP/3 client request streams to `handler`, flushes paced 1-RTT response
chunks, and sweeps idle connections. Returns the number of datagrams processed (`>= 0`), or `-1`
if `not srv.ok`.

- Returns `result >= -1 and (not old(srv.ok) implies result == -1)`

### `quic_server_serve(srv: QuicServer, handler: H3Handler) -> int`

Runs the blocking QUIC/HTTP/3 event loop using `std/net/tcp::poll_ready` until `srv` becomes
inactive or encounters a fatal socket error. Returns `0` on clean exit or `-1` if `not srv.ok`.

- Returns `result >= -1 and (not old(srv.ok) implies result == -1)`

### `quic_server_close(srv: QuicServer) -> bool`

Closes `srv.fd` (if open) and marks `srv.ok = false`. Returns `true` if an open socket was closed,
or `false` if `srv.fd < 0`.

- Returns `srv.fd == -1 and srv.ok == false`
