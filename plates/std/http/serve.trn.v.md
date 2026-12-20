# std/http/serve

Standalone native TCP HTTP/1.1 server primitives (`listen`, `listener_fd`, `listener_port`,
`accept`, `close`, `read_request`, `write_all`, `write_envelope`, `write_chunked`, `write_error`)
built on `net.tcp_*`, `std/http/wire`, and `std/http/server`. Designed to run inside per-connection
`(arena_scope ...)` blocks for constant-memory keep-alive serving.

## Permissions
- Only: `alloc, net`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Topology
```mermaid
flowchart LR
    serve["std/http/serve"] -->|pure| std_core["std/core"]
    serve -->|alloc| std_alloc["std/alloc"]
```

## Limits
- Wasm size: <= 28 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked

## Behavior

### `listen(host: bytes, port: int) -> int`

Parses IPv4 `host` (or `"localhost"`) and binds a TCP listener on `port` (`0` selects an OS-assigned ephemeral port). Returns packed `(actual_port << 32) | fd` (`>= 0`) on success, or `-1` on invalid host/port or bind failure.

### `listener_fd(packed: int) -> int`

Extracts the listener socket descriptor from a non-negative `listen` result (or `-1` if `packed < 0`).

| packed | returns |
| --- | --- |
| -1 | -1 |

### `listener_port(packed: int) -> int`

Extracts the bound TCP port (`0..=65535`) from a non-negative `listen` result (or `-1` if `packed < 0`).

| packed | returns |
| --- | --- |
| -1 | -1 |

### `accept(lfd: int) -> int`

Accepts the next incoming TCP client connection on listener `lfd`, returning client fd `>= 0` or `-1` on error.

### `close(fd: int) -> unit`

Closes a TCP listener or client socket descriptor.

### `read_request(cfd: int, leftover: bytes) -> HttpRequest`

Reads one complete HTTP/1.1 (or HTTP/1.0) request from client socket `cfd` starting with any buffered `leftover` bytes from a prior keep-alive request. Supports both `Content-Length` and `Transfer-Encoding: chunked` request bodies (up to 4 MiB) and returns any trailing pipelined bytes in `result.leftover`. Sets `result.eof == true` on clean client disconnect.

### `write_all(cfd: int, data: bytes) -> bool`

Writes all bytes of `data` to client socket `cfd`, looping across partial socket writes until complete. Returns `true` on success or `false` on write failure.

### `write_envelope(cfd: int, env: bytes, keep_alive: bool) -> bool`

Formats a `std/http/server` response envelope via `std/http/wire::format_http_response` and writes it completely to `cfd`.

### `write_chunked(cfd: int, status: int, content_type: bytes, body: bytes, keep_alive: bool) -> bool`

Formats and writes a `Transfer-Encoding: chunked` HTTP/1.1 response to `cfd`.

### `write_error(cfd: int, status: int, keep_alive: bool, message: bytes) -> bool`

Formats a JSON error envelope via `std/http/server::error_json(status, message)` and writes it to `cfd`.
