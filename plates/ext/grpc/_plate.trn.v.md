# ext/grpc

First-party, Z3-verified gRPC-over-HTTP/2 library built directly over `std/proto`,
`std/compress`, `ext/http/{h2_client,h2_server}`, `ext/tls`, and `ext/otel`:

- `ext/grpc/frame` (`Only: alloc`) — gRPC length-prefixed framing with `identity`/`gzip`/`zstd`
  compression, gRPC status percent-encoding, `grpc-timeout` deadline codecs, W3C `traceparent`
  metadata helpers, and standard Protobuf codecs for `grpc.health.v1.Health` and
  `grpc.reflection.v1.ServerReflection`
- `ext/grpc/client` (`Only: alloc, clock, fs, net, rng`) — gRPC client over cleartext `h2c` and
  native TLS 1.3 ALPN `"h2"` supporting unary, server-streaming, client-streaming, bidirectional
  streaming, concurrent multiplexed RPCs, `grpc-timeout`, `gzip`/`zstd` compression, OTel
  `traceparent` propagation, Health Checking, and Server Reflection
- `ext/grpc/server` (`Only: alloc, clock, fs, net, rng`) — gRPC server over cleartext `h2c` and
  native TLS 1.3 ALPN `"h2"` supporting unary and streaming responses, compression, trailers-only
  errors, and built-in `grpc.health.v1.Health/Check` & `grpc.reflection.v1.ServerReflection`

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
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 1,200
- Overflow: checked
