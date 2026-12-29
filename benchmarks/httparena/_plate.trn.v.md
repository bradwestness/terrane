# httparena

Z3-verified Terrane multi-core HTTP/1.1, HTTP/2 (`h2c` & `h2`), WebSocket, gRPC, and pure-Terrane
RFC 8446 TLS 1.3 server implementing all 23 non-H3/non-gateway `http-arena/HttpArena` benchmark
profiles across `:8080` (HTTP/1.1 + WS + cleartext gRPC), `:8082` (`h2c`), `:8081` (HTTP/1.1 +
TLS 1.3), and `:8443` (HTTP/2 + gRPC + TLS 1.3):
- `GET /pipeline` (`text/plain` `"ok"`)
- `GET /baseline11?a=..&b=..` and `POST /baseline11?a=..&b=..` (Content-Length & chunked)
- `GET /delay/{ms}` (non-blocking per-request epoll timer heap)
- `POST /json?k={k}` (canonical RFC 8259 dynamic JSON AST reverse & rotate-right at every depth)
- `GET /json/{count}?m={mult}` (per-request dataset total calculation + on-the-fly `gzip`/`br`, over H1, `h2c`, and TLS 1.3)
- `POST /echo` (raw & chunked body echo up to `4 MiB`, over H1 and TLS 1.3 `8gbit`)
- `GET /static/{path}` (traversal-safe fresh disk serving + pre-compressed `.br`/`.gz`, over H1, TLS 1.3 `:8081`, and HTTP/2+TLS `:8443`)
- `GET /ws` (RFC 6455 WebSocket upgrade & zero-alloc pipelined text/binary/ping/close echo)
- `GET /baseline2?a=..&b=..` & `GET /json/{count}?m={mult}` over prior-knowledge `h2c` (`:8082`) and HTTP/2+TLS (`:8443`)
- `POST /benchmark.BenchmarkService/GetSum` unary gRPC over prior-knowledge `h2c` (`:8080`) and HTTP/2+TLS (`:8443`)
- `GET|HEAD|OPTIONS|POST /spec` & `GET|POST /spec/headers` (HttpArena HTTP/1.1 compliance routes)
- `GET /async-db?min=..&max=..&limit=..` & `GET /fortunes` (live PostgreSQL via `ext/postgres` when `DATABASE_URL` is set)

## Permissions
- Only: `alloc, io, clock, fs, net, async, rng`

## Dependencies
- `std` (allow: `alloc, io, clock, fs, net, async, rng`)
- `ext/http` (allow: `alloc, io, clock, fs, net, rng`)
- `ext/brotli` (allow: `alloc`)
- `ext/postgres` (allow: `alloc, clock, fs, net, rng`)
- `ext/tls` (allow: `alloc, clock, fs, net, rng`)

## Entrypoint
- `main`

## Limits
- Wasm size: <= 1024 KB
- Max fn params: <= 12
- Max fn branches: <= 65
- Max loop depth: <= 4
- Max fn lines: <= 150
- Max file lines: <= 500
- Overflow: checked
