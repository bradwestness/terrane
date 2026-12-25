# std/http/fetch

Real native HTTP/1.1 + capability-confined host-backed TLS client (`connect_http`, `conn_is_open`,
`conn_request`, `conn_close`, `tls_request`, `request_once`, `request`, `request_with_retry`,
`get`, `post`, `response_header`). Routes plain `http://` natively over `std/net/dns` + `std/net/tcp`
with persistent keep-alive connections and RFC 9112 chunked/fixed body decoding, routes `https://`
through the OS-backed `(host http.tls_fetch spec_nul body)` boundary (`eff http` only), follows
validated redirects, and supports exponential retry/backoff via `std/time/clock::sleep_ms`.

## Permissions
- Only: `alloc, clock, fs, http, net`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/net` (allow: `alloc, fs, net`)
- `std/time` (allow: `clock`)

## Topology
```mermaid
flowchart LR
    fetch["std/http/fetch"] -->|pure| std_core["std/core"]
    fetch -->|alloc| std_alloc["std/alloc"]
    fetch -->|alloc,fs,net| std_net["std/net"]
    fetch -->|clock| std_time["std/time"]
```

## Limits
- Wasm size: <= 48 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked

## Guidance
- Low-level cleartext TCP HTTP/1.1 transport (`connect_http_timeout`); for general outbound requests with TLS 1.3, redirects, retries, and HTTP/2 ALPN, prefer `ext/http/client`.

## Behavior

### `connect_http(host: bytes, port: int) -> HttpConn`

Resolves `host` via `std/net/tcp::connect(host, port)` and returns a persistent HTTP/1.1
connection handle `HttpConn { fd, host, port, leftover }` (`fd >= 0` on success, `-1` on error).

### `conn_is_open(conn: HttpConn) -> bool`

Returns `true` iff `conn.fd >= 0`.

### `conn_close(conn: HttpConn) -> unit`

Closes `conn.fd` if open and sets `conn.fd = -1`.

### `conn_request(conn: HttpConn, method: bytes, target: bytes, extra_headers: bytes, body: bytes, keep_alive: bool) -> HttpResponse`

Sends one HTTP/1.1 request over an open `HttpConn` and decodes the response (`Content-Length`,
`Transfer-Encoding: chunked`, `HEAD`, or EOF-delimited). Preserves the socket and any pipelined
`leftover` bytes when both caller and server negotiate keep-alive; otherwise closes `conn`.

### `tls_request(method: bytes, url: bytes, extra_headers: bytes, body: bytes) -> HttpResponse`

Executes a single HTTPS request through the capability-confined `(host http.tls_fetch spec_nul body)`
boundary (requiring only `alloc, http`), enforcing `https://`, parsing the raw HTTP/1.1 wire response
with `std/http/client_wire::parse_response_head`, and decoding `Transfer-Encoding: chunked` or fixed bodies.

### `request_once(method: bytes, url: bytes, extra_headers: bytes, body: bytes) -> HttpResponse`

Executes a single HTTP or HTTPS request without following redirects.

### `request(method: bytes, url: bytes, extra_headers: bytes, body: bytes) -> HttpResponse`

Executes an HTTP or HTTPS request, automatically following up to 5 validated redirects
(`301`, `302`, `303`, `307`, `308`) and stripping `extra_headers` across cross-origin hops.

### `request_with_retry(method: bytes, url: bytes, extra_headers: bytes, body: bytes, max_attempts: int, base_backoff_ms: int) -> HttpResponse`

Executes `request` with up to `max_attempts` (`1..=8`) attempts, retrying transport failures and
transient statuses (`429`, `502`, `503`, `504`) with exponential `std/time/clock::sleep_ms` backoff.

### `get(url: bytes) -> HttpResponse`

Convenience wrapper performing `request("GET", url, "", "")`.

### `post(url: bytes, body: bytes) -> HttpResponse`

Convenience wrapper performing `request("POST", url, "Content-Type: application/json", body)`.

### `response_header(resp: HttpResponse, name: bytes) -> bytes`

Case-insensitive lookup for header `name` in `resp.headers`, returning `""` if absent.

### `connect_http_timeout(host: bytes, port: int, connect_ms: int, io_ms: int) -> HttpConn`

Connects to `(host, port)` via `std/net/tcp::connect_timeout` with deadline `connect_ms` and
applies per-operation read/write socket deadline `io_ms` via `std/net/tcp::set_timeout`.

### `conn_set_timeout(conn: HttpConn, io_ms: int) -> bool`

Updates `SO_RCVTIMEO` and `SO_SNDTIMEO` deadlines (`io_ms`) on an open `HttpConn`.

### `request_once_timeout(method: bytes, url: bytes, extra_headers: bytes, body: bytes, connect_ms: int, io_ms: int) -> HttpResponse`

Executes a single HTTP or HTTPS request without following redirects, enforcing `connect_ms` and
`io_ms` deadlines on plain HTTP sockets.

### `request_timeout(method: bytes, url: bytes, extra_headers: bytes, body: bytes, connect_ms: int, io_ms: int) -> HttpResponse`

Executes an HTTP or HTTPS request with up to 5 validated redirects, enforcing `connect_ms` and
`io_ms` deadlines on every hop.
