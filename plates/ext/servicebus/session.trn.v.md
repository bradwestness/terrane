# ext/servicebus/session

Low-level AMQP 1.0 TCP / TLS 1.3 transport, frame I/O, SASL (`MSSBCBS`/`ANONYMOUS`) +
`Open`/`Begin` connection handshake, `$cbs` Claims-Based Security `put-token` RPC, and link
detach/drain lifecycle for `ext/servicebus/client`.

## Permissions
- Only: `alloc, clock, fs, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/time` (allow: `alloc, clock`)
- `std/net` (allow: `alloc, fs, net`)
- `ext/tls` (allow: `alloc, clock, fs, net, rng`)
- `ext/servicebus/amqp1_codec` (allow: `alloc`)
- `ext/servicebus/auth` (allow: `alloc`)
- `ext/servicebus/wire` (allow: `alloc`)

## Limits
- Wasm size: <= 256 KB
- Memory: <= 16 MB
- Fuel: <= 50,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Behavior

### `sb_conn_sock_fd(conn: SbConn) -> int`
Returns the underlying OS socket descriptor for `conn` (whether cleartext TCP or TLS 1.3).
- Unchecked: `trivial field accessor on SbConn`

### `sb_tr_write(conn: SbConn, data: bytes) -> bool`
Writes `data` over `conn`'s TCP or TLS 1.3 transport.
- When `not conn.ok`, returns `not result`
- Unchecked: `writes to live TCP/TLS socket`

### `sb_read_frame(conn: SbConn) -> RawFrame`
Reads the next non-empty AMQP 1.0 frame from `conn`, skipping empty heartbeat frames and
detecting broker `Close` (`0x18`) frames.
- When `not conn.ok`, returns `not result.ok`
- Unchecked: `reads from live TCP/TLS socket`

### `sb_session_connect(cfg: SbConfig) -> SbConn`
Opens TCP or TLS 1.3 transport to `(cfg.host, cfg.port)` and completes AMQP 1.0 SASL +
`Open`/`Begin`. Fails closed if `cfg.port` is outside `1..=65535`.
- When `cfg.port < 1 or cfg.port > 65535`, returns `not result.ok`

### `sb_session_close(conn: SbConn) -> unit`
Sends AMQP `Close` best-effort, closes TCP/TLS transport, and marks `conn` closed.
- Returns `not conn.ok`
- Unchecked: `closes live TCP/TLS socket`

### `sb_session_cbs_auth(conn: SbConn, entity_path: bytes) -> bool`
Opens `$cbs` sender/receiver links on first call and authorizes `entity_path` via `$cbs`
`put-token` (SAS HMAC-SHA256 or Entra ID JWT), verifying a `2xx` status code.
- When `not conn.ok`, returns `not result`
- Unchecked: `performs live AMQP 1.0 $cbs RPC`

### `sb_session_detach_and_drain(conn: SbConn, handle: int) -> bool`
Sends `Detach(handle, closed=true)` and drains incoming frames until the peer `Detach` arrives,
abandoning any racing in-flight `Transfer` cleanly.
- When `not conn.ok`, returns `not result`
- Unchecked: `performs live AMQP 1.0 link detach`

### `sb_format_link_name(prefix: bytes, h: int) -> bytes`
Formats a deterministic link/message identifier `<prefix><h>`.
- Returns `len(result) >= 0`

| prefix | h | returns |
| --- | --- | --- |
| "tx-" | 2 | "tx-2" |
| "rx-" | 10 | "rx-10" |
