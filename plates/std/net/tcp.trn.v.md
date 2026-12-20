# std/net/tcp

Native outbound TCP client primitives (`connect_ip`, `connect`, `read`, `write_all`, `close`)
built on `net.tcp_connect`, `net.tcp_read`, `net.tcp_write`, `net.tcp_close`, and `std/net/dns`.

## Permissions
- Only: `alloc, fs, net`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 16 KB
- Memory: <= 256 KB
- Fuel: <= 250,000
- Overflow: checked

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
