# ext/tls/https

Persistent HTTPS/1.1 keep-alive connection pooling and redirect-following fetch (`https_connect`,
`https_request`, `https_close`, `https_fetch`) built directly over pure-Terrane TLS 1.3
(`ext/tls/conn`) and `std/http/client_wire` with zero `curl` subprocesses.

## Permissions
- Only: `alloc, clock, fs, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/http` (allow: `alloc`)

## Limits
- Wasm size: <= 256 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Guidance
- Low-level persistent HTTPS/1.1 keep-alive client over `ext/tls/conn`; for REST/JSON/retry/HTTP2/circuit-breaker workflows prefer `ext/http/client`.

## Behavior

### `https_connect(host: bytes, port: int, cfg: ext/tls/conn::TlsConfig) -> HttpsConn`

Opens a persistent TLS 1.3 connection to `(host, port)` (defaulting ALPN to `"http/1.1"` when
`cfg.alpn_csv` is empty) ready for one or more keep-alive HTTPS/1.1 requests.

### `https_from_tls(tc: ext/tls/conn::TlsConn, host: bytes, port: int) -> HttpsConn`

Wraps an already-handshaked `TlsConn` `tc` into an `HttpsConn` ready for HTTP/1.1 requests
(for zero-reconnect fallback when an ALPN `"h2,http/1.1"` handshake negotiates `"http/1.1"`).

### `https_request(hc: HttpsConn, method: bytes, target: bytes, extra_headers: bytes, body: bytes) -> HttpsResponse`

Executes a single HTTP/1.1 request over the open TLS 1.3 connection `hc`, handling fixed
`Content-Length`, `Transfer-Encoding: chunked`, and close-delimited responses while preserving
connection keep-alive state for subsequent requests.

### `https_close(hc: HttpsConn) -> unit`

Sends a TLS 1.3 `close_notify` alert and closes the underlying TCP socket of `hc`.

### `https_fetch(method: bytes, url: bytes, extra_headers: bytes, body: bytes, cfg: ext/tls/conn::TlsConfig) -> HttpsResponse`

Performs a one-shot HTTPS/1.1 request to `url` with up to 5 validated `https://` redirects,
automatically stripping `Authorization`/`Cookie` headers across origins and using `cfg` for
CA trust, mTLS client certificates, ALPN, and timeouts. When `ok == false`, `err_msg` (also
accessible via `https_error`) contains the specific TLS or HTTP failure reason.

### `https_error(resp: HttpsResponse) -> bytes`

Returns the failure reason recorded on `resp` (or `""` on success).
