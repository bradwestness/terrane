# ext/http/h2_server

RFC 9113 HTTP/2 server supporting native TLS 1.3 ALPN `"h2"`, cleartext `h2c` prior knowledge,
and cleartext `Upgrade: h2c` (`101 Switching Protocols` -> Stream 1) (`h2_accept_tls`,
`h2_server_from_tls`, `h2_accept_h2c`, `h2_server_from_tcp`, `h2_server_next_request`,
`h2_server_send_response`, `h2_server_send_rst`, `h2_server_close`). Supports concurrent
multiplexed client streams, automatic `WINDOW_UPDATE` flow control, HPACK compression,
`CONTINUATION` header blocks, `PING -> PING ACK`, `RST_STREAM`, `GOAWAY`, and response trailers
(gRPC-ready).

## Permissions
- Only: `alloc, clock, fs, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/net` (allow: `alloc, fs, net`)
- `std/http` (allow: `alloc`)
- `ext/tls` (allow: `alloc, clock, fs, net, rng`)

## Limits
- Wasm size: <= 320 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Guidance
- Direct RFC 9113 HTTP/2 server (`h2_accept_tls` / `h2_accept_h2c`); for gRPC services prefer `ext/grpc/server` + declarative `## Grpc` in `_plate.trn.v.md`.

## Behavior

### `h2_server_from_tls(tc: ext/tls/conn::TlsConn) -> H2ServerConn`

Initializes an HTTP/2 server connection from an already-handshaked `TlsConn`. If the negotiated
ALPN is `"h2"`, sends server `SETTINGS`, validates the 24-byte client connection preface, and
returns `ok == true, is_h2 == true`. If ALPN is not `"h2"`, keeps `tc` open and returns
`ok == true, is_h2 == false` for HTTP/1.1 fallback.

### `h2_accept_tls(listen_fd: int, cfg: ext/tls/conn::TlsConfig) -> H2ServerConn`

Accepts a TLS 1.3 client on `listen_fd` (defaulting ALPN to `"h2,http/1.1"` when `cfg.alpn_csv`
is empty) and initializes HTTP/2 via `h2_server_from_tls`.

### `h2_server_from_tcp(fd: int) -> H2ServerConn`

Initializes a cleartext HTTP/2 (`h2c`) server connection on connected TCP socket `fd`, handling
both RFC 9113 Section 3.5 prior-knowledge (`PRI * HTTP/2.0`) and Section 3.2 `Upgrade: h2c`
(`101 Switching Protocols` upgrading the initial HTTP/1.1 request to Stream 1). If the client
sends a plain HTTP/1.1 request without `Upgrade: h2c`, returns `ok == true, is_h2 == false` with
buffered bytes preserved.

### `h2_accept_h2c(listen_fd: int) -> H2ServerConn`

Accepts a TCP client on `listen_fd` and initializes cleartext HTTP/2 via `h2_server_from_tcp`.

### `h2_server_next_request(sc: H2ServerConn) -> H2Request`

Pumps HTTP/2 frames on `sc` (replying to `SETTINGS` and `PING`, applying `WINDOW_UPDATE`,
`RST_STREAM`, and `GOAWAY`, and spooling concurrent client streams) until a complete request
stream (`END_STREAM`) is available, returning its `stream_id`, `:method`, `:path`, `:scheme`,
`:authority`, lowercase `headers`, `body`, and `trailers`.

### `h2_server_send_response(sc: H2ServerConn, stream_id: int, status: int, extra_headers: bytes, body: bytes, trailers: bytes) -> bool`

HPACK-encodes `:status` and normalized lowercase response headers, sends `HEADERS`
(+ `CONTINUATION` if required), streams flow-controlled `DATA` frames (pumping `WINDOW_UPDATE`
and concurrent frames when the peer send window reaches 0), and appends an optional trailing
`HEADERS` block with `END_STREAM` when `trailers` is non-empty.

### `h2_server_send_rst(sc: H2ServerConn, stream_id: int, err_code: int) -> bool`

Sends an RFC 9113 `RST_STREAM` frame for `stream_id` with `err_code` and releases its slot.

### `h2_server_close(sc: H2ServerConn) -> unit`

Sends an RFC 9113 `GOAWAY` (`NO_ERROR`) frame carrying `last_stream_id` when in HTTP/2 mode and
closes the underlying TLS or TCP transport.
