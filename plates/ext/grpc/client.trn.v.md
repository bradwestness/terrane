# ext/grpc/client

Z3-verified gRPC-over-HTTP/2 client over cleartext `h2c` and pure-Terrane TLS 1.3 ALPN `"h2"`
(`grpc_opts_default`, `grpc_opts_with_timeout`, `grpc_opts_with_compression`,
`grpc_opts_with_metadata`, `grpc_opts_with_trace`, `grpc_connect_h2c`, `grpc_connect_tls`,
`grpc_close`, `grpc_send_raw`, `grpc_read_raw`, `grpc_call_unary`, `grpc_call_server_stream`,
`grpc_call_client_stream`, `grpc_call_bidi_stream`, `grpc_stream_next`, `grpc_health_check`,
`grpc_reflect_list_services`).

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
- Pair with `## Grpc` in `_plate.trn.v.md` to synthesize typed Protobuf v3 codecs (`<plate>/grpc`). Use `grpc_connect_tls` with `tls_config_with_alpn(..., "h2")`, attach deadlines via `grpc_opts_with_timeout`, and propagate traces via `grpc_opts_with_trace`.

## Behavior

### `grpc_opts_default() -> GrpcCallOpts`

Creates default `GrpcCallOpts` (`timeout_ms = 10000`, `compress_enc = 0` identity, empty
metadata, empty `TraceCtx`, `max_msg_bytes = 4194304`).

### `grpc_opts_with_timeout(o: GrpcCallOpts, timeout_ms: int) -> GrpcCallOpts`

Returns a copy of `o` with `grpc-timeout` set to `timeout_ms` ms (`0` omits the header).

### `grpc_opts_with_compression(o: GrpcCallOpts, comp_enc: int) -> GrpcCallOpts`

Returns a copy of `o` enabling request compression (`0 = identity`, `1 = gzip`, `2 = zstd`).

### `grpc_opts_with_metadata(o: GrpcCallOpts, metadata: bytes) -> GrpcCallOpts`

Returns a copy of `o` attaching newline-delimited custom gRPC metadata headers.

### `grpc_opts_with_trace(o: GrpcCallOpts, ctx: ext/otel/context::TraceCtx) -> GrpcCallOpts`

Returns a copy of `o` propagating W3C `traceparent` from `ctx`.

### `grpc_connect_h2c(host: bytes, port: int, connect_ms: int, io_ms: int) -> GrpcClient`

Opens a cleartext HTTP/2 (`h2c` prior knowledge) gRPC channel to `(host, port)`.

### `grpc_connect_tls(host: bytes, port: int, cfg: ext/tls/conn::TlsConfig) -> GrpcClient`

Opens a TLS 1.3 ALPN `"h2"` gRPC channel to `(host, port)` using `cfg`.

### `grpc_close(gc: GrpcClient) -> unit`

Closes the underlying HTTP/2 channel cleanly.

### `grpc_send_raw(gc: GrpcClient, full_method: bytes, framed_req: bytes, opts: GrpcCallOpts) -> int`

Sends a pre-framed gRPC HTTP/2 request on a new concurrent stream, returning its HTTP/2 stream ID
(`> 0`) or `-1` on error.

- Returns `result >= -1`

### `grpc_read_raw(gc: GrpcClient, stream_id: int, is_stream_resp: bool, max_msg_bytes: int) -> GrpcResponse`

Reads the HTTP/2 response and trailers for `stream_id`, parsing `grpc-status`, percent-decoded
`grpc-message`, `grpc-encoding`, and decoding the unary response message (when `!is_stream_resp`).

### `grpc_call_unary(gc: GrpcClient, full_method: bytes, req_proto: bytes, opts: GrpcCallOpts) -> GrpcResponse`

Executes a unary gRPC RPC (`/package.Service/Method`) over `gc`.

### `grpc_call_server_stream(gc: GrpcClient, full_method: bytes, req_proto: bytes, opts: GrpcCallOpts) -> GrpcResponse`

Executes a server-streaming gRPC RPC; iterate response messages with `grpc_stream_next`.

### `grpc_call_client_stream(gc: GrpcClient, full_method: bytes, req_frames: bytes, opts: GrpcCallOpts) -> GrpcResponse`

Executes a client-streaming gRPC RPC sending concatenated frames built via `grpc_frames_push`
and returning the single decoded response message.

### `grpc_call_bidi_stream(gc: GrpcClient, full_method: bytes, req_frames: bytes, opts: GrpcCallOpts) -> GrpcResponse`

Executes a bidirectional-streaming gRPC RPC sending `req_frames` and returning all server-streamed
frames in `GrpcResponse.raw_frames`.

### `grpc_stream_next(resp: GrpcResponse, off: int) -> ext/grpc/frame::GrpcFrame`

Decodes the next Protobuf message at byte offset `off` from a streaming `GrpcResponse`.

### `grpc_health_check(gc: GrpcClient, service_name: bytes) -> int`

Invokes `/grpc.health.v1.Health/Check` for `service_name` and returns its `ServingStatus`
(`0..=3`) or `-1` on transport/RPC error.

### `grpc_reflect_list_services(gc: GrpcClient) -> bytes`

Invokes `/grpc.reflection.v1.ServerReflection/ServerReflectionInfo` (`list_services`) and returns
the comma-separated list of advertised gRPC service names.
