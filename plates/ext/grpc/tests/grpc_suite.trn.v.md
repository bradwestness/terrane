# ext/grpc/tests/grpc_suite

Native unit tests for `ext/grpc/frame` verifying gRPC length-prefixed framing (`identity`,
`gzip`, `zstd`), multi-frame streaming counts, percent-encoded `grpc-message`, `grpc-timeout`
parsing/formatting, W3C `traceparent` metadata propagation, and `grpc.health.v1` /
`grpc.reflection.v1` Protobuf codecs.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `ext/otel` (allow: `alloc`)
- `ext/grpc` (allow: `alloc`)

## Limits
- Wasm size: <= 96 KB
- Memory: <= 1 MB
- Fuel: <= 1,000,000
- Overflow: checked

## Tests

### `test_grpc_frames_and_compression() -> bool`

Verifies gRPC framing round-trips with identity, gzip, and zstd compression plus multi-frame streaming.

### `test_grpc_status_timeout_trace_health_and_reflect() -> bool`

Verifies percent-encoding, timeout parsing, OTel traceparent metadata, Health Check, and Server Reflection codecs.
