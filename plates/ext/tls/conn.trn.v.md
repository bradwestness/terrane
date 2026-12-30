# ext/tls/conn

RFC 8446 TLS 1.3 client & server transport over native dual-stack IPv4/IPv6 TCP sockets
(`tls_connect`, `tls_connect_with_config`, `tls_handshake_client`, `tls_accept`,
`tls_handshake_server`, `tls_read`, `tls_write_all`, `tls_close`, `tls_alpn`, `tls_is_open`,
`tls_error`). Supports X25519 and P-256 (`secp256r1`) key exchange (with server `HelloRetryRequest`
for PQ-first clients), `TLS_CHACHA20_POLY1305_SHA256` (`0x1303`), `TLS_AES_128_GCM_SHA256`
(`0x1301`), and `TLS_AES_256_GCM_SHA384` (`0x1302`), SNI, ALPN, Ed25519 and RSA-2048/4096
(`rsa_pss_rsae_sha256` `0x0804`) server identities, mutual TLS (mTLS), OS root CA and custom CA
verification, explicit handshake/transport error reasons (`err_msg` / `tls_error`), and full
RFC 6125 hostname/IP SAN checks.

## Permissions
- Only: `alloc, clock, fs, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/time` (allow: `clock`)
- `std/crypto` (allow: `alloc, rng`)
- `std/net` (allow: `alloc, fs, net`)

## Limits
- Wasm size: <= 256 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Guidance
- Pure-Terrane RFC 8446 TLS 1.3 transport (zero OpenSSL). Start from `tls_config_default()` (verifies against OS root CAs) and chain `tls_config_with_alpn`, `tls_config_with_ca_pem`, `tls_config_with_identity`, or `tls_config_with_require_client_cert`.
- When linking `ext/http/ws` for cleartext-only `ws://`, use `tls_empty_conn()` so TLS handshake code is tree-shaken cleanly.

## Behavior

### `tls_config_default() -> TlsConfig`

Creates a default `TlsConfig` with OS root CA verification enabled, strict certificate checks
(`insecure_skip_verify = false`), no ALPN restriction, `connect_timeout_ms = 5000`, and
`io_timeout_ms = 15000`.

### `tls_config_with_alpn(cfg: TlsConfig, alpn_csv: bytes) -> TlsConfig`

Returns a copy of `cfg` offering/negotiating comma-separated ALPN protocols (e.g., `"h2,http/1.1"`).

### `tls_config_with_ca_pem(cfg: TlsConfig, ca_pem: bytes) -> TlsConfig`

Returns a copy of `cfg` trusting the PEM root CA bundle `ca_pem` (used for server verification
on clients and client-certificate verification on mTLS servers).

### `tls_config_with_identity(cfg: TlsConfig, cert_pem: bytes, key_pem: bytes) -> TlsConfig`

Returns a copy of `cfg` presenting PEM certificate chain `cert_pem` and PKCS#8 Ed25519 or
PKCS#8/PKCS#1 RSA (`1024..=4096` bit) private key `key_pem` (used by TLS servers and mTLS clients).

### `tls_config_with_require_client_cert(cfg: TlsConfig, require_client: bool) -> TlsConfig`

Returns a copy of `cfg` enabling or disabling mutual TLS (`CertificateRequest` + client
certificate verification against `ca_pem`) on TLS servers.

### `tls_config_with_timeouts(cfg: TlsConfig, connect_ms: int, io_ms: int) -> TlsConfig`

Returns a copy of `cfg` with connect and I/O socket deadlines clamped to `[0, 600000]` ms.

### `tls_handshake_client(fd: int, host: bytes, cfg: TlsConfig) -> TlsConn`

Performs an RFC 8446 TLS 1.3 client handshake over an already-connected TCP descriptor `fd`,
verifying the server certificate chain and `host` (unless explicitly disabled) and returning a
ready `TlsConn` (`ok == true` on success).

### `tls_connect_with_config(host: bytes, port: int, cfg: TlsConfig) -> TlsConn`

Connects to `(host, port)` over dual-stack IPv4/IPv6 TCP and performs a TLS 1.3 client
handshake using `cfg`. Closes the socket automatically if the handshake fails.

### `tls_connect(host: bytes, port: int) -> TlsConn`

Convenience TLS 1.3 client connection using `tls_config_default()`.

### `tls_handshake_server(fd: int, cfg: TlsConfig) -> TlsConn`

Performs an RFC 8446 TLS 1.3 server handshake over an accepted TCP descriptor `fd` using the
server identity (`cert_pem` + Ed25519 or RSA `key_pem`), supporting X25519, P-256, and
`HelloRetryRequest`, negotiating ALPN, and optionally enforcing mutual TLS client certificates
against `ca_pem`.

### `tls_accept(listen_fd: int, cfg: TlsConfig) -> TlsConn`

Accepts a TCP client from `listen_fd` and completes a TLS 1.3 server handshake using `cfg`.

### `tls_read(conn: TlsConn, max_bytes: int) -> bytes`

Reads up to `max_bytes` decrypted application bytes from `conn`, transparently handling TLS
record boundaries, post-handshake `NewSessionTicket` messages, and `close_notify` alerts.

- Returns `len(result) >= 0`

### `tls_write_all(conn: TlsConn, data: bytes) -> bool`

Encrypts and writes all bytes of `data` to `conn` in `<= 16384`-byte TLS 1.3 records.

### `tls_close(conn: TlsConn) -> unit`

Sends an encrypted TLS 1.3 `close_notify` alert, marks `conn` closed, and closes its TCP socket.

### `tls_alpn(conn: TlsConn) -> bytes`

Returns the ALPN protocol negotiated during the handshake (or `""` if none).

### `tls_is_open(conn: TlsConn) -> bool`

Returns `true` iff `conn` completed its handshake and has not been closed or received an alert.

### `tls_error(conn: TlsConn) -> bytes`

Returns the human-readable failure reason recorded when `conn` failed to connect, handshake,
or encountered a TLS alert/record error (or `""` on success).

### `tls_empty_conn() -> TlsConn`

Constructs an inactive closed `TlsConn` placeholder (`fd == -1`, `ok == false`) for cleartext
wrappers that embed a `TlsConn` field without performing a TLS handshake.

- Unchecked: `returns an inactive closed TlsConn placeholder with fd == -1 and ok == false`
