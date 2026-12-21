# ext/http/server

Ergonomic HTTP/1.1 server helpers over `std/http/serve` and `ext/http/middleware`: validated
listener binding (`bind_server`), middleware-wrapped response writing (`send_with_middleware`),
and elapsed-time access logging (`log_request`).

## Permissions
- Only: `alloc, io, clock, net`

## Dependencies
- `std/core` (allow: `pure`)
- `std/io` (allow: `alloc, io`)
- `std/time` (allow: `clock`)
- `std/http` (allow: `alloc, net`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Behavior

### `bind_server(host: bytes, port: int) -> ServerListener`

Validates `0 <= port <= 65535`, binds a TCP listener via `std/http/serve::listen`, and returns a
`ServerListener { ok, fd, port }` carrying the resolved ephemeral port when `port == 0`.

### `close_server(listener: ServerListener) -> unit`

Closes `listener.fd` if open (`fd >= 0`).

### `send_with_middleware(cfd: int, mw: ext/http/middleware::ServerMiddleware, req_headers: bytes, resp_env: bytes, keep_alive: bool) -> bool`

Applies `ext/http/middleware::apply_server_middleware` to `resp_env` and writes the resulting
HTTP/1.1 response over socket `cfd` via `std/http/serve::write_envelope`.

### `log_request(method: bytes, target: bytes, status: int, start_ms: int) -> unit`

Computes elapsed milliseconds since `start_ms` via `std/time/clock::elapsed_ms` and prints a
formatted access log line to stdout.
