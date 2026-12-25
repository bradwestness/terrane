# ext/http/ws

Z3-verified full-duplex RFC 6455 WebSocket client & server over cleartext `ws://` and pure-Terrane
TLS 1.3 `wss://` (`sha1_digest`, `ws_accept_key`, `ws_encode_frame`, `ws_decode_frame`,
`ws_is_upgrade_request`, `ws_connect`, `ws_connect_tls`, `ws_accept_upgrade`,
`ws_accept_tls_upgrade`, `ws_send_text`, `ws_send_binary`, `ws_send_ping`, `ws_send_pong`,
`ws_send_close`, `ws_recv`, `ws_close`).

## Constants
- `WS_OP_CONT = 0`
- `WS_OP_TEXT = 1`
- `WS_OP_BIN = 2`
- `WS_OP_CLOSE = 8`
- `WS_OP_PING = 9`
- `WS_OP_PONG = 10`

## Permissions
- Only: `alloc, clock, fs, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/crypto` (allow: `alloc, rng`)
- `std/net` (allow: `alloc, fs, net`)
- `std/http` (allow: `alloc, net`)
- `ext/tls` (allow: `alloc, clock, fs, net, rng`)

## Limits
- Wasm size: <= 224 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Guidance
- Full-duplex RFC 6455 WebSockets over `ws://` (`ws_connect`) and pure-Terrane TLS 1.3 `wss://` (`ws_connect_tls`).
- On `ext/http/app` servers, prefer `ext/pave/pubsub::res_upgrade_ws_app` (one-line hijack + handshake) or hijack via `res_hijack` + `ws_accept_upgrade`.

## Behavior

### `sha1_digest(data: bytes) -> bytes`

Computes the 20-byte FIPS 180-4 SHA-1 digest of `data` (used strictly for RFC 6455
`Sec-WebSocket-Accept` handshake validation).

- Returns `len(result) == 20`

### `ws_accept_key(client_key: bytes) -> bytes`

Computes the RFC 6455 §1.3 `Sec-WebSocket-Accept` value
`Base64(SHA-1(client_key || "258EAFA5-E914-47DA-95CA-C5AB0DC85B11"))`.

### `ws_encode_frame(opcode: int, payload: bytes, fin: bool, masked: bool, mask_key: bytes) -> bytes`

Encodes a single RFC 6455 WebSocket frame with 7-bit, 16-bit, or 64-bit payload length and
optional 4-byte XOR client masking (`mask_key` length `>= 4` when `masked` is `true`).

### `ws_decode_frame(src: bytes, off: int, max_payload: int) -> WsFrame`

Decodes a single RFC 6455 frame starting at `off` in `src`, unmasking the payload when `MASK=1`
and rejecting payloads exceeding `max_payload`. Sets `need_more = true` when incomplete.

### `ws_is_upgrade_request(method: bytes, headers: bytes) -> bool`

Returns `true` iff `(method, headers)` represents a valid RFC 6455 `GET` WebSocket Upgrade
handshake (`Upgrade: websocket`, `Sec-WebSocket-Version: 13`, and non-empty `Sec-WebSocket-Key`).

### `ws_connect(host: bytes, port: int, path: bytes, extra_headers: bytes, connect_ms: int, io_ms: int) -> WsConn`

Opens a cleartext `ws://` RFC 6455 WebSocket client connection to `(host, port, path)`, validating
HTTP `101 Switching Protocols` and the server's `Sec-WebSocket-Accept` key.

### `ws_connect_tls(host: bytes, port: int, path: bytes, extra_headers: bytes, cfg: ext/tls/conn::TlsConfig) -> WsConn`

Opens a TLS 1.3 `wss://` RFC 6455 WebSocket client connection to `(host, port, path)` using `cfg`
(negotiating ALPN `"http/1.1"` for the RFC 6455 HTTP/1.1 Upgrade handshake).

### `ws_accept_upgrade(cfd: int, req_headers: bytes, leftover: bytes, protocol: bytes) -> WsConn`

Completes the server-side RFC 6455 `101 Switching Protocols` handshake on plain TCP socket `cfd`
and returns a `WsConn` preserving any prefetched `leftover` bytes.

### `ws_accept_tls_upgrade(tconn: ext/tls/conn::TlsConn, req_headers: bytes, leftover: bytes, protocol: bytes) -> WsConn`

Completes the server-side RFC 6455 `101 Switching Protocols` handshake over an established TLS 1.3
connection `tconn` (`wss://`) and returns a `WsConn`.

### `ws_accept_tls(listen_fd: int, cfg: ext/tls/conn::TlsConfig, protocol: bytes) -> WsConn`

Accepts a TLS 1.3 connection on `listen_fd` (with ALPN `"http/1.1"`), reads the HTTP/1.1 WebSocket
Upgrade request, and completes the `101 Switching Protocols` handshake over `wss://`.

### `ws_send_text(ws: WsConn, msg: bytes) -> bool`

Sends a UTF-8 text WebSocket frame (`WS_OP_TEXT`), applying CSPRNG client masking when
`ws.is_client` is `true`.

### `ws_send_binary(ws: WsConn, data: bytes) -> bool`

Sends a binary WebSocket frame (`WS_OP_BIN`), applying CSPRNG client masking when `ws.is_client`
is `true`.

### `ws_send_ping(ws: WsConn, data: bytes) -> bool`

Sends a WebSocket `PING` control frame (`<= 125` bytes).

### `ws_send_pong(ws: WsConn, data: bytes) -> bool`

Sends a WebSocket `PONG` control frame (`<= 125` bytes).

### `ws_send_close(ws: WsConn, code: int, reason: bytes) -> bool`

Sends a WebSocket `CLOSE` control frame with 16-bit big-endian status `code` and optional UTF-8
`reason`, marking `ws.closed = true`.

### `ws_recv(ws: WsConn, max_msg_bytes: int) -> WsMessage`

Receives the next complete WebSocket data message (`WS_OP_TEXT` or `WS_OP_BIN`), transparently
reassembling fragmented frames (`FIN=0` + `WS_OP_CONT`), auto-replying `PONG` to incoming `PING`
frames, enforcing RFC 6455 client/server masking rules, and returning `closed = true` on `CLOSE`
or clean EOF.

### `ws_close(ws: WsConn) -> unit`

Closes the underlying TCP or TLS 1.3 transport of `ws`.
