# std/net/udp

Native dual-stack IPv4/IPv6 UDP datagram sockets (`bind_v6`, `bind_dual_stack`, `recvfrom`,
`sendto`, `close`) and 18-byte peer-address helpers (`make_peer_v4`, `make_peer_v6`, `peer_port`)
built on `net.udp_bind`, `net.udp_recvfrom`, `net.udp_sendto`, and `net.tcp_close`. Designed for
zero-allocation QUIC, DNS, and real-time datagram servers across Linux, macOS, and Windows.

## Permissions
- Only: `alloc, net`

## Limits
- Wasm size: <= 16 KB
- Memory: <= 256 KB
- Fuel: <= 120,000
- Overflow: checked

## Behavior

### `make_peer_v4(ip_u32: int, port: int) -> bytes`

Encodes a host-order IPv4 address (`0..=4294967295`) and UDP port (`0..=65535`) as an 18-byte
IPv4-mapped IPv6 peer address (`::ffff:a.b.c.d || port_be16`). Returns empty bytes on invalid inputs.

- When `ip_u32 >= 0 and ip_u32 <= 4294967295 and port >= 0 and port <= 65535`, returns `len(result) == 18`
- When `port < 0`, returns `len(result) == 0`

### `make_peer_v6(ip16: bytes, port: int) -> bytes`

Encodes a 16-byte IPv6 address `ip16` and UDP port (`0..=65535`) as an 18-byte peer address
(`ip16 || port_be16`). Returns empty bytes on invalid inputs.

- When `len(ip16) == 16 and port >= 0 and port <= 65535`, returns `len(result) == 18`
- When `len(ip16) != 16`, returns `len(result) == 0`

### `peer_port(peer18: bytes) -> int`

Extracts the big-endian UDP port (`0..=65535`) from an 18-byte peer address, or `-1` if
`len(peer18) < 18`.

- Returns `result >= -1 and result <= 65535`
- When `len(peer18) < 18`, returns `result == -1`

### `bind_v6(ip16: bytes, port: int, reuse_port: bool, nonblock: bool) -> int`

Binds an `AF_INET6` `SOCK_DGRAM` socket on 16-byte `ip16` and `port` (`0..=65535`, `0` requests
an ephemeral port), setting `IPV6_V6ONLY=0` for `::` or IPv4-mapped `::ffff:*` addresses, optional
`SO_REUSEPORT` (`reuse_port`), and optional `O_NONBLOCK` / `FIONBIO` (`nonblock`). Returns a
socket descriptor `>= 0` or `-1` on error.

- Returns `result >= -1`
- When `len(ip16) != 16`, returns `result == -1`

### `bind_dual_stack(port: int, reuse_port: bool, nonblock: bool) -> int`

Binds a dual-stack UDP socket on `[::]:port` accepting both IPv4 and IPv6 datagrams. Returns a
socket descriptor `>= 0` or `-1` on error.

- Returns `result >= -1`
- When `port < 0 or port > 65535`, returns `result == -1`

### `recvfrom(fd: int, dst: bytes, peer_out: bytes) -> int`

Zero-allocation receive of a UDP datagram into `dst`, writing the sender's 18-byte peer address
(`ip16 || port_be16`) into `peer_out`. Returns datagram byte count (`>= 0`), `-1` on non-blocking
`EAGAIN`/`EWOULDBLOCK`, or `-2` on invalid arguments or socket error.

- Returns `result >= -2`
- When `fd < 0`, returns `result == -2`

### `sendto(fd: int, data: bytes, length: int, peer18: bytes) -> int`

Zero-allocation send of `data[0..length)` to 18-byte `peer18` (`ip16 || port_be16`). Returns
bytes sent (`>= 0`), `-2` on non-blocking `EAGAIN`/`EWOULDBLOCK`, or `-1` on invalid arguments or
socket error.

- Returns `result >= -2`
- When `fd < 0`, returns `result == -1`

### `close(fd: int) -> bool`

Closes UDP socket descriptor `fd`, returning `true` if `fd >= 0` was closed or `false` if `fd < 0`.

- When `fd < 0`, returns `result == false`
- When `fd >= 0`, returns `result == true`
