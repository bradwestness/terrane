# ext/grpc/server

Z3-verified gRPC-over-HTTP/2 server over cleartext `h2c` and pure-Terrane TLS 1.3 ALPN `"h2"`
(`grpc_accept_h2c`, `grpc_accept_tls`, `grpc_server_from_h2`, `grpc_server_next_call`,
`grpc_call_stream_next`, `grpc_server_send_unary`, `grpc_server_send_stream`,
`grpc_server_send_error`, `grpc_handle_builtin`, `grpc_server_close`).

## Permissions
- Only: `alloc, clock, fs, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/compress` (allow: `alloc`)
- `std/proto` (allow: `alloc`)
- `std/http` (allow: `alloc`)
- `ext/otel` (allow: `alloc`)
- `ext/tls` (allow: `alloc, clock, fs, net, rng`)
- `ext/http` (allow: `alloc, clock, fs, net, rng`)

## Limits
- Wasm size: <= 320 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Guidance
- Declare `.proto` files and handler bindings in `_plate.trn.v.md` (`## Grpc`) to synthesize `<plate>/grpc_server::grpc_dispatch`; always handle built-in Health & Reflection via `grpc_handle_builtin` and compose middleware with `grpc_chain_interceptor` + `grpc_serve_unary`.

## Behavior

### `grpc_server_from_h2(sc: ext/http/h2_server::H2ServerConn) -> GrpcServerConn`

Wraps an open `H2ServerConn` into a `GrpcServerConn`.

### `grpc_accept_h2c(listen_fd: int) -> GrpcServerConn`

Accepts a cleartext HTTP/2 (`h2c`) client connection from `listen_fd` for gRPC serving.

### `grpc_accept_tls(listen_fd: int, cfg: ext/tls/conn::TlsConfig) -> GrpcServerConn`

Accepts a TLS 1.3 ALPN `"h2"` client connection from `listen_fd` for gRPC serving.

### `grpc_server_next_call(gs: GrpcServerConn) -> GrpcCall`

Reads the next incoming gRPC RPC on `gs`, validating `POST` + `content-type: application/grpc*`,
parsing `grpc-encoding`, `grpc-timeout`, and W3C `traceparent`, and decoding the first request
message into `GrpcCall.payload` while preserving all frames in `GrpcCall.raw_frames`.

### `grpc_call_stream_next(call: GrpcCall, off: int) -> ext/grpc/frame::GrpcFrame`

Decodes the next Protobuf message at offset `off` from a client-streaming or bidi-streaming
`GrpcCall`.

### `grpc_server_send_unary(gs: GrpcServerConn, stream_id: int, resp_proto: bytes, status_code: int, status_msg: bytes, comp_enc: int) -> bool`

Sends a unary gRPC response on `stream_id` with HTTP/2 `200`, `content-type: application/grpc`,
optional `gzip`/`zstd` compression, and trailing `grpc-status` / percent-encoded `grpc-message`.

### `grpc_server_send_stream(gs: GrpcServerConn, stream_id: int, framed_msgs: bytes, status_code: int, status_msg: bytes, comp_enc: int) -> bool`

Sends a multi-framed server-streaming or bidirectional-streaming gRPC response on `stream_id`
followed by trailing `grpc-status` / `grpc-message` headers.

### `grpc_server_send_error(gs: GrpcServerConn, stream_id: int, status_code: int, status_msg: bytes) -> bool`

Sends a gRPC Trailers-Only error response on `stream_id` with `grpc-status` and percent-encoded
`grpc-message`.

### `grpc_handle_builtin(gs: GrpcServerConn, call: GrpcCall, services_csv: bytes, serving: bool) -> bool`

Handles built-in gRPC Health Checking (`/grpc.health.v1.Health/Check`) and Server Reflection
(`/grpc.reflection.v1.ServerReflection/ServerReflectionInfo`) calls against `services_csv`.
Returns `true` if the call was handled, `false` if the application should dispatch it.

### `grpc_server_close(gs: GrpcServerConn) -> unit`

Gracefully closes the underlying HTTP/2 server connection.

### `grpc_unary_ok(payload: bytes) -> GrpcUnaryResult`

Constructs a successful (`status_code = 0`) unary gRPC handler result carrying Protobuf `payload`.

### `grpc_unary_err(status_code: int, status_msg: bytes) -> GrpcUnaryResult`

Constructs a failing unary gRPC handler result with gRPC `status_code` and human-readable `status_msg`.

### `grpc_chain_interceptor(interceptor: UnaryInterceptor, next: UnaryHandler) -> UnaryHandler`

Composes a `UnaryInterceptor` closure around `next`, returning a new `UnaryHandler` closure.

### `grpc_serve_unary(gs: GrpcServerConn, call: GrpcCall, handler: UnaryHandler) -> bool`

Dispatches unary RPC `call` through `handler` (or a chain of interceptors) and automatically sends
either `grpc_server_send_unary` (on `status_code == 0`) or `grpc_server_send_error` (on non-zero status).
