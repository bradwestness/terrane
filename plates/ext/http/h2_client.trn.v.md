# ext/http/h2_client

RFC 9113 HTTP/2 client supporting cleartext `h2c` (prior knowledge) and native TLS 1.3 ALPN
`"h2"` (`h2_connect_h2c`, `h2_connect_tls`, `h2_send_request`, `h2_read_response`, `h2_request`,
`h2_ping`, `h2_reset_stream`, `h2_close`). Supports concurrent multiplexed streams, automatic
connection- and stream-level `WINDOW_UPDATE` flow control, HPACK compression, `CONTINUATION`
header blocks, `PING`/`RST_STREAM`/`GOAWAY`, response trailers (gRPC-ready), and zero-reconnect
HTTP/1.1 fallback when ALPN negotiates `"http/1.1"`.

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
- Direct RFC 9113 HTTP/2 multiplexed client (`h2_connect_h2c` / `h2_connect_tls`); for typical REST calls prefer `ext/http/client` with `client_with_http2(c, true)` which automatically handles ALPN fallback and retries.

## Behavior

### `h2_connect_h2c(host: bytes, port: int, connect_ms: int, io_ms: int) -> H2ClientConn`

Opens a cleartext HTTP/2 (`h2c` prior knowledge) TCP connection to `(host, port)`, sends the
24-byte RFC 9113 client connection preface and initial `SETTINGS` frame, and returns an open
`H2ClientConn` (`ok == true`, `is_h2 == true`) ready for concurrent multiplexed streams.

### `h2_connect_tls(host: bytes, port: int, cfg: ext/tls/conn::TlsConfig) -> H2ClientConn`

Connects over pure-Terrane TLS 1.3 offering ALPN `"h2,http/1.1"` (when `cfg.alpn_csv` is empty).
If the server negotiates `"h2"`, sends the HTTP/2 connection preface and initial `SETTINGS` frame
and returns `ok == true, is_h2 == true`. If the server negotiates `"http/1.1"` or no ALPN, keeps
the underlying `TlsConn` open and returns `ok == true, is_h2 == false` so callers can fall back to
HTTP/1.1 without reconnecting.

### `h2_send_request(hc: H2ClientConn, method: bytes, path: bytes, extra_headers: bytes, body: bytes) -> int`

Allocates the next odd client stream ID, HPACK-encodes HTTP/2 pseudo-headers and normalized
request headers, sends `HEADERS` (+ `CONTINUATION` if required) and flow-controlled `DATA` frames,
and returns the assigned stream ID (`> 0`) or `-1` on error.

- Returns `result >= -1`

### `h2_read_response(hc: H2ClientConn, target_stream_id: int) -> H2Response`

Pumps HTTP/2 frames on `hc` (dispatching `SETTINGS`, `PING`, `WINDOW_UPDATE`, `RST_STREAM`,
`GOAWAY`, and spooling interleaved frames for concurrent streams) until `target_stream_id`
completes or resets, returning its status, headers, body, and trailing headers (`trailers`).

### `h2_request(hc: H2ClientConn, method: bytes, path: bytes, extra_headers: bytes, body: bytes) -> H2Response`

Convenience single-stream request executing `h2_send_request` followed by `h2_read_response`.

### `h2_ping(hc: H2ClientConn, opaque8: bytes) -> bool`

Sends an RFC 9113 `PING` frame with 8 opaque bytes and pumps frames until the matching `PING ACK`
is received.

### `h2_reset_stream(hc: H2ClientConn, stream_id: int, err_code: int) -> bool`

Sends an RFC 9113 `RST_STREAM` frame for `stream_id` with `err_code` and releases its local slot.

### `h2_close(hc: H2ClientConn) -> unit`

Sends a `GOAWAY` (`NO_ERROR`) frame when connected in HTTP/2 mode and closes the underlying TLS
or TCP transport.
