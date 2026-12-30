# std/net/tcp

Native dual-stack IPv4/IPv6 TCP client and listener primitives (`listen_v6`, `listen_dual_stack`,
`accept`, `connect_ip`, `connect_ipv6`, `connect`, `connect_timeout`, `read`, `write_all`, `close`)
built on `net.tcp_*` and `std/net/dns`.

## Permissions
- Only: `alloc, fs, net`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 24 KB
- Memory: <= 256 KB
- Fuel: <= 250,000
- Overflow: checked

## Guidance
- Low-level dual-stack TCP & deadline socket wrappers; for HTTP/HTTPS/TLS/DB/messaging prefer `ext/http`, `ext/tls`, and the native `ext/*` clients rather than rolling custom framing.

## Behavior

### `connect_ip(ip_u32: int, port: int) -> int`

Opens an outbound TCP connection to host-order IPv4 `ip_u32` on `port` (`1..=65535`), returning
a socket descriptor `>= 0` on success or `-1` on invalid arguments or connection failure.

- Returns `result >= -1`

### `connect(host: bytes, port: int) -> int`

Resolves `host` via `std/net/dns::resolve_ipv4` and opens an outbound TCP connection on `port`
(`1..=65535`), returning a socket descriptor `>= 0` or `-1` on resolution or connection failure.

- Returns `result >= -1`

### `read(fd: int, max_bytes: int) -> bytes`

Reads up to `max_bytes` bytes (`1..=1048576`) from TCP socket `fd`, returning empty bytes on EOF
or error.

- Returns `len(result) >= 0`

### `write_all(fd: int, data: bytes) -> bool`

Writes all bytes of `data` to TCP socket `fd`, looping across partial writes until complete.
Returns `true` on success or `false` on error.

### `close(fd: int) -> unit`

Closes TCP socket descriptor `fd`.

### `set_timeout(fd: int, timeout_ms: int) -> bool`

Configures `SO_RCVTIMEO` and `SO_SNDTIMEO` deadlines (`0..=600000` ms, `0` disables timeout) on
TCP socket `fd` via `net.tcp_set_timeout`. Returns `true` on success or `false` on error.

### `connect_ip_timeout(ip_u32: int, port: int, timeout_ms: int) -> int`

Opens an outbound TCP connection to host-order IPv4 `ip_u32` on `port` (`1..=65535`) bounded by
connect deadline `timeout_ms` (`0..=600000` ms) via `net.tcp_connect_timeout`, returning a socket
descriptor `>= 0` or `-1` on invalid arguments, timeout, or connection failure.

- Returns `result >= -1`

### `connect_timeout(host: bytes, port: int, timeout_ms: int) -> int`

Resolves `host` via `std/net/dns::resolve_ipv4_timeout` and connects via `connect_ip_timeout`,
bounding both DNS resolution and TCP handshake by `timeout_ms`.

- Returns `result >= -1`

### `read_timeout(fd: int, max_bytes: int, timeout_ms: int) -> bytes`

Applies `set_timeout(fd, timeout_ms)` and reads up to `max_bytes` bytes (`1..=1048576`) from `fd`,
returning empty bytes on deadline expiry, EOF, or error.

- Returns `len(result) >= 0`

### `write_all_timeout(fd: int, data: bytes, timeout_ms: int) -> bool`

Applies `set_timeout(fd, timeout_ms)` and writes all bytes of `data` to `fd`, returning `false`
on deadline expiry or error.

### `listen_v6(ip16: bytes, port: int) -> int`

Binds and listens on 16-byte IPv6 address `ip16` and `port` (`1..=65535`) via `net.tcp_listen_v6`.
When `ip16` is all zeros (`::`), sets `IPV6_V6ONLY=0` for dual-stack IPv6 + IPv4-mapped clients;
otherwise binds IPv6-only (`IPV6_V6ONLY=1`). Returns a listener descriptor `>= 0` or `-1`.

- Returns `result >= -1`

### `listen_dual_stack(port: int) -> int`

Binds and listens on `[::]:port` with `IPV6_V6ONLY=0`, accepting both IPv6 and IPv4 connections
on a single socket. Returns a listener descriptor `>= 0` or `-1`.

- Returns `result >= -1`

### `accept(listen_fd: int) -> int`

Accepts an incoming TCP connection from `listen_fd` via `net.tcp_accept`, returning a connected
socket descriptor `>= 0` or `-1` on error.

- Returns `result >= -1`

### `connect_ipv6_timeout(ip16: bytes, port: int, timeout_ms: int) -> int`

Opens an outbound IPv6 TCP connection to 16-byte `ip16` on `port` (`1..=65535`) bounded by
`timeout_ms` (`0..=600000` ms) via `net.tcp_connect_v6`. Returns a socket descriptor `>= 0` or `-1`.

- Returns `result >= -1`

### `connect_ipv6(ip16: bytes, port: int) -> int`

Opens an outbound IPv6 TCP connection to 16-byte `ip16` on `port` (`1..=65535`). Returns a socket
descriptor `>= 0` or `-1`.

- Returns `result >= -1`

### `set_nonblocking(fd: int, enable: bool) -> bool`

Enables (`enable == true`) or disables (`enable == false`) non-blocking I/O (`O_NONBLOCK` /
`FIONBIO`) on TCP socket `fd`. Returns `true` on success.

- Unchecked: `configures O_NONBLOCK/FIONBIO via net effect; covered by E2E non-blocking TCP/Postgres suites`

### `poll_ready(fd: int, want_write: bool, timeout_ms: int) -> int`

Polls single TCP socket `fd` for readability (and writability when `want_write` is `true`) up to
`timeout_ms` milliseconds (`0..=600000`). Returns `-1` on invalid `fd` or error, `0` on timeout,
or a readiness bitmask (`bit 0` = readable, `bit 1` = writable, `bit 2` = error/hangup).

- Returns `-1 <= result <= 7`
- When `fd < 0`, returns `result == -1`

### `read_into(fd: int, dst: bytes) -> int`

Performs a zero-allocation non-blocking read into `dst`, returning bytes read (`> 0`), `0` on clean
EOF, `-1` on `EAGAIN`/`EWOULDBLOCK`, or `-2` on invalid `fd`/empty `dst`/socket error.

- When `fd < 0`, returns `result == -2`

### `write_nb(fd: int, data: bytes, off: int, length: int) -> int`

Zero-copy, length-bounded socket write of `data[off..off + length)` with `MSG_NOSIGNAL` /
`SO_NOSIGPIPE`. Returns bytes written (`>= 0`), `-2` on non-blocking `EAGAIN`/`EWOULDBLOCK`, or
`-1` on invalid arguments or socket error.

- When `fd < 0`, returns `result == -1`

### `set_ktls(fd: int, is_rx: bool, cipher_suite: int, key: bytes, iv12: bytes, seq: int) -> int`

Enables Linux kernel TLS 1.3 offload (`SOL_TCP/TCP_ULP="tls"` + `SOL_TLS/TLS_TX` or `TLS_RX`)
on connected TCP socket `fd` for `TLS_AES_128_GCM_SHA256` (`0x1301`), `TLS_AES_256_GCM_SHA384`
(`0x1302`), or `TLS_CHACHA20_POLY1305_SHA256` (`0x1303`) using 16- or 32-byte `key`, 12-byte
`iv12`, and initial 64-bit record sequence `seq >= 0`. Returns `0` iff the kernel activated
kTLS, `-1` if kTLS is unsupported on the host OS/kernel (allowing seamless userspace AEAD
fallback), or `-2` on invalid arguments.

- Returns `result >= -2 and result <= 0`
- When `fd < 0 or len(iv12) != 12 or seq < 0`, returns `result == -2`
- When `fd >= 0 and len(iv12) == 12 and seq >= 0 and ((cipher_suite == 4865 and len(key) == 16) or ((cipher_suite == 4866 or cipher_suite == 4867) and len(key) == 32))`, returns `result >= -1 and result <= 0`
