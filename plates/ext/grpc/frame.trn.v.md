# ext/grpc/frame

Pure, Z3-verified gRPC-over-HTTP/2 wire framing, compression (`identity`/`gzip`/`zstd`),
percent-encoded `grpc-message` trailers, `grpc-timeout` deadlines, W3C `traceparent` metadata,
and standard Protobuf codecs for `grpc.health.v1.Health` and
`grpc.reflection.v1.ServerReflection`.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/compress` (allow: `alloc`)
- `std/proto` (allow: `alloc`)
- `ext/otel` (allow: `alloc`)

## Limits
- Wasm size: <= 96 KB
- Memory: <= 1 MB
- Fuel: <= 1,000,000
- Overflow: checked

## Behavior

### `grpc_encoding_from_name(name: bytes) -> int`

Maps a `grpc-encoding` header value to its codec constant (`0` = `identity`, `1` = `gzip`,
`2` = `zstd`, `-1` = unsupported).

### `grpc_encoding_name(enc: int) -> bytes`

Returns the canonical `grpc-encoding` header string (`"identity"`, `"gzip"`, or `"zstd"`).

### `grpc_frame_encode(payload: bytes, comp_enc: int) -> bytes`

Encodes `payload` into a 5-byte gRPC Length-Prefixed-Message frame
`[u8 compressed_flag][u32_be length][body]`, compressing with `gzip` (`1`) or `zstd` (`2`) when
requested.

### `grpc_frame_decode(src: bytes, off: int, comp_enc: int, max_msg_bytes: int) -> GrpcFrame`

Decodes a single gRPC Length-Prefixed-Message frame starting at `off` in `src`, transparently
decompressing `gzip` or `zstd` payloads under bomb ceiling `max_msg_bytes`.

### `grpc_frames_push(out: std/alloc/str_buf::StrBuf, payload: bytes, comp_enc: int) -> bool`

Encodes and appends one gRPC length-prefixed frame to `out` (used to build multi-message client-,
server-, and bidirectional-streaming payloads).

### `grpc_frames_count(src: bytes) -> int`

Counts the number of complete gRPC frames in `src`, returning `-1` if `src` contains a truncated
frame header or payload.

- Returns `result >= -1`

### `grpc_percent_encode(msg: bytes) -> bytes`

Applies gRPC HTTP/2 percent-encoding to `grpc-message` trailer values (escaping non-printable
ASCII and `%`).

### `grpc_percent_decode(msg: bytes) -> bytes`

Decodes a percent-encoded `grpc-message` trailer value back to UTF-8 bytes.

### `grpc_parse_timeout_ms(hdr: bytes) -> int`

Parses a gRPC `grpc-timeout` value (`<1..8 digits>[n|u|m|S|M|H]`) into milliseconds (`>= 0`), or
returns `-1` if invalid.

- Returns `result >= -1`

### `grpc_format_timeout_ms(timeout_ms: int) -> bytes`

Formats `timeout_ms` (`> 0`) into a canonical `grpc-timeout` header value (`<ms>m`).

### `grpc_parse_status_code(val: bytes) -> int`

Parses an ASCII decimal `grpc-status` value into `0..=16`, or returns `2` (`UNKNOWN`) if invalid.

### `grpc_metadata_with_trace(metadata: bytes, ctx: ext/otel/context::TraceCtx) -> bytes`

Appends a W3C `traceparent: ...` metadata header to `metadata` when `ctx` has a non-zero trace ID.

### `grpc_extract_trace(headers: bytes) -> ext/otel/context::TraceCtx`

Extracts a W3C `TraceCtx` from incoming gRPC HTTP/2 request headers via `ext/otel/context`.

### `health_check_req_encode(service: bytes) -> bytes`

Encodes a `grpc.health.v1.HealthCheckRequest` Protobuf message for `service`.

### `health_check_req_decode(src: bytes) -> bytes`

Decodes the `service` string from a `grpc.health.v1.HealthCheckRequest` Protobuf message.

### `health_check_resp_encode(serving_status: int) -> bytes`

Encodes a `grpc.health.v1.HealthCheckResponse` Protobuf message (`0=UNKNOWN`, `1=SERVING`,
`2=NOT_SERVING`, `3=SERVICE_UNKNOWN`).

### `health_check_resp_decode(src: bytes) -> int`

Decodes the `ServingStatus` enum from a `grpc.health.v1.HealthCheckResponse` Protobuf message.

### `reflect_list_req_encode() -> bytes`

Encodes a `grpc.reflection.v1.ServerReflectionRequest` asking for `list_services`.

### `reflect_is_list_req(src: bytes) -> bool`

Returns `true` iff `src` is a `ServerReflectionRequest` containing field 7 (`list_services`).

### `reflect_list_resp_encode(services_csv: bytes) -> bytes`

Encodes a `grpc.reflection.v1.ServerReflectionResponse` containing a `ListServiceResponse`
(field 6) populated from comma-separated service names `services_csv`.

### `reflect_list_resp_decode(src: bytes) -> bytes`

Decodes the service names from a `ServerReflectionResponse` `ListServiceResponse` into a
comma-separated UTF-8 string.
