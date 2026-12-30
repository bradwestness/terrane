# ext/http

First-party, Z3-verified ergonomic HTTP/HTTPS client, server, and pluggable middleware library
built strictly on `std/http`, `std/compress`, `std/json`, and `ext/resilience`:

- `ext/http/middleware` (`Only: alloc`) — opt-in server & client middleware transforms:
  negotiated `zstd > gzip > deflate` compression (`with_body` + `Vary: Accept-Encoding`),
  bomb-capped `gzip`/`deflate`/`zstd` decompression, security headers, CORS + preflight,
  constant-time Bearer auth, `terrane dev` live-reload helpers, and access log formatting
- `ext/http/client` (`Only: alloc, clock, rng, fs, http, net`) — opinionated JSON/REST client
  with base URLs, default headers, Bearer auth, opt-in request compression, transparent response
  decompression, `Retry-After`-aware full-jitter retries, and Circuit Breaker integration
- `ext/http/server` (`Only: alloc, io, clock, net`) — ergonomic listener binding, middleware-wrapped
  envelope sending, and elapsed-time access logging over `std/http/serve`
- `ext/http/app` (`Only: alloc, async, clock, fs, io, net, rng`) — high-level zero-allocation
  multi-core HTTP/1.1 application runtime (`serve_app`, `app_worker_run`, zero-copy `Request`,
  streaming templated `Response` with auto-reset `StrBuf`/`JsonBuilder`/`DeflateScratch`,
  `SO_REUSEPORT` + `epoll`/`kqueue`/`io_uring`, lazy `4 MiB` `LargeScratch`, and automatic
  per-request `arena_scope` reclamation)
- `ext/http/brotli` (`Only: alloc, net`) — strictly opt-in zero-allocation Brotli (`br > gzip >
  identity`) response compression bridge for `ext/http/app` using reusable per-worker
  `ext/brotli/codec::BrotliScratch` (zero dictionary overhead for apps that do not import it)
- `ext/http/h2_client` (`Only: alloc, clock, fs, net, rng`) — RFC 9113 HTTP/2 client over cleartext
  `h2c` (prior knowledge) and TLS 1.3 ALPN `"h2"` with concurrent multiplexed streams, automatic
  `WINDOW_UPDATE` flow control, trailers, `PING`/`RST_STREAM`/`GOAWAY`, and zero-reconnect HTTP/1.1
  fallback
- `ext/http/h2_server` (`Only: alloc, clock, fs, net, rng`) — RFC 9113 HTTP/2 server over TLS 1.3
  ALPN `"h2"`, cleartext `h2c` prior knowledge, and cleartext `Upgrade: h2c` (`101 Switching
  Protocols` -> Stream 1) with concurrent stream multiplexing, flow control, and response trailers
- `ext/http/stream` (`Only: alloc, fs, net`) — streaming HTTP/1.1 request/response bodies without
  full-payload buffering, Server-Sent Events (SSE) server & client, and RFC 7578 `multipart/form-data`
- `ext/http/ws` (`Only: alloc, clock, fs, net, rng`) — full-duplex RFC 6455 WebSocket client &
  server over cleartext `ws://` and pure-Terrane TLS 1.3 `wss://` with SHA-1 handshake, masking,
  fragmentation reassembly, and `PING`/`PONG`/`CLOSE` control frames
- `ext/http/timer` (`Only: alloc`) — lazy-allocated binary min-heap timer wheel (`TimerHeap`)
  with ABA-safe `(slot, token)` correlation and `epoll_wait`/`poll` next-timeout calculation for
  non-blocking delayed responses and per-connection idle/read deadlines
- `ext/http/tls_app` (`Only: alloc, async, clock, fs, io, net, rng`) — opt-in Kestrel-grade
  TLS 1.3 (`ext/tls/conn`) + HTTP/2 (`ALPN: h2`) + HTTP/1.1 keep-alive multi-core `AppHandler`
  server (`serve_app_tls`, `serve_app_tls_listener`, `serve_app_tls_conn`) with optional
  `Alt-Svc: h3` advertisement and per-connection I/O timeouts (zero TLS overhead for cleartext
  `ext/http/app` binaries that do not import it)

## Permissions
- Only: `alloc, async, io, clock, rng, fs, http, net`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/async` (allow: `alloc, async`)
- `std/text` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/io` (allow: `alloc, io`)
- `std/time` (allow: `clock`)
- `std/compress` (allow: `alloc`)
- `std/crypto` (allow: `alloc, rng`)
- `std/net` (allow: `alloc, fs, net`)
- `std/http` (allow: `alloc, clock, fs, http, net`)
- `ext/resilience` (allow: `alloc, clock, rng`)
- `ext/tls` (allow: `alloc, clock, fs, net, rng`)
- `ext/brotli` (allow: `alloc`)

## Limits
- Wasm size: <= 320 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 1,200
- Overflow: checked
