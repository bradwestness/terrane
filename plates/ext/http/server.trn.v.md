# ext/http/server

Ergonomic HTTP/1.1 server helpers over `std/http/serve` and `ext/http/middleware`: validated
listener binding (`bind_server`), middleware-wrapped response writing (`send_with_middleware`),
and elapsed-time access logging (`log_request`).

## Permissions
- Only: `alloc, io, clock, fs, net`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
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

### `read_single_request(cfd: int) -> std/http/serve::HttpRequest`

Reads one HTTP/1.1 request from an accepted socket `cfd` (empty leftover buffer) for
single-threaded accept loops.

### `send_single_response(cfd: int, resp_env: bytes) -> bool`

Writes `resp_env` over `cfd` with `Connection: close` so single-threaded servers do not stall
concurrent browser sockets waiting on keep-alive reuse.

### `send_single_with_middleware(cfd: int, mw: ext/http/middleware::ServerMiddleware, req_headers: bytes, resp_env: bytes) -> bool`

Applies `ext/http/middleware::apply_server_middleware` to `resp_env` and writes the response with
`Connection: close` for single-threaded browser-facing servers.

### `log_request(method: bytes, target: bytes, status: int, start_ms: int) -> unit`

Computes elapsed milliseconds since `start_ms` via `std/time/clock::elapsed_ms` and prints a
formatted access log line to stdout.

### `bind_reuseport(host: bytes, port: int) -> ServerListener`

Validates `0 <= port <= 65535`, binds a `SO_REUSEPORT` TCP listener via
`std/http/serve::listen_reuseport` (backlog `4096`), and returns `ServerListener { ok, fd, port }`.

### `default_worker_count() -> int`

Detects online CPU count from `/sys/devices/system/cpu/online` on Linux (falling back to `4` on
macOS/Windows or restricted environments) and clamps the result to `1..=64`.

- Returns `1 <= result <= 64`

### `pool_new(lfd: int, sig_fd: int, max_conns: int) -> ConnPool`

Allocates a fixed-capacity per-worker non-blocking `poll()` connection table (`max_conns` clamped
to `1..=256`) with pre-allocated flat read (`8 KB`/conn) and write (`16 KB`/conn) slabs, an initial
cached RFC 7231 `Date` header, and non-blocking mode enabled on `lfd`.

### `pool_update_date(pool: ConnPool, now_ms: int) -> bytes`

Refreshes `pool.date_hdr` via `std/http/wire::format_http_date` at most once per second and returns
the cached 29-byte RFC 7231 IMF-fixdate header value.

### `pool_accept_all(pool: ConnPool) -> int`

Drains all currently queued incoming TCP connections from `pool.lfd` (`accept` until `EAGAIN`),
enables `O_NONBLOCK` on each accepted socket, inserts it into a free slot (closing immediately if
at capacity), and returns the number of newly accepted connections.

### `pool_build_poll(pool: ConnPool) -> int`

Populates `pool.poll_fds` and `pool.poll_slots` with `pool.sig_fd` (if `>= 0`), `pool.lfd`, and
every active client connection (`POLL_IN`, plus `POLL_OUT` when unsent write bytes are pending),
returning the total descriptor count ready for `std/http/serve::poll_fds`.

### `pool_close_slot(pool: ConnPool, slot: int) -> unit`

Closes the client socket in `slot` (if open) and resets its input/output cursors.

### `pool_close_all(pool: ConnPool) -> unit`

Gracefully closes every active client socket in `pool` (leaving `lfd` and `sig_fd` for the caller).

### `pool_append_in(pool: ConnPool, slot: int, chunk: bytes, chunk_len: int) -> bool`

Appends `chunk[0..chunk_len)` into `slot`'s slice of the pre-allocated input slab; returns `false`
if the slot buffer would overflow its 8 KB cap.

### `pool_compact_in(pool: ConnPool, slot: int, consumed: int) -> unit`

Discards the first `consumed` bytes from `slot`'s input buffer, shifting any trailing pipelined
bytes to the start of the slot slice.

### `pool_queue_out(pool: ConnPool, slot: int, data: bytes, start: int) -> bool`

Queues unsent tail bytes `data[start..len(data))` into `slot`'s pre-allocated output slab so the
next `POLL_OUT` wakeup flushes them non-blockingly.

### `pool_flush_out(pool: ConnPool, slot: int) -> int`

Attempts a non-blocking write of any queued output bytes for `slot`, returning `0` when completely
flushed, `1` if more bytes remain (`EAGAIN`, keep `POLL_OUT` armed), or `-1` on socket error.
