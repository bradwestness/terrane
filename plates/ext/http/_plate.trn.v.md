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

## Permissions
- Only: `alloc, io, clock, rng, fs, http, net`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/io` (allow: `alloc, io`)
- `std/time` (allow: `clock`)
- `std/compress` (allow: `alloc`)
- `std/http` (allow: `alloc, clock, fs, http, net`)
- `ext/resilience` (allow: `alloc, clock, rng`)
- `ext/tls` (allow: `alloc, clock, fs, net, rng`)

## Limits
- Wasm size: <= 288 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 1,200
- Overflow: checked
